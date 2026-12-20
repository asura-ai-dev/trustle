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
use std::{convert::Infallible, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::watch};
use tokio_stream::{wrappers::WatchStream, StreamExt};
use trustle_check::{response, LOGIN};

#[derive(Clone)]
struct App {
    has_file: bool,
    base: String,
    latest: watch::Receiver<Arc<Value>>,
}
fn snapshot(source: Result<String, String>) -> Value {
    match source {
        Ok(src) => {
            let mut r = api("check", &json!({"source":src}), None, "");
            r["data"]["source"] = json!(src);
            r
        }
        Err(msg) => config(&msg),
    }
}
async fn live(State(app): State<App>) -> impl IntoResponse {
    Sse::new(
        WatchStream::new(app.latest)
            .map(|v| Ok::<_, Infallible>(Event::default().data(v.to_string()))),
    )
    .keep_alive(KeepAlive::default())
}
async fn call(Path(action): Path<String>, body: Bytes) -> Json<Value> {
    if !matches!(action.as_str(), "check" | "simulate" | "explain" | "export") {
        return Json(config("未定義の API です"));
    }
    Json(
        tokio::task::spawn_blocking(move || match serde_json::from_slice(&body) {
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
    let local = addr.ip().is_loopback();
    if local && host != addr.to_string() && host != format!("localhost:{}", addr.port()) {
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
    let mut last = Ok(source.unwrap_or_else(|| LOGIN.to_string()));
    let (tx, latest) = watch::channel(Arc::new(snapshot(last.clone())));
    if let Some(path) = watch_file {
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(250)).await;
                let path = path.clone();
                let current = tokio::task::spawn_blocking(move || {
                    std::fs::read_to_string(path).map_err(|e| e.to_string())
                })
                .await
                .unwrap();
                if current != last {
                    last = current.clone();
                    let r = tokio::task::spawn_blocking(move || snapshot(current))
                        .await
                        .unwrap();
                    if tx.send(Arc::new(r)).is_err() {
                        break;
                    }
                }
            }
        });
    }
    let health = || async {
        let workers = tokio::task::spawn_blocking(trustle_worker::available_workers)
            .await
            .unwrap();
        Json(response(json!({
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
            base: base.clone(),
            latest,
        });
    Ok((
        base,
        tokio::spawn(async move { axum::serve(listener, router).await }),
    ))
}
