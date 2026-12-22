use crate::service::config;
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{sse::Event, Html, IntoResponse, Response, Sse},
    routing::get,
    Json, Router,
};
use clap::Subcommand;
use serde_json::{json, Value};
use std::{
    convert::Infallible,
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
use tokio::sync::watch;
use tokio_stream::{wrappers::WatchStream, StreamExt};
use trustle_check::response;
use trustle_living::{self as living, Options, Result, DIR};

#[derive(Subcommand)]
pub enum Action {
    Init {
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        include: Vec<String>,
    },
    Build {
        paths: Vec<String>,
        #[arg(long)]
        note: Option<String>,
    },
    Status {
        #[arg(long)]
        check: bool,
    },
    Note {
        slug: String,
        note: String,
    },
    Remove {
        slug: String,
    },
    Serve {
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 3457)]
        port: u16,
        #[arg(long)]
        allow_host: Vec<String>,
    },
    Watch,
    Hook {
        #[arg(long, default_value = "git")]
        cli: String,
    },
}
fn project(file: Option<&Path>) -> Result<PathBuf> {
    living::root(file.unwrap_or(Path::new(".")))
}
pub async fn command(action: Action, json: bool) -> Result<Value> {
    let root = project(None)?;
    let mut opts = Options::default();
    match action {
        Action::Init { title, include } => {
            opts.init = true;
            opts.title = title;
            opts.include = include
        }
        Action::Build { paths, note } => {
            let cwd = env::current_dir()?;
            opts.paths = paths
                .into_iter()
                .map(|p| cwd.join(p).to_string_lossy().into_owned())
                .collect();
            opts.note = note
        }
        Action::Status { check } => {
            opts.status = true;
            opts.strict = check
        }
        Action::Note { slug, note } => {
            opts.annotate = Some(slug);
            opts.note = Some(note)
        }
        Action::Remove { slug } => opts.remove = Some(slug),
        Action::Watch => {
            refresh(&root, None, false)?;
            monitor(root, None).await;
            unreachable!()
        }
        Action::Serve {
            host,
            port,
            allow_host,
        } => return serve(root, host, port, allow_host, json).await,
        Action::Hook { cli } => {
            hook(cli);
            return Ok(Value::Null);
        }
    }
    living::run(&root, opts)
}

pub fn sync(file: Option<&Path>, proof: Option<&Value>) {
    let Ok(root) = project(file) else { return };
    if !living::initialized(&root) {
        return;
    }
    if let Err(e) = living::run(
        &root,
        Options {
            proof,
            ..Default::default()
        },
    ) {
        living::log(
            &root,
            if proof.is_some() { "prove" } else { "save" },
            "error",
            &e.to_string(),
        )
    }
}
pub fn mcp(action: &str, args: &Value, file: Option<&Path>) -> Value {
    let call = || -> Result<Value> {
        let root = project(file)?;
        let mut opts = Options {
            status: action != "living_build",
            ..Default::default()
        };
        if !opts.status {
            if let Some(paths) = args.get("paths") {
                opts.paths = serde_json::from_value(paths.clone())?
            }
            if let Some(note) = args.get("note") {
                opts.note = Some(serde_json::from_value(note.clone())?)
            }
        }
        let r = living::run(&root, opts)?;
        if action != "living_url" {
            return Ok(r);
        }
        let data = &r["data"];
        let base = data["url"].as_str().unwrap().trim_end_matches('/');
        let mut urls = json!({});
        for row in data["designs"].as_array().unwrap() {
            if row["version"] == 0 {
                continue;
            }
            let slug = row["slug"].as_str().unwrap();
            urls[slug] = json!(format!("{base}/d/{slug}"))
        }
        let url = if let Some(slug) = args.get("slug") {
            urls[slug.as_str().ok_or("slug を指定してください")?]
                .as_str()
                .ok_or("確定版がありません")?
        } else {
            data["url"].as_str().unwrap()
        };
        Ok(response(
            json!({"url":url,"designs":urls,"hint_for_ai":"配信していない場合は trustle living serve を起動してください"}),
        ))
    };
    call().unwrap_or_else(|e| config(&e.to_string()))
}

pub fn hook(cli: String) {
    if env::var("TRUSTLE_LIVING_HOOK").as_deref() == Ok("1") {
        return;
    }
    env::set_var("TRUSTLE_LIVING_HOOK", "1");
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = vec![];
        let _ = std::io::stdin().take(256 * 1024).read_to_end(&mut bytes);
        let _ = tx.send(serde_json::from_slice::<Value>(&bytes).unwrap_or_default());
    });
    let input = rx
        .recv_timeout(Duration::from_millis(50))
        .unwrap_or_default();
    let event = input["hook_event_name"]
        .as_str()
        .or_else(|| input["hookEventName"].as_str())
        .or_else(|| input["event"].as_str())
        .unwrap_or_default();
    let cwd = [
        &input["cwd"],
        &input["workspaceRoot"],
        &input["workspacePaths"][0],
    ]
    .into_iter()
    .find_map(Value::as_str)
    .map(PathBuf::from)
    .or_else(|| {
        env::var_os("CLAUDE_PROJECT_DIR")
            .or_else(|| env::var_os("GROK_WORKSPACE_ROOT"))
            .map(PathBuf::from)
    })
    .unwrap_or_else(|| ".".into());
    let (tx, rx) = mpsc::channel();
    let timeout = || json!(["時間切れで確認待ち（次回再検査）"]);
    let name = cli.clone();
    std::thread::spawn(move || {
        let Ok(root) = living::root(&cwd) else { return };
        if !living::initialized(&root) {
            return;
        }
        let opts = Options {
            hook: Some(&name),
            deadline: Some(start + Duration::from_millis(685)),
            ..Default::default()
        };
        match living::run(&root, opts) {
            Ok(r) => {
                let _ = tx.send(r["data"]["messages"].clone());
            }
            Err(e) => {
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::TimedOut)
                {
                    let _ = tx.send(timeout());
                }
                living::log(&root, &name, "error", &e.to_string());
            }
        }
    });
    let msg = rx
        .recv_timeout(Duration::from_millis(765).saturating_sub(start.elapsed()))
        .unwrap_or_else(|e| match e {
            mpsc::RecvTimeoutError::Timeout => timeout(),
            mpsc::RecvTimeoutError::Disconnected => Value::Null,
        });
    let mut out = std::io::stdout();
    if cli == "agy" {
        let _ = writeln!(
            out,
            "{}",
            if event == "Stop" {
                json!({"decision":""})
            } else {
                json!({})
            }
        );
    } else if let Some(lines) = msg.as_array().filter(|a| !a.is_empty()) {
        let line = format!(
            "Trustle: {}",
            lines
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("。")
        );
        if cli == "git" {
            let _ = writeln!(out, "{line}");
        } else if event == "PostToolUse" {
            let _ = writeln!(
                out,
                "{}",
                json!({"hookSpecificOutput":{"hookEventName":event,"additionalContext":line}})
            );
        }
    }
}

fn refresh(root: &Path, url: Option<String>, polling: bool) -> Result<(Value, String)> {
    let r = living::run(
        root,
        Options {
            url,
            polling,
            ..Default::default()
        },
    )?;
    let html = fs::read_to_string(root.join(DIR).join("index.html"))?;
    Ok((r, html))
}
async fn monitor(root: PathBuf, tx: Option<watch::Sender<String>>) {
    loop {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let path = root.clone();
        let result = tokio::task::spawn_blocking(move || refresh(&path, None, true)).await;
        if let Some(tx) = &tx {
            let revision = match result {
                Ok(Ok((_, page))) => living::hash(page.as_bytes()),
                _ => "unavailable".into(),
            };
            tx.send_if_modified(|v| {
                if v != &revision {
                    *v = revision;
                    true
                } else {
                    false
                }
            });
        }
    }
}
#[derive(Clone)]
struct Site {
    root: PathBuf,
    live: watch::Receiver<String>,
}
async fn live(State(site): State<Site>) -> impl IntoResponse {
    Sse::new(WatchStream::new(site.live).map(|v| Ok::<_, Infallible>(Event::default().data(v))))
        .keep_alive(Default::default())
}
async fn page(State(site): State<Site>, uri: axum::http::Uri) -> Response {
    if uri.path() == "/api/living" {
        return match tokio::task::spawn_blocking(move || {
            living::run(
                &site.root,
                Options {
                    dashboard: true,
                    ..Default::default()
                },
            )
        })
        .await
        {
            Ok(Ok(r)) => Json(r).into_response(),
            _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        };
    }
    let Ok(Ok((_, html))) =
        tokio::task::spawn_blocking(move || refresh(&site.root, None, false)).await
    else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let rev = living::hash(html.as_bytes());
    let script = format!(
        r#"const stream = new EventSource("/api/living/live");
      stream.onmessage = event => {{ if (event.data !== "{rev}") location.reload(); }};"#
    );
    let Some((before, after)) = html.rsplit_once("/*LIVING_LIVE*/") else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    Html(format!("{before}{script}{after}")).into_response()
}
async fn serve(
    root: PathBuf,
    host: String,
    port: u16,
    hosts: Vec<String>,
    json: bool,
) -> Result<Value> {
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
    let addr = listener.local_addr()?;
    let url = format!("http://{addr}/");
    let (_, html) = refresh(&root, Some(url.clone()), false)?;
    let (tx, live_rx) = watch::channel(living::hash(html.as_bytes()));
    let app = Router::new()
        .route("/", get(page))
        .route("/d/{slug}", get(page))
        .route("/d/{slug}/v/{n}", get(page))
        .route("/api/living", get(page))
        .route("/api/living/live", get(live))
        .route(
            "/health",
            get(|| async { Json(response(json!({"living":true}))) }),
        )
        .with_state(Site {
            root: root.clone(),
            live: live_rx,
        })
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            let allowed = req
                .headers()
                .get("host")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| {
                    let Ok(a) = v.parse::<axum::http::uri::Authority>() else {
                        return false;
                    };
                    !v.contains('@')
                        && (v == addr.to_string()
                            || (addr.ip().is_loopback()
                                && v == format!("localhost:{}", addr.port()))
                            || hosts.iter().any(|h| {
                                h.eq_ignore_ascii_case(a.host())
                                    || h.eq_ignore_ascii_case(v)
                                    || (h == "*.ts.net"
                                        && a.host().to_ascii_lowercase().ends_with(".ts.net"))
                            }))
                });
            async move {
                if !allowed {
                    return StatusCode::FORBIDDEN.into_response();
                }
                let mut res = next.run(req).await;
                res.headers_mut()
                    .insert("cache-control", "no-store".parse().unwrap());
                res
            }
        }));
    if json {
        println!("{}", response(json!({"url":url})))
    } else {
        println!("{url}")
    }
    tokio::spawn(monitor(root, Some(tx)));
    axum::serve(listener, app).await?;
    Ok(response(json!({})))
}

// Exercise the same storage and proof comparison as the CLI, in an isolated project.
pub fn selftest(only: Option<&str>) -> Value {
    let names = ["living_comment", "living_ids", "living_stale_proof"];
    if only.is_some_and(|n| !names.contains(&n)) {
        return trustle_check::selftest(only);
    }
    let mut report = if only.is_none() {
        trustle_check::selftest(None)
    } else {
        response(json!({"cases":[]}))
    };
    fn exercise() -> Result<[bool; 3]> {
        use trustle_check::LOGIN;
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let path = root.join("first.trustle");
        fs::write(&path, LOGIN)?;
        let initial = living::run(
            root,
            Options {
                init: true,
                ..Default::default()
            },
        )?;
        let id = &initial["data"]["designs"][0]["id"];
        let mut proof = trustle_check::check(
            &trustle_core::parse(LOGIN).unwrap(),
            trustle_check::LIMIT,
            trustle_check::DEPTH,
            false,
        );
        proof["data"]["worker"] = json!("ssh");
        proof["data"]["target"] = json!("rattle");
        proof["data"]["proved"] = json!(true);
        fs::write(&path, format!("// comment\n{LOGIN}"))?;
        let same = living::run(
            root,
            Options {
                proof: Some(&proof),
                ..Default::default()
            },
        )?;
        fs::write(&path, LOGIN.replace("未ログイン", "開始"))?;
        let edited = living::run(
            root,
            Options {
                status: true,
                ..Default::default()
            },
        )?;
        living::run(
            root,
            Options {
                remove: Some("first".into()),
                ..Default::default()
            },
        )?;
        fs::write(root.join("second.trustle"), LOGIN)?;
        let next = living::run(root, Options::default())?;
        Ok([
            same["data"]["designs"][0]["version"] == 1,
            *id == "D1" && next["data"]["designs"][0]["id"] == "D2",
            same["data"]["designs"][0]["proof"] == "proved"
                && edited["data"]["designs"][0]["proof"] == "stale",
        ])
    }
    let results = match exercise() {
        Ok(v) => v,
        Err(e) => return config(&e.to_string()),
    };
    let cases = report["data"]["cases"].as_array_mut().unwrap();
    for (name, passed) in names.into_iter().zip(results) {
        if only.is_none_or(|v| v == name) {
            cases.push(json!({"name":name,"passed":passed}))
        }
    }
    let total = cases.len();
    let passed = cases.iter().filter(|c| c["passed"] == true).count();
    report["data"]["total"] = json!(total);
    report["data"]["passed"] = json!(passed);
    if passed != total {
        report["ok"] = json!(false);
        report["status"] = json!("failed")
    }
    report
}
