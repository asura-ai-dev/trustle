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
struct App {
    has_file: bool,
    can_save: bool,
    watched: Option<Arc<Mutex<Watched>>>,
    base: String,
    latest: watch::Receiver<Arc<Value>>,
}
struct Watched {
    path: PathBuf,
    last: Result<String, String>,
    tx: watch::Sender<Arc<Value>>,
}
impl Watched {
    fn poll(&mut self, can_save: bool) {
        let current = std::fs::read_to_string(&self.path).map_err(|e| e.to_string());
        if current != self.last {
            let report = snapshot(current.clone(), can_save);
            self.last = current;
            self.tx.send_replace(Arc::new(report));
        }
    }

    fn write(&self, source: &str, base_source: &str) -> std::io::Result<()> {
        let path = self.path.canonicalize()?;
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

fn save(app: &App, q: &Value) -> Value {
    let Some(file) = &app.watched else {
        return config("保存先のファイルが指定されていません");
    };
    if !app.can_save {
        return config("すべてのアドレスで待ち受ける場合は保存できません");
    }
    let Some(source) = q["source"].as_str() else {
        return config("source が必要です");
    };
    let Some(base_source) = q["base_source"].as_str() else {
        return config("base_source が必要です");
    };
    if source.len() > SOURCE_LIMIT {
        return config("保存できる設計は 256 KiB までです");
    }
    let mut r = snapshot(Ok(source.to_owned()), true);
    if !r["data"]["ir"].is_object() {
        return r;
    }
    let mut file = file.lock().unwrap();
    if let Err(e) = file.write(source, base_source) {
        return config(&format!("保存できませんでした。{e}"));
    }
    file.last = Ok(source.to_owned());
    r["data"]["saved"] = json!(true);
    file.tx.send_replace(Arc::new(r.clone()));
    r
}

fn snapshot(source: Result<String, String>, can_save: bool) -> Value {
    let mut report = match source {
        Ok(src) => {
            let mut r = api("check", &json!({"source":src}), None, "");
            r["data"]["source"] = json!(src);
            r
        }
        Err(msg) => config(&msg),
    };
    report["data"]["can_save"] = json!(can_save);
    report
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
        "check" | "simulate" | "explain" | "export" | "format" | "save"
    ) {
        return Json(config("未定義の API です"));
    }
    Json(
        tokio::task::spawn_blocking(move || match serde_json::from_slice(&body) {
            Ok(q) if action == "save" => save(&app, &q),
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
            &app.base,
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
    watch_file: Option<PathBuf>,
) -> std::io::Result<(String, tokio::task::JoinHandle<std::io::Result<()>>)> {
    let listener = TcpListener::bind((host, port)).await?;
    let addr = listener.local_addr()?;
    let base = format!("http://{addr}");
    let has_file = source.is_some();
    let can_save = watch_file.is_some() && !addr.ip().is_unspecified();
    let last = Ok(source.unwrap_or_else(|| LOGIN.to_string()));
    let (tx, latest) = watch::channel(Arc::new(snapshot(last.clone(), can_save)));
    let watched = watch_file.map(|path| {
        let file = Arc::new(Mutex::new(Watched { path, last, tx }));
        let weak = Arc::downgrade(&file);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(250)).await;
                let Some(file) = weak.upgrade() else { break };
                tokio::task::spawn_blocking(move || file.lock().unwrap().poll(can_save))
                    .await
                    .unwrap();
            }
        });
        file
    });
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
        .with_state(App {
            has_file,
            can_save,
            watched,
            base: base.clone(),
            latest,
        });
    Ok((
        base,
        tokio::spawn(async move { axum::serve(listener, router).await }),
    ))
}
