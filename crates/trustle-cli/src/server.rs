use crate::{mcp, service::*};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive},
        IntoResponse, Response, Sse,
    },
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::{
    convert::Infallible,
    io::Write,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{net::TcpListener, sync::watch};
use tokio_stream::{wrappers::WatchStream, StreamExt};
use trustle_check::{response, LOGIN, SOURCE_LIMIT};

#[derive(Clone)]
pub struct App {
    has_file: bool,
    project_file: Option<PathBuf>,
    can_save: bool,
    session: Arc<Mutex<Session>>,
    pub base: String,
    latest: watch::Receiver<Arc<Value>>,
}
// Serialize registration, polling and commits. The watch channel is also the
// source of truth for GET and both MCP transports.
struct Session {
    path: Option<PathBuf>,
    last: Result<String, String>,
    tx: watch::Sender<Arc<Value>>,
}
impl Session {
    fn poll(&mut self, can_save: bool) {
        let Some(path) = &self.path else { return };
        let current = std::fs::read_to_string(path).map_err(|e| e.to_string());
        if current != self.last {
            let mut report = snapshot(current.clone(), can_save);
            report["data"]["selection"] = self.tx.borrow()["data"]["selection"].clone();
            self.last = current;
            self.tx.send_replace(Arc::new(report));
        }
    }

    fn write(file: &std::path::Path, source: &str, base_source: &str) -> std::io::Result<()> {
        let path = file.canonicalize()?;
        let mut tmp = tempfile::NamedTempFile::new_in(
            path.parent()
                .ok_or_else(|| std::io::Error::other("保存先が不正です"))?,
        )?;
        tmp.write_all(source.as_bytes())?;
        tmp.as_file()
            .set_permissions(path.metadata()?.permissions())?;
        tmp.as_file().sync_all()?;
        if std::fs::read_to_string(&path)? != base_source {
            return Err(std::io::Error::other(
                "外部で更新されました。読み込み直してください",
            ));
        }
        tmp.persist(path)?;
        Ok(())
    }
}

fn snapshot(source: Result<String, String>, can_save: bool) -> Value {
    let mut report = match source {
        Ok(src) => {
            let mut r = api("check", &json!({"source":src}), None, "");
            if r["diagnostics"]
                .as_array()
                .is_some_and(|ds| ds.iter().any(|d| d["code"] == "E101"))
            {
                let mut suggestions = trustle_check::suggest(&src, &json!({}));
                if suggestions["data"]["options"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
                {
                    r["data"]["options"] = suggestions["data"].take();
                }
            }
            r["data"]["source"] = json!(src);
            r
        }
        Err(msg) => config(&msg),
    };
    let data = &mut report["data"];
    data["can_save"] = json!(can_save);
    data["selection"] = Value::Null;
    if data.get("options").is_none() {
        data["options"] = Value::Null
    }
    report
}

fn options(report: &Value) -> Value {
    response(
        json!({"options_set":report["data"]["options"],"selection":report["data"]["selection"]}),
    )
}

impl App {
    pub fn selection(&self) -> Value {
        let latest = self.latest.borrow();
        let s = &latest["data"]["selection"];
        if s.is_null() {
            return response(json!({"selected":false}));
        }
        response(
            json!({"selected":true,"option_id":s["selected_id"],"title":s["selected_title"],
            "source":s["selected_source"],"selected_at":s["selected_at"]}),
        )
    }

    pub fn present(&self, q: &Value) -> Value {
        let mut session = self.session.lock().unwrap();
        session.poll(self.can_save);
        let current = self.latest.borrow().clone();
        let supplied = q.get("base_source").or_else(|| q.get("source"));
        let Some(src) = supplied.unwrap_or(&current["data"]["source"]).as_str() else {
            return config("base_source が不正です");
        };
        if self.has_file && current["data"]["source"] != src {
            return config("外部で更新されました。読み込み直してください");
        }
        let mut result = trustle_check::evaluate_options(
            src,
            q["question"].as_str().unwrap_or(""),
            &q["options"],
            q,
        );
        if result["ok"] != true {
            return result;
        }
        let mut report = if current["data"]["source"] == src {
            (*current).clone()
        } else {
            session.last = Ok(src.to_owned());
            snapshot(session.last.clone(), false)
        };
        report["data"]["can_select"] = json!(self.can_save || session.path.is_none());
        report["data"]["options"] = result["data"].take();
        report["data"]["selection"] = Value::Null;
        let mut reply = options(&report);
        reply["data"]["preview_url"] = json!(self.base);
        session.tx.send_replace(Arc::new(report));
        reply
    }

    fn clear(&self) -> Value {
        let mut session = self.session.lock().unwrap();
        session.poll(self.can_save);
        let report = snapshot(session.last.clone(), self.can_save);
        let reply = options(&report);
        session.tx.send_replace(Arc::new(report));
        reply
    }

    pub fn living_path(&self) -> Option<PathBuf> {
        self.project_file.clone()
    }
    fn commit(&self, q: &Value, select: bool) -> Value {
        let Some(base) = q["base_source"].as_str() else {
            return config("base_source が必要です");
        };
        let mut session = self.session.lock().unwrap();
        session.poll(self.can_save);
        let latest = self.latest.borrow().clone();
        let data = &latest["data"];
        if data["source"] != base {
            return config("外部で更新されました。読み込み直してください");
        }
        if !self.can_save && (!select || session.path.is_some()) {
            return config("このサーバーではファイルに保存できません");
        }
        let proposal = if select {
            let Some(v) = data["options"]["options"]
                .as_array()
                .and_then(|a| a.iter().find(|v| v["id"] == q["option_id"]))
            else {
                return config("選択肢が見つかりません");
            };
            if q.get("option_source")
                .is_some_and(|src| src != &v["source"])
            {
                return config("選択肢が更新されました。もう一度確認してください");
            }
            v
        } else {
            q
        };
        let Some(source) = proposal["source"].as_str() else {
            return config("source が必要です");
        };
        if source.len() > SOURCE_LIMIT {
            return config("保存できる設計は 256 KiB までです");
        }
        let mut report = snapshot(Ok(source.to_owned()), self.can_save);
        if !report["data"]["ir"].is_object() {
            return report;
        }
        if let Some(path) = &session.path {
            if let Err(e) = Session::write(path, source, base) {
                return config(&format!("保存できませんでした。{e}"));
            }
            crate::living::sync(Some(path), None);
        }
        session.last = Ok(source.to_owned());
        report["data"]["saved"] = json!(self.can_save);
        report["data"]["selection"] = if select {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            json!({"selected_id":proposal["id"],"selected_title":proposal["title"],"selected_source":source,"selected_at":now})
        } else {
            data["selection"].clone()
        };
        session.tx.send_replace(Arc::new(report.clone()));
        report
    }
}

async fn get_options(State(app): State<App>) -> Json<Value> {
    Json(options(&app.latest.borrow()))
}
async fn clear_options(State(app): State<App>) -> Json<Value> {
    Json(
        tokio::task::spawn_blocking(move || app.clear())
            .await
            .unwrap(),
    )
}
async fn change_options(
    State(app): State<App>,
    uri: axum::http::Uri,
    body: Result<Bytes, axum::extract::rejection::BytesRejection>,
) -> Json<Value> {
    let Ok(body) = body else {
        return Json(config("リクエストのサイズを確認してください"));
    };
    Json(
        tokio::task::spawn_blocking(move || match serde_json::from_slice(&body) {
            Ok(q) if uri.path() == "/api/options/select" => app.commit(&q, true),
            Ok(q) => app.present(&q),
            Err(_) => config("JSON が不正です"),
        })
        .await
        .unwrap(),
    )
}

async fn live(State(app): State<App>) -> impl IntoResponse {
    Sse::new(
        WatchStream::new(app.latest)
            .map(|v| Ok::<_, Infallible>(Event::default().data(v.to_string()))),
    )
    .keep_alive(KeepAlive::default())
}
async fn call(
    State(app): State<App>,
    Path(action): Path<String>,
    body: Result<Bytes, axum::extract::rejection::BytesRejection>,
) -> Json<Value> {
    let Ok(body) = body else {
        return Json(config(
            "リクエストを読み取れません。サイズを確認してください",
        ));
    };
    if action == "format" && body.len() > SOURCE_LIMIT {
        return Json(config("設計は 256 KiB までです"));
    }
    if !matches!(
        action.as_str(),
        "check"
            | "simulate"
            | "explain"
            | "export"
            | "format"
            | "save"
            | "suggest"
            | "evaluate_options"
    ) {
        return Json(config("未定義の API です"));
    }
    Json(
        tokio::task::spawn_blocking(move || match serde_json::from_slice(&body) {
            Ok(q) if action == "save" => app.commit(&q, false),
            Ok(q) => api(&action, &q, None, ""),
            Err(_) => config("JSON が不正です"),
        })
        .await
        .unwrap(),
    )
}
async fn rpc(State(app): State<App>, body: Bytes) -> Response {
    let latest = app.latest.borrow().clone();
    let r = tokio::task::spawn_blocking(move || {
        mcp::rpc(
            &body,
            latest["data"]["source"]
                .as_str()
                .filter(|_| app.has_file)
                .map(mcp::Source::Snapshot),
            &app,
            app.can_save,
        )
    })
    .await
    .unwrap();
    match r {
        Some(v) => Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}
fn allowed(headers: &HeaderMap, addr: SocketAddr) -> bool {
    let Some(host) = headers.get("host").and_then(|h| h.to_str().ok()) else {
        return false;
    };
    if !addr.ip().is_unspecified()
        && host != addr.to_string()
        && !(addr.ip().is_loopback() && host == format!("localhost:{}", addr.port()))
    {
        return false;
    }
    headers
        .get("origin")
        .is_none_or(|v| v.to_str().is_ok_and(|s| s == format!("http://{host}")))
}
async fn asset(Path(name): Path<String>) -> Response {
    match name.as_str() {
        "app.js" => (
            [("content-type", "text/javascript; charset=utf-8")],
            include_str!("../../../web/dist/app.js"),
        )
            .into_response(),
        "app.css" => (
            [("content-type", "text/css")],
            include_str!("../../../web/dist/app.css"),
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
pub async fn start(
    host: &str,
    port: u16,
    source: Option<String>,
    project_file: Option<PathBuf>,
    watch: bool,
    initial_options: Option<Value>,
) -> Result<(App, tokio::task::JoinHandle<std::io::Result<()>>), Value> {
    let io_error = |e: std::io::Error| config(&e.to_string());
    let listener = TcpListener::bind((host, port)).await.map_err(io_error)?;
    let addr = listener.local_addr().map_err(io_error)?;
    let base = format!("http://{addr}");
    let has_file = source.is_some();
    let watch_file = if watch { project_file.clone() } else { None };
    let can_save = watch_file.is_some() && !addr.ip().is_unspecified();
    let last = Ok(source.unwrap_or_else(|| LOGIN.to_string()));
    let mut initial = snapshot(last.clone(), can_save);
    // Never substitute a user's design, even if it matches a bundled example.
    if !has_file && initial_options.is_none() {
        initial["data"]["demo"] = json!(true);
    }
    let (tx, latest) = watch::channel(Arc::new(initial));
    let session = Arc::new(Mutex::new(Session {
        path: watch_file.clone(),
        last,
        tx,
    }));
    let app = App {
        has_file,
        project_file,
        can_save,
        session: session.clone(),
        base,
        latest,
    };
    if let Some(q) = initial_options {
        let result = app.present(&q);
        if result["ok"] != true {
            return Err(result);
        }
    }
    if watch_file.is_some() {
        let weak = Arc::downgrade(&session);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(250)).await;
                let Some(file) = weak.upgrade() else { break };
                tokio::task::spawn_blocking(move || file.lock().unwrap().poll(can_save))
                    .await
                    .unwrap();
            }
        });
    }
    let health = move || async move {
        let workers = tokio::task::spawn_blocking(trustle_worker::available_workers)
            .await
            .unwrap();
        Json(response(json!({
            "can_save":can_save,
            "version":env!("CARGO_PKG_VERSION"),
            "workers":workers,
            "modes":["fake","local","docker","ssh"]
        })))
    };
    let router = Router::new()
        .route(
            "/",
            get(|| async { axum::response::Html(include_str!("../../../web/dist/index.html")) }),
        )
        .route("/{name}", get(asset))
        .route("/health", get(health))
        .route(
            "/api/spec",
            get(|| async { Json(api("spec", &json!({}), None, "")) }),
        )
        .route(
            "/api/examples",
            get(|| async { Json(api("examples", &json!({}), None, "")) }),
        )
        .route(
            "/api/options",
            get(get_options).post(change_options).delete(clear_options),
        )
        .route("/api/options/select", post(change_options))
        .route("/api/live", get(live))
        .route("/api/{action}", post(call))
        .route("/mcp", post(rpc))
        .layer(middleware::from_fn(
            move |req: axum::extract::Request, next: Next| async move {
                if !allowed(req.headers(), addr) {
                    return StatusCode::FORBIDDEN.into_response();
                }
                next.run(req).await
            },
        ))
        .with_state(app.clone());
    Ok((
        app,
        tokio::spawn(async move { axum::serve(listener, router).await }),
    ))
}
