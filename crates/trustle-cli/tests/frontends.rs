use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpStream, UdpSocket},
    process::{Child, Command, Stdio},
    time::Duration,
};
use trustle_check::{BUGGY, LOGIN};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_trustle"))
}
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn request(addr: &str, method: &str, path: &str, body: Value) -> String {
    let body = if method == "POST" {
        body.to_string()
    } else {
        String::new()
    };
    let result = raw_request(addr, method, path, addr, &body);
    assert!(result.starts_with("HTTP/1.1 200"), "{result}");
    result.split_once("\r\n\r\n").unwrap().1.into()
}
fn raw_request(addr: &str, method: &str, path: &str, host: &str, body: &str) -> String {
    let mut socket = TcpStream::connect(addr).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    // A rejected Host can trigger an early 403. Send headers and body together
    // so the peer doesn't close while a formatting fragment is still in flight.
    let request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len());
    socket.write_all(request.as_bytes()).unwrap();
    let mut result = String::new();
    socket.read_to_string(&mut result).unwrap();
    result
}
fn decode(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

#[test]
fn same_report_across_processes() {
    let mut server = Server(
        cli()
            .args(["serve", "--port", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let base = BufReader::new(server.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    let addr = base.strip_prefix("http://").unwrap();
    assert!(request(addr, "GET", "/", Value::Null).contains("app.js"));
    assert!(request(addr, "GET", "/app.js", Value::Null).contains("api/live"));
    assert_eq!(
        decode(&request(addr, "GET", "/health", Value::Null))["data"]["can_save"],
        false
    );
    let refused = decode(&request(
        addr,
        "POST",
        "/api/save",
        json!({"source":LOGIN,"base_source":LOGIN}),
    ));
    assert_eq!(refused["diagnostics"][0]["code"], "CONFIG");
    let tools = decode(&request(
        addr,
        "POST",
        "/mcp",
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    ));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 13);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.trustle");
    for (src, exit) in [(BUGGY, 1), (LOGIN, 0), ("model bad", 1)] {
        std::fs::write(&path, src).unwrap();
        let r = cli().args(["check", "--json"]).arg(&path).output().unwrap();
        assert_eq!(r.status.code(), Some(exit));
        let expected: Value = serde_json::from_slice(&r.stdout).unwrap();
        let args = json!({"source":src});
        assert_eq!(
            expected,
            decode(&request(addr, "POST", "/api/check", args.clone()))
        );
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"check_design","arguments":args}});
        let http = decode(&request(addr, "POST", "/mcp", call.clone()));
        assert_eq!(expected, http["result"]["structuredContent"]);
        let mut child = cli()
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{call}").unwrap();
        let stdio = child.wait_with_output().unwrap();
        assert!(stdio.status.success());
        assert_eq!(
            http,
            serde_json::from_slice::<Value>(&stdio.stdout).unwrap()
        );
    }
}
#[test]
fn skill_and_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let out = cli()
        .args(["skill", "install", "--target", "project"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        std::fs::read(dir.path().join(".agents/skills/trustle/SKILL.md")).unwrap(),
        cli().args(["skill", "print"]).output().unwrap().stdout
    );
    assert_eq!(
        cli()
            .args(["check", "--json"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    let file = dir.path().join("m.trustle");
    std::fs::write(&file, LOGIN).unwrap();
    assert_eq!(
        cli()
            .env_remove("TRUSTLE_SSH_HOST")
            .args(["prove", "--worker", "ssh", "--json"])
            .arg(file)
            .output()
            .unwrap()
            .status
            .code(),
        Some(3)
    );
}

fn watch_server(host: &str, file: &std::path::Path) -> (Server, String) {
    let mut server = Server(
        cli()
            .args(["serve", "--host", host, "--port", "0", "--watch"])
            .arg(file)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let url = BufReader::new(server.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    (server, url.strip_prefix("http://").unwrap().to_owned())
}

fn live_events(addr: &str) -> impl Iterator<Item = Value> {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    write!(stream, "GET /api/live HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    BufReader::new(stream)
        .lines()
        .filter_map(|line| line.unwrap().strip_prefix("data: ").map(decode))
}

#[test]
fn concrete_non_loopback_rejects_foreign_host_even_with_matching_origin() {
    // UDP connect selects a local interface without sending a packet.
    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    if socket.connect("192.0.2.1:80").is_err() {
        eprintln!("非ループバックの IPv4 経路がないためスキップ");
        return;
    }
    let ip = socket.local_addr().unwrap().ip();
    assert!(!ip.is_loopback() && !ip.is_unspecified());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model.trustle");
    std::fs::write(&file, LOGIN).unwrap();
    let (_server, addr) = watch_server(&ip.to_string(), &file);
    assert_eq!(
        decode(&request(&addr, "GET", "/health", Value::Null))["data"]["can_save"],
        true
    );
    let body = json!({"source":BUGGY, "base_source":LOGIN}).to_string();
    let port = addr.split_once(':').unwrap().1;
    for name in ["evil.example", "localhost"] {
        let host = format!("{name}:{port}\r\nOrigin: http://{name}:{port}");
        assert!(raw_request(&addr, "POST", "/api/save", &host, &body).starts_with("HTTP/1.1 403"));
    }
    assert_eq!(std::fs::read_to_string(file).unwrap(), LOGIN);
}

#[test]
fn unspecified_bind_disables_http_mcp_living_writes() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = root.join("a.trustle");
    fs::write(&file, LOGIN).unwrap();
    isolated_run(root, "living init", 0);
    let base = root.join(".trustle-living");
    let published =
        || ["ledger.json", "a/state.json", "index.html"].map(|f| fs::read(base.join(f)).unwrap());
    let before = published();
    let (_server, bound) = watch_server("0.0.0.0", &file);
    let addr = bound.replace("0.0.0.0", "127.0.0.1");
    let call =
        |name, args| decode(&request(&addr, "POST", "/mcp", tool(name, args)))["result"].clone();
    let refused = call("living_build", json!({}));
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(refused["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("読み取り専用"));
    let proof = call("prove_design", json!({"target":"rattle","worker":"fake"}));
    assert_eq!(proof["structuredContent"]["data"]["target"], "rattle");
    assert_eq!(call("living_status", json!({}))["isError"], false);
    assert!(published() == before);
}

#[test]
fn unspecified_bind_keeps_watching_but_disables_save() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model.trustle");
    std::fs::write(&file, LOGIN).unwrap();
    let (_server, bound) = watch_server("0.0.0.0", &file);
    let addr = &bound.replace("0.0.0.0", "127.0.0.1");
    assert_eq!(
        decode(&request(addr, "GET", "/health", Value::Null))["data"]["can_save"],
        false
    );
    let mut q = proposals();
    q["base_source"] = json!(LOGIN);
    assert_eq!(
        decode(&request(addr, "POST", "/api/options", q))["ok"],
        true
    );
    assert_eq!(
        decode(&request(
            addr,
            "POST",
            "/api/options/select",
            json!({"option_id":"b","base_source":LOGIN})
        ))["ok"],
        false
    );
    let mut events = live_events(addr);
    assert_eq!(events.next().unwrap()["data"]["can_save"], false);
    let refused = decode(&request(
        addr,
        "POST",
        "/api/save",
        json!({"source":BUGGY,"base_source":LOGIN}),
    ));
    assert_eq!(refused["diagnostics"][0]["code"], "CONFIG");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), LOGIN);
    std::fs::write(&file, BUGGY).unwrap();
    let update = events
        .find(|event| event["data"]["source"] == BUGGY)
        .unwrap();
    assert_eq!(update["data"]["can_save"], false);
}

#[test]
fn watched_file_pushes_a_new_result() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model.trustle");
    std::fs::write(&file, BUGGY).unwrap();
    let (_server, addr) = watch_server("127.0.0.1", &file);
    let addr = addr.as_str();
    let mut events = live_events(addr);
    let initial = events.next().unwrap();
    assert_eq!(initial["diagnostics"][0]["code"], "E101");
    assert_eq!(initial["data"]["can_save"], true);
    assert_eq!(
        decode(&request(addr, "GET", "/health", Value::Null))["data"]["can_save"],
        true
    );
    let begin = std::time::Instant::now();
    std::fs::write(&file, LOGIN).unwrap();
    let update = events
        .find(|event| event["data"]["source"] == LOGIN)
        .unwrap();
    assert_eq!(update["status"], "passed");
    eprintln!("SSE update in {:?}", begin.elapsed());
    assert!(begin.elapsed() < Duration::from_secs(1));

    for host in [
        "invalid.local".to_owned(),
        format!("{addr}\r\nOrigin: https://invalid.local"),
    ] {
        let body = json!({"source":BUGGY,"base_source":LOGIN}).to_string();
        assert!(raw_request(addr, "POST", "/api/save", &host, &body).starts_with("HTTP/1.1 403"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), LOGIN);
    }
    for path in ["/api/save", "/api/format"] {
        let raw = raw_request(addr, "POST", path, addr, "{");
        let result = decode(raw.split_once("\r\n\r\n").unwrap().1);
        assert_eq!(result["diagnostics"][0]["code"], "CONFIG");
    }
    let save = |q| decode(&request(addr, "POST", "/api/save", q));
    for (q, code) in [
        (json!({"source":"model bad","base_source":LOGIN}), "E001"),
        (
            json!({"source":"x".repeat(262145),"base_source":LOGIN}),
            "CONFIG",
        ),
        (json!({"source":BUGGY}), "CONFIG"),
        (json!({"source":BUGGY,"base_source":null}), "CONFIG"),
        (json!({"source":BUGGY,"base_source":BUGGY}), "CONFIG"),
        (json!({}), "CONFIG"),
    ] {
        assert_eq!(save(q)["diagnostics"][0]["code"], code);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), LOGIN);
    }
    // A valid design may still violate an invariant.
    let saved = save(json!({"source":BUGGY, "base_source":LOGIN}));
    assert_eq!(saved["data"]["saved"], true);
    assert_eq!(saved["data"]["can_save"], true);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), BUGGY);
    assert_eq!(events.next().unwrap(), saved);
    assert_eq!(
        save(json!({"source":LOGIN,"base_source":BUGGY}))["status"],
        "passed"
    );
}

#[test]
fn stdio_reads_each_revision_and_recovers_after_bad_utf8() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("watch.trustle");
    std::fs::write(&file, LOGIN).unwrap();
    let mut server = Server(
        cli()
            .args(["mcp", "--file"])
            .arg(&file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut input = server.0.stdin.take().unwrap();
    let mut lines = BufReader::new(server.0.stdout.take().unwrap()).lines();
    let mut send = |bytes: &[u8]| {
        input.write_all(bytes).unwrap();
        writeln!(input).unwrap();
        let msg = decode(&lines.next().unwrap().unwrap());
        assert_eq!(msg["jsonrpc"], "2.0");
        msg
    };
    let call = |args: Value| {
        json!({"jsonrpc":"2.0","method":"tools/call","id":1,"params":{"name":"check_design","arguments":args}}).to_string()
    };
    for (src, expected) in [(LOGIN, "passed"), (BUGGY, "failed"), (LOGIN, "passed")] {
        std::fs::write(&file, src).unwrap();
        let r = send(call(json!({})).as_bytes());
        assert_eq!(r["result"]["structuredContent"]["status"], expected);
        assert_eq!(send(b"\xff")["error"]["code"], -32700);
    }
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        send(call(json!({})).as_bytes())["result"]["structuredContent"]["diagnostics"][0]["code"],
        "CONFIG"
    );
    assert_eq!(
        send(call(json!({"source":BUGGY})).as_bytes())["result"]["structuredContent"]
            ["diagnostics"][0]["code"],
        "E101"
    );
    assert_eq!(
        send(call(json!({"source":LOGIN,"max_depth":10001})).as_bytes())["result"]
            ["structuredContent"]["diagnostics"][0]["code"],
        "CONFIG"
    );
}

#[test]
fn remote_limits_health_and_preview() {
    let mut server = Server(
        cli()
            .args(["serve", "--port", "0"])
            .env_remove("TRUSTLE_SSH_HOST")
            .env_remove("TRUSTLE_DOCKER_IMAGE")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let url = BufReader::new(server.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    let addr = url.strip_prefix("http://").unwrap();
    let tools = |name: &str, args: Value| {
        decode(&request(addr,"POST","/mcp",json!({"jsonrpc":"2.0","method":"tools/call","id":1,"params":{"name":name,"arguments":args}})))["result"]["structuredContent"].clone()
    };
    for (key, n) in [
        ("max_states", 4294967295u64),
        ("max_states", 500001),
        ("max_depth", 10001),
    ] {
        let args = json!({"source":LOGIN,key:n});
        let api = decode(&request(addr, "POST", "/api/check", args.clone()));
        assert_eq!(api["diagnostics"][0]["code"], "CONFIG");
        assert_eq!(api, tools("check_design", args));
    }
    assert_eq!(
        tools(
            "check_design",
            json!({"source":LOGIN,"max_states":500000,"max_depth":10000})
        )["ok"],
        true
    );
    assert_eq!(
        tools("preview_url", json!({"source":"invalid"}))["diagnostics"][0]["code"],
        "E001"
    );
    assert!(tools("preview_url", json!({"source":LOGIN}))["data"]["url"]
        .as_str()
        .unwrap()
        .starts_with(&format!("{url}/#s=")));
    let health = decode(&request(addr, "GET", "/health", Value::Null));
    let workers = health["data"]["workers"].as_array().unwrap();
    assert!(workers.contains(&json!("fake")));
    assert!(!workers.contains(&json!("ssh")) && !workers.contains(&json!("docker")));
}

#[test]
fn skill_preserves_edits_and_continues() {
    let dir = tempfile::tempdir().unwrap();
    let path = |k: &str| dir.path().join(format!(".{k}/skills/trustle/SKILL.md"));
    let first = path("claude");
    std::fs::create_dir_all(first.parent().unwrap()).unwrap();
    std::fs::create_dir_all(dir.path().join(".codex")).unwrap();
    let run = |args: &[&str]| {
        let out = cli()
            .env("HOME", dir.path())
            .args(["skill", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    for action in ["install", "uninstall"] {
        std::fs::write(&first, "edited").unwrap();
        let r = run(&[action]);
        assert_eq!(r["data"]["skipped"], json!([first]));
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "edited");
        for k in ["codex", "agents"] {
            assert_eq!(path(k).exists(), action == "install");
        }
        run(&[action, "--force"]);
        assert_eq!(first.exists(), action == "install");
        if first.exists() {
            assert_ne!(std::fs::read_to_string(&first).unwrap(), "edited");
        }
        let help = String::from_utf8(
            cli()
                .args(["skill", action, "--help"])
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap();
        for part in [
            "~/.claude/skills",
            "~/.codex/skills",
            "~/.agents/skills",
            "./.agents/skills",
            "無指定",
            "--force",
        ] {
            assert!(help.contains(part), "{help}");
        }
    }
}

#[test]
fn skills_install_as_folders_and_uninstall_cleanly() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out)
            } else {
                out.push(path)
            }
        }
    }
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
    let mut shipped = vec![];
    walk(&source, &mut shipped);
    let shipped: Vec<_> = shipped
        .iter()
        .map(|p| p.strip_prefix(&source).unwrap().to_owned())
        .collect();
    for file in [
        "trustle/SKILL.md",
        "trustle/references/design-and-spec.md",
        "trustle/references/options-and-review.md",
        "trustle/references/living-and-rattle.md",
        "trustle/references/gotchas.md",
        "trustle-init/SKILL.md",
        "trustle-init/references/cli-hooks-guide.md",
        "trustle-init/references/mcp-and-rattle-setup.md",
    ] {
        assert!(shipped.contains(&file.into()), "{file}");
    }
    assert_eq!(shipped.len(), 8);

    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let work = dir.path().join("work");
    for d in [home.join(".claude"), home.join(".codex"), work.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let run = |args: &[&str]| {
        let out = cli()
            .env("HOME", &home)
            .current_dir(&work)
            .args(["skill", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let roots = [
        home.join(".claude/skills"),
        home.join(".codex/skills"),
        home.join(".agents/skills"),
    ];
    let project = work.join(".agents/skills");
    let same = |root: &std::path::Path| {
        for file in &shipped {
            assert_eq!(
                std::fs::read(root.join(file)).unwrap(),
                std::fs::read(source.join(file)).unwrap(),
                "{}",
                file.display()
            );
        }
        let mut placed = vec![];
        walk(root, &mut placed);
        placed.len()
    };

    let r = run(&["install"]);
    assert_eq!(r["data"]["installed"], true);
    assert_eq!(r["data"]["skipped"], json!([]));
    assert_eq!(r["data"]["skills"], json!(["trustle", "trustle-init"]));
    assert_eq!(r["data"]["paths"].as_array().unwrap().len(), 24);
    for root in &roots {
        assert_eq!(same(root), 8);
    }
    assert!(!project.exists());
    let r = run(&["install", "--target", "project"]);
    assert_eq!(r["data"]["paths"].as_array().unwrap().len(), 8);
    assert_eq!(same(&project), 8);

    // Every shipped file can also be read without installing anything.
    for file in &shipped {
        let mut parts = file.components();
        let skill = parts.next().unwrap().as_os_str().to_str().unwrap();
        let out = cli()
            .args(["skill", "print", "--skill", skill, "--file"])
            .arg(parts.as_path())
            .output()
            .unwrap();
        assert_eq!(out.stdout, std::fs::read(source.join(file)).unwrap());
    }
    let missing = cli()
        .args(["skill", "print", "--file", "references/none.md", "--json"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));

    // Neighbours and files the person added survive. Edited files need --force.
    let other = roots[0].join("other/SKILL.md");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, "other").unwrap();
    let mine = roots[1].join("trustle/references/mine.md");
    std::fs::write(&mine, "mine").unwrap();
    let edited = roots[2].join("trustle-init/references/cli-hooks-guide.md");
    std::fs::write(&edited, "edited").unwrap();

    let r = run(&["uninstall"]);
    assert_eq!(r["data"]["installed"], false);
    assert_eq!(r["data"]["skipped"], json!([edited]));
    assert_eq!(r["diagnostics"][0]["code"], "SKILL_EDITED");
    assert!(r["diagnostics"][0]["hint_for_ai"]
        .as_str()
        .unwrap()
        .contains("--force"));
    // The skill with an edited file stays whole: 24 - its 3 files.
    assert_eq!(r["data"]["paths"].as_array().unwrap().len(), 21);
    let left = |root: &std::path::Path| {
        let mut files = vec![];
        walk(root, &mut files);
        files.sort();
        files
    };
    assert_eq!(left(&roots[0]), [other]);
    assert!(!roots[0].join("trustle").exists() && !roots[0].join("trustle-init").exists());
    assert_eq!(left(&roots[1]), [mine]);
    assert!(!roots[1].join("trustle-init").exists());
    let kept = left(&roots[2]);
    assert_eq!(kept.len(), 3);
    assert!(kept.contains(&edited) && kept.contains(&roots[2].join("trustle-init/SKILL.md")));
    assert!(!roots[2].join("trustle").exists());
    assert_eq!(same(&project), 8);

    let r = run(&["uninstall", "--force"]);
    assert_eq!(r["data"]["paths"].as_array().unwrap().len(), 3);
    assert_eq!(r["diagnostics"], json!([]));
    assert!(!roots[2].join("trustle-init").exists());
    run(&["uninstall", "--target", "project"]);
    assert!(left(&project).is_empty());
    assert!(!project.join("trustle").exists() && !project.join("trustle-init").exists());
    assert_eq!(run(&["uninstall"])["data"]["paths"], json!([]));
}

/// Runs `trustle skill …` with a throwaway HOME. Returns the exit code and report.
fn skill_in(home: &std::path::Path, work: &std::path::Path, args: &[&str]) -> (i32, Value) {
    let out = cli()
        .env("HOME", home)
        .current_dir(work)
        .args(["skill", "--json"])
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        serde_json::from_slice(&out.stdout).unwrap(),
    )
}
fn tree(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Option<Vec<u8>>)> {
    let mut out = vec![];
    let mut todo = vec![dir.to_owned()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.symlink_metadata().unwrap().is_dir() {
                todo.push(path.clone());
                out.push((path, None))
            } else {
                // A dangling link has no bytes; its target path is what must not change.
                let bytes = std::fs::read(&path).unwrap_or_else(|_| {
                    std::fs::read_link(&path)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned()
                        .into_bytes()
                });
                out.push((path, Some(bytes)))
            }
        }
    }
    out.sort();
    out
}

#[cfg(unix)]
#[test]
fn skill_refuses_symlinks_and_changes_nothing() {
    use std::os::unix::fs::symlink;
    for (case, action) in [
        ("references", "install"),
        ("references", "uninstall"),
        ("dangling", "install"),
        ("dangling", "uninstall"),
        ("folder", "install"),
        ("folder", "uninstall"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        // A full, healthy install first, so that there is something to lose.
        assert_eq!(skill_in(&home, &home, &["install"]).0, 0);
        // The same names as the shipped files, sitting outside the skill folders.
        for name in ["SKILL.md", "gotchas.md", "design-and-spec.md"] {
            std::fs::write(outside.join(name), "outside").unwrap();
        }
        let skill = home.join(".agents/skills/trustle");
        let link = match case {
            "references" => {
                std::fs::remove_dir_all(skill.join("references")).unwrap();
                symlink(&outside, skill.join("references")).unwrap();
                skill.join("references")
            }
            "dangling" => {
                std::fs::remove_file(skill.join("SKILL.md")).unwrap();
                symlink(outside.join("missing.md"), skill.join("SKILL.md")).unwrap();
                skill.join("SKILL.md")
            }
            _ => {
                std::fs::remove_dir_all(&skill).unwrap();
                symlink(&outside, &skill).unwrap();
                skill.clone()
            }
        };
        let before = tree(dir.path());
        for force in [&[][..], &["--force"][..]] {
            let (code, r) = skill_in(&home, &home, &[&[action], force].concat());
            assert_eq!(code, 2, "{case} {action} {r}");
            assert_eq!(r["diagnostics"][0]["code"], "CONFIG");
            let summary = r["diagnostics"][0]["summary_ja"].as_str().unwrap();
            assert!(summary.contains(link.to_str().unwrap()), "{summary}");
            assert!(summary.contains("シンボリックリンク"), "{summary}");
            assert_eq!(r["data"]["paths"], json!([]));
            // ~/.claude was fine, but it is left alone too: all or nothing.
            assert_eq!(tree(dir.path()), before, "{case} {action}");
        }
        assert!(!outside.join("missing.md").exists());
    }

    // ~/.claude/skills itself may be a link to a shared folder. That one is followed.
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let shared = dir.path().join("agent-config/skills");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::create_dir_all(&shared).unwrap();
    symlink(&shared, home.join(".claude/skills")).unwrap();
    let (code, r) = skill_in(&home, &home, &["install", "--target", "claude"]);
    assert_eq!(code, 0, "{r}");
    assert!(shared.join("trustle/references/gotchas.md").is_file());
    assert!(home
        .join(".claude/skills")
        .symlink_metadata()
        .unwrap()
        .is_symlink());
    assert_eq!(
        skill_in(&home, &home, &["uninstall", "--target", "claude"]).0,
        0
    );
    assert!(shared.is_dir() && std::fs::read_dir(&shared).unwrap().next().is_none());
    // A dangling ~/.claude/skills is an error, not a place to create.
    std::fs::remove_dir_all(dir.path().join("agent-config")).unwrap();
    let (code, r) = skill_in(&home, &home, &["install", "--target", "claude"]);
    assert_eq!(code, 2, "{r}");
    assert!(!dir.path().join("agent-config").exists());
}

#[cfg(unix)]
#[test]
fn skill_replaces_files_without_writing_through_hard_links() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let skill = home.join(".agents/skills/trustle");
    std::fs::create_dir_all(skill.join("references")).unwrap();
    let outside = dir.path().join("precious.md");
    std::fs::write(&outside, "precious").unwrap();
    for name in ["SKILL.md", "references/gotchas.md"] {
        std::fs::hard_link(&outside, skill.join(name)).unwrap();
    }
    // Without --force the edited skill is skipped as a whole.
    let (code, r) = skill_in(&home, &home, &["install"]);
    assert_eq!(code, 0);
    assert_eq!(r["data"]["skipped"].as_array().unwrap().len(), 2);
    assert!(!skill.join("references/design-and-spec.md").exists());
    // With --force the names are swapped. The other link keeps its bytes.
    let (code, r) = skill_in(&home, &home, &["install", "--force"]);
    assert_eq!(code, 0, "{r}");
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "precious");
    let shipped = cli().args(["skill", "print"]).output().unwrap().stdout;
    assert_eq!(std::fs::read(skill.join("SKILL.md")).unwrap(), shipped);
    assert_ne!(
        std::fs::read(skill.join("references/gotchas.md")).unwrap(),
        b"precious"
    );
    // No temporary file is left next to the targets.
    let names: Vec<_> = tree(&home)
        .into_iter()
        .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().all(|n| !n.starts_with(".trustle-")),
        "{names:?}"
    );
    assert_eq!(skill_in(&home, &home, &["uninstall"]).0, 0);
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "precious");
    assert!(!skill.exists());
}

#[test]
fn skill_rejects_an_empty_home() {
    let dir = tempfile::tempdir().unwrap();
    for action in ["install", "uninstall"] {
        let out = cli()
            .env("HOME", "")
            .current_dir(dir.path())
            .args(["skill", action, "--json"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        let r: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(r["diagnostics"][0]["summary_ja"]
            .as_str()
            .unwrap()
            .contains("HOME"));
        let out = cli()
            .env_remove("HOME")
            .current_dir(dir.path())
            .args(["skill", action])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
    }
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
    // The project target does not need HOME.
    let (code, _) = skill_in(
        std::path::Path::new(""),
        dir.path(),
        &["install", "--target", "project"],
    );
    assert_eq!(code, 0);
    assert!(dir.path().join(".agents/skills/trustle/SKILL.md").is_file());
}

#[test]
fn skill_upgrades_old_releases_and_keeps_edited_skills_whole() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let skill = home.join(".agents/skills/trustle");
    let entry = skill.join("SKILL.md");
    std::fs::create_dir_all(&skill).unwrap();
    let shipped = cli().args(["skill", "print"]).output().unwrap().stdout;
    // The entry file as the previous release (commit cc02b39) installed it.
    let old = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/skill-cc02b39.md");
    let old = std::fs::read(old).unwrap();
    assert_ne!(old, shipped);

    // An edited old file: nothing of that skill is touched, the other skill is placed.
    let mut edited = old.clone();
    edited.extend_from_slice("\n自分用のメモ\n".as_bytes());
    std::fs::write(&entry, &edited).unwrap();
    let (code, r) = skill_in(&home, &home, &["install"]);
    assert_eq!(code, 0);
    assert_eq!(r["data"]["skipped"], json!([entry]));
    assert_eq!(r["data"]["paths"].as_array().unwrap().len(), 3);
    assert_eq!(r["diagnostics"][0]["code"], "SKILL_EDITED");
    assert_eq!(std::fs::read(&entry).unwrap(), edited);
    assert!(!skill.join("references").exists());
    assert!(home.join(".agents/skills/trustle-init/SKILL.md").is_file());
    // Uninstall treats it the same way.
    let (code, r) = skill_in(&home, &home, &["uninstall"]);
    assert_eq!(code, 0);
    assert_eq!(r["data"]["skipped"], json!([entry]));
    assert_eq!(std::fs::read(&entry).unwrap(), edited);

    // The untouched old file is brought up to date together with its references.
    std::fs::write(&entry, &old).unwrap();
    let (code, r) = skill_in(&home, &home, &["install"]);
    assert_eq!(code, 0);
    assert_eq!(r["data"]["skipped"], json!([]));
    assert_eq!(r["diagnostics"], json!([]));
    assert_eq!(std::fs::read(&entry).unwrap(), shipped);
    for name in [
        "design-and-spec",
        "options-and-review",
        "living-and-rattle",
        "gotchas",
    ] {
        assert!(skill.join(format!("references/{name}.md")).is_file());
    }

    // New references next to an edited entry file: uninstall keeps the set together.
    std::fs::write(&entry, &edited).unwrap();
    let (code, r) = skill_in(&home, &home, &["uninstall"]);
    assert_eq!(code, 0);
    assert_eq!(r["data"]["skipped"], json!([entry]));
    assert_eq!(r["data"]["paths"].as_array().unwrap().len(), 3);
    assert_eq!(std::fs::read(&entry).unwrap(), edited);
    assert!(skill.join("references/gotchas.md").is_file());
    assert!(!home.join(".agents/skills/trustle-init").exists());
    // An untouched old file alone is removed without --force.
    std::fs::remove_dir_all(skill.join("references")).unwrap();
    std::fs::write(&entry, &old).unwrap();
    assert_eq!(skill_in(&home, &home, &["uninstall"]).0, 0);
    assert!(!skill.exists());
}

#[cfg(unix)]
#[test]
fn skill_install_rolls_back_when_a_write_fails() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    // ~/.claude comes first and is writable. ~/.agents fails halfway through.
    let entry = home.join(".agents/skills/trustle/SKILL.md");
    let locked = home.join(".agents/skills/trustle-init/references");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "mine").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let before = tree(&home);
    let (code, r) = skill_in(&home, &home, &["install", "--force"]);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 2, "{r}");
    let summary = r["diagnostics"][0]["summary_ja"].as_str().unwrap();
    assert!(summary.contains("元に戻しました"), "{summary}");
    assert_eq!(r["data"]["paths"], json!([]));
    // Created files and folders are gone, and the replaced file has its old text.
    assert_eq!(tree(&home), before);
    assert_eq!(std::fs::read_to_string(&entry).unwrap(), "mine");
}

#[cfg(unix)]
#[test]
fn installer_stops_when_skills_cannot_be_placed() {
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/install.sh");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let bin = dir.path().join("bin");
    let work = dir.path().join("work");
    std::fs::create_dir_all(home.join(".agents/skills")).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let run = |home: &std::path::Path| {
        Command::new("sh")
            .arg(&script)
            .env("HOME", home)
            .env("TRUSTLE_BIN_DIR", &bin)
            .env("TRUSTLE_BINARY", env!("CARGO_BIN_EXE_trustle"))
            .current_dir(&work)
            .output()
            .unwrap()
    };
    // An empty HOME stops before anything is installed.
    let out = run(std::path::Path::new(""));
    assert_eq!(out.status.code(), Some(2));
    assert!(!bin.exists() && std::fs::read_dir(&work).unwrap().next().is_none());

    let link = home.join(".agents/skills/trustle");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), &link).unwrap();
    let out = run(&home);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!stdout.contains("話しかけてください") && !stdout.contains("claude mcp add"));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("スキルを配置できませんでした"));
    assert!(!home.join(".agents/skills/trustle-init").exists());

    std::fs::remove_file(&link).unwrap();
    let out = run(&home);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("話しかけてください") && stdout.contains("claude mcp add"));
    assert!(home.join(".agents/skills/trustle-init/SKILL.md").is_file());
    assert!(std::fs::read_dir(&work).unwrap().next().is_none());
}

#[test]
fn format_rechecks_generated_source() {
    let mut server = Server(
        cli()
            .args(["serve", "--port", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let url = BufReader::new(server.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    let addr = url.strip_prefix("http://").unwrap();
    let format = |q| decode(&request(addr, "POST", "/api/format", q));
    let mut ir = json!(trustle_core::parse(BUGGY).unwrap());
    ir["states"][0]["note"] = json!("初回");
    ir["states"][0]["files"] = json!(["src/main.rs"]);
    let mut formatted = format(json!({"ir":ir}));
    assert_eq!(formatted["diagnostics"][0]["code"], "E101");
    assert_eq!(formatted["data"]["ir"]["states"][0]["note"], "初回");
    assert_eq!(
        formatted["data"]["ir"]["states"][0]["files"],
        json!(["src/main.rs"])
    );
    let source = formatted["data"]
        .as_object_mut()
        .unwrap()
        .remove("source")
        .unwrap();
    assert_eq!(
        formatted,
        decode(&request(
            addr,
            "POST",
            "/api/check",
            json!({"source":source})
        ))
    );
    for q in [
        json!({}),
        json!({"ir":{}}),
        json!({"ir":ir,"max_states":500001}),
        json!({"ir":ir,"max_depth":10001}),
        json!({"ir":"x".repeat(262145)}),
    ] {
        assert_eq!(format(q)["diagnostics"][0]["code"], "CONFIG");
    }
    let mut broken = ir.clone();
    broken["vars"][0]["min"] = Value::Null;
    assert_eq!(
        format(json!({"ir":broken}))["diagnostics"][0]["code"],
        "CONFIG"
    );
    for (path, value) in [
        ("/states/0/terminal", json!(true)),
        ("/transitions/0/to", json!("missing")),
        ("/transitions/0/event", json!("go ")),
    ] {
        let mut broken = ir.clone();
        *broken.pointer_mut(path).unwrap() = value;
        assert_eq!(
            format(json!({"ir":broken}))["diagnostics"][0]["code"],
            "E001"
        );
    }
    let invalid = format(
        json!({"ir":ir,"expressions":{"invariant":0,"expr":"true reachable extra \"x\": true"}}),
    );
    assert_eq!(invalid["diagnostics"][0]["code"], "E001");
    let fixed = format(
        json!({"ir":ir,"expressions":{"transition":5,"guard":"","effects":[["fail_count","0"]]}}),
    );
    assert_eq!(fixed["status"], "passed");
}

fn proposals() -> Value {
    json!({"question":"どちら？","base_source":BUGGY,"options":[
        {"id":"a","title":"修正","source":LOGIN},{"id":"b","title":"現状","source":BUGGY}]})
}
fn tool(name: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})
}

#[test]
fn register_select_and_clear_are_shared_by_http_sse_and_mcp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.trustle");
    std::fs::write(&path, BUGGY).unwrap();
    isolated_run(dir.path(), "living init", 0);
    let (_server, addr) = watch_server("127.0.0.1", &path);
    let post = |url: &str, q| decode(&request(&addr, "POST", url, q));
    let mut events = live_events(&addr);
    let initial = events.next().unwrap();
    assert_eq!(initial["data"]["options"]["auto"], true);
    let registered = post("/api/options", proposals());
    let snapshot = decode(&request(&addr, "GET", "/api/options", Value::Null));
    let mut query = proposals();
    query["action"] = json!("options");
    assert_eq!(snapshot, trustle_wasm::run(&query.to_string()));
    let options = &snapshot["data"]["options_set"]["options"];
    assert_eq!(options[0]["vs_options"]["b"], options[0]["diff"]);
    assert_eq!(
        options[1]["vs_options"]["a"]["added_transitions"][0]["event"],
        "reset_password"
    );
    assert_eq!(
        registered["data"]["options_set"],
        events.next().unwrap()["data"]["options"]
    );
    let rpc =
        |name, args| post("/mcp", tool(name, args))["result"]["structuredContent"]["data"].clone();
    assert_eq!(rpc("get_selection", json!({}))["selected"], false);
    let presented = rpc("present_options", proposals());
    assert_eq!(presented["preview_url"], format!("http://{addr}"));
    assert_eq!(presented["options_set"]["options"][1]["check"]["ok"], false);
    assert_eq!(
        events.next().unwrap()["data"]["options"],
        presented["options_set"]
    );
    let select = "/api/options/select";
    let valid = json!({"option_id":"a","base_source":BUGGY});
    for host in [
        "bad.test".to_string(),
        format!("{addr}\r\nOrigin: http://bad.test"),
    ] {
        for (method, url) in [
            ("GET", "/api/options"),
            ("DELETE", "/api/options"),
            ("POST", "/api/options"),
            ("POST", select),
        ] {
            assert!(raw_request(&addr, method, url, &host, &valid.to_string())
                .starts_with("HTTP/1.1 403"));
        }
    }
    for q in [
        json!({"option_id":"a"}),
        json!({"option_id":"x","base_source":BUGGY}),
        json!({"option_id":"a","base_source":LOGIN}),
        json!({"option_id":"a","base_source":BUGGY,"option_source":BUGGY}),
    ] {
        assert_eq!(post(select, q)["diagnostics"][0]["code"], "CONFIG")
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), BUGGY);
    let saved = post(select, valid.clone());
    assert_eq!(
        isolated_run(dir.path(), "living status --check", 0)["data"]["designs"][0]["version"],
        1
    );
    assert_eq!(saved["data"]["saved"], true);
    assert_eq!(events.next().unwrap(), saved);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), LOGIN);
    let result = rpc("get_selection", json!({}));
    assert_eq!(result["selected"], true);
    assert_eq!(result["source"], LOGIN);
    assert_eq!(result["option_id"], "a");
    assert_eq!(
        decode(&request(&addr, "GET", "/api/options", Value::Null))["data"]["selection"]
            ["selected_at"],
        result["selected_at"]
    );
    assert_eq!(post("/api/options", proposals())["ok"], false);
    assert!(
        decode(&request(&addr, "DELETE", "/api/options", Value::Null))["data"]["selection"]
            .is_null()
    );
    assert_eq!(rpc("get_selection", json!({}))["selected"], false);
    std::fs::write(&path, BUGGY).unwrap();
    assert_eq!(post("/api/options", proposals())["ok"], true);
    std::fs::write(&path, "external").unwrap();
    assert_eq!(post(select, valid)["ok"], false);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "external");
}

#[test]
fn stdio_options_share_background_preview() {
    let mut server = Server(
        cli()
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut input = server.0.stdin.take().unwrap();
    let mut lines = BufReader::new(server.0.stdout.take().unwrap()).lines();
    let mut rpc = |name, args| {
        writeln!(input, "{}", tool(name, args)).unwrap();
        decode(&lines.next().unwrap().unwrap())["result"]["structuredContent"]["data"].clone()
    };
    let r = rpc("present_options", proposals());
    let addr = r["preview_url"]
        .as_str()
        .unwrap()
        .strip_prefix("http://")
        .unwrap();
    assert_eq!(
        decode(&request(addr, "GET", "/api/options", Value::Null))["data"]["options_set"],
        r["options_set"]
    );
    assert_eq!(rpc("get_selection", json!({}))["selected"], false);
    let selected = decode(&request(
        addr,
        "POST",
        "/api/options/select",
        json!({"base_source":BUGGY,"option_id":"a"}),
    ));
    assert_eq!(selected["data"]["saved"], false);
    assert_eq!(rpc("get_selection", json!({}))["source"], LOGIN);
}

#[test]
fn startup_options_are_evaluated_before_serving() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("options.json");
    let mut q = proposals();
    std::fs::write(&path, q.to_string()).unwrap();
    let mut server = Server(
        cli()
            .args(["serve", "--port", "0", "--options"])
            .arg(&path)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let base = BufReader::new(server.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    let data = live_events(base.strip_prefix("http://").unwrap())
        .next()
        .unwrap()["data"]
        .clone();
    assert_eq!(data["source"], BUGGY);
    assert_eq!(data["options"]["options"][0]["check"]["status"], "passed");
    assert_eq!(data["options"]["auto"], false);

    q["options"][1]["source"] = json!("bad");
    std::fs::write(&path, q.to_string()).unwrap();
    let bad = cli()
        .args(["serve", "--json", "--port", "0", "--options"])
        .arg(path)
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert_eq!(
        serde_json::from_slice::<Value>(&bad.stdout).unwrap()["diagnostics"][0]["code"],
        "E001"
    );
}

fn isolated(dir: &std::path::Path) -> Command {
    let mut cmd = cli();
    cmd.current_dir(dir)
        .env("HOME", dir)
        .env_remove("GROK_WORKSPACE_ROOT")
        .env_remove("CLAUDE_PROJECT_DIR")
        .env_remove("TRUSTLE_LIVING_HOOK");
    cmd
}
fn isolated_run(dir: &std::path::Path, args: &str, code: i32) -> Value {
    let out = isolated(dir)
        .args(args.split_whitespace())
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{args}: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(out.stderr.is_empty());
    decode(std::str::from_utf8(&out.stdout).unwrap())
}
#[test]
fn living_versions_diagnostics_and_retirement() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let path = root.join("a.trustle");
    let page = root.join(".trustle-living/index.html");
    let call = |cmd: &str, code| isolated_run(root, cmd, code)["data"]["designs"][0].clone();
    fs::write(root.join(".gitignore"), "ignored.trustle\n").unwrap();
    fs::write(root.join("ignored.trustle"), BUGGY).unwrap();
    fs::write(&path, LOGIN).unwrap();
    assert_eq!(call("living init", 0)["version"], 1);
    let modified = fs::metadata(&page).unwrap().modified().unwrap();
    assert_eq!(
        isolated_run(root, "living build", 0)["data"]["changed"],
        false
    );
    assert_eq!(fs::metadata(&page).unwrap().modified().unwrap(), modified);
    fs::write(&path, format!("// test\n{LOGIN}")).unwrap();
    assert_eq!(call("living build", 0)["version"], 1);
    assert_eq!(fs::metadata(&page).unwrap().modified().unwrap(), modified);
    fs::write(&path, BUGGY).unwrap();
    let r = isolated_run(root, "living build", 1);
    assert_eq!(r["data"]["designs"][0]["working"], "draft_errors");
    assert!(r["diagnostics"][0]["trace"].is_array());
    fs::write(&path, "model broken").unwrap();
    assert_eq!(call("living build", 1)["working"], "draft_syntax");
    assert_eq!(call("living status --check", 1)["version"], 1);
    let html = fs::read_to_string(&page).unwrap();
    assert!(html.contains("作業中の変更あり") && !html.contains("model broken"));
    let warning = LOGIN.replace("states {", "states { x \"</script><script>alert(1)\",");
    fs::write(&path, warning).unwrap();
    let d = call("living build", 0);
    assert_eq!(d["version"], 2);
    assert_eq!(d["check"], "warning");
    let html = fs::read_to_string(&page).unwrap();
    assert!(html.contains("注意あり") && !html.contains("<script>alert(1)"));
    fs::rename(&path, root.join("b.trustle")).unwrap();
    assert_eq!(call("living build", 0)["path"], "b.trustle");
    assert_eq!(call("living note a reason", 0)["version"], 2);
    assert!(fs::read_to_string(&page).unwrap().contains("reason"));
    call("living remove a", 0);
    fs::write(&path, LOGIN).unwrap();
    assert_eq!(call("living build", 0)["id"], "D2");
    assert!(root
        .join(".trustle-living/a/versions/v0002.source")
        .exists());
}

#[test]
fn quiet_bounded_hook_and_concurrent_updates() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let path = root.join("a.trustle");
    fs::write(&path, LOGIN).unwrap();
    isolated_run(root, "living init", 0);
    fs::write(&path, LOGIN.replace("未ログイン", "確認中")).unwrap();
    let spawn = || {
        isolated(root)
            .args(["living", "hook", "--cli", "codex"])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    };
    for mut child in [spawn(), spawn(), spawn()] {
        child.stdin.take().unwrap().write_all(b"{").unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty() && out.stdout.is_empty());
    }
    let page = root.join(".trustle-living/index.html");
    let time = fs::metadata(&page).unwrap().modified().unwrap();
    assert!(spawn().wait_with_output().unwrap().status.success());
    assert_eq!(fs::metadata(&page).unwrap().modified().unwrap(), time);
    assert_eq!(
        isolated_run(root, "living status", 0)["data"]["designs"][0]["version"],
        2
    );
    fs::write(&path,r#"model m "大" states { a "状態" } initial a var n: int(0..500000) = 0 "数" on add "加算" from a when n < 500000 -> a do n = n + 1 invariant ok "非負": n >= 0"#).unwrap();
    for _ in 0..2 {
        let mut child = spawn();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"hook_event_name":"PostToolUse"}"#)
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty());
        let msg = decode(std::str::from_utf8(&out.stdout).unwrap());
        assert!(msg["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .contains("確認待ち"));
    }
    assert_eq!(
        isolated_run(root, "living status", 0)["data"]["designs"][0]["working"],
        "pending"
    );
    fs::write(root.join(".trustle-living/ledger.json"), "{").unwrap();
    let out = spawn().wait_with_output().unwrap();
    assert!(out.status.success() && out.stderr.is_empty());
}

#[test]
fn hooks_install_is_surgical() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let call = |args: &str, code| isolated_run(root, args, code)["data"].clone();
    let codex = root.join(".codex/hooks.json");
    fs::create_dir(root.join(".codex")).unwrap();
    let original = r#"{"unknown":1,"hooks":{"PostToolUse":[{"hooks":[{"type":"command","command":"ak"}]}],"Stop":[]}}"#;
    fs::write(&codex, "{").unwrap();
    call("hooks install --cli all", 2);
    assert!(!root.join(".claude").exists());
    assert_eq!(fs::read_to_string(&codex).unwrap(), "{");
    fs::write(&codex, original).unwrap();
    assert_eq!(call("hooks install --dry-run", 0)["changed"], true);
    assert!(!root.join(".claude").exists());
    assert_eq!(call("hooks install --cli all", 0)["changed"], true);
    assert_eq!(call("hooks install", 0)["changed"], false);
    let status = call("hooks status", 0);
    assert!(status["targets"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["installed"] == true));
    let doc = decode(&fs::read_to_string(&codex).unwrap());
    assert_eq!(
        doc["hooks"]["PostToolUse"][0],
        decode(original)["hooks"]["PostToolUse"][0]
    );
    assert!(doc["hooks"]["PostToolUse"][1]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .starts_with(": trustle-living-hook=1;"));
    assert_eq!(doc["unknown"], 1);
    assert_eq!(call("hooks uninstall", 0)["changed"], true);
    assert_eq!(call("hooks uninstall", 0)["changed"], false);
    assert_eq!(fs::read_to_string(codex).unwrap(), original);
    assert!(!root.join(".codex/hooks.json.trustle-bak").exists());
    assert!(!root.join(".grok/hooks/trustle-living.json").exists());
    assert!(Command::new("git")
        .current_dir(root)
        .env("HOME", root)
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success());
    let hook = root.join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\nexit 0\n").unwrap();
    assert_eq!(call("hooks install --git", 0)["changed"], true);
    assert_eq!(call("hooks install --git", 0)["changed"], false);
    assert_eq!(call("hooks uninstall --git", 0)["changed"], true);
    assert_eq!(fs::read_to_string(hook).unwrap(), "#!/bin/sh\nexit 0\n");
}

#[test]
fn read_only_living_and_mcp_transports() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    std::fs::write(root.join("a.trustle"), LOGIN).unwrap();
    isolated_run(root, "living init", 0);
    let start = |args: &str| {
        let mut server = Server(
            isolated(root)
                .args(args.split_whitespace())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let base = BufReader::new(server.0.stdout.take().unwrap())
            .lines()
            .next()
            .unwrap()
            .unwrap();
        (
            server,
            base.trim_start_matches("http://")
                .trim_end_matches('/')
                .to_owned(),
        )
    };
    let (_site, addr) = start("living serve --port 0 --allow-host host.test.ts.net");
    assert!(raw_request(&addr, "GET", "/", "host.test.ts.net:3457", "").starts_with("HTTP/1.1 200"));
    assert!(raw_request(&addr, "GET", "/", "other.test.ts.net", "").starts_with("HTTP/1.1 403"));
    assert!(raw_request(&addr, "POST", "/", &addr, "").starts_with("HTTP/1.1 405"));
    assert_eq!(
        decode(&request(&addr, "GET", "/api/living", Value::Null))["data"]["dashboard"]["designs"]
            [0]["latestVersion"],
        1
    );
    let (_editor, http) = start("serve --port 0 --watch a.trustle");
    let mut stdio = Server(
        isolated(root)
            .args(["mcp", "--file", "a.trustle"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut output = BufReader::new(stdio.0.stdout.take().unwrap());
    for name in [
        "living_status",
        "living_build",
        "living_url",
        "prove_design",
    ] {
        let args = if name == "prove_design" {
            json!({"target":"rattle","worker":"fake"})
        } else {
            json!({})
        };
        let q = json!({"jsonrpc":"2.0","method":"tools/call","id":1,"params":{"name":name,"arguments":args}});
        writeln!(stdio.0.stdin.as_mut().unwrap(), "{q}").unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        for res in [decode(&line), decode(&request(&http, "POST", "/mcp", q))] {
            let r = &res["result"]["structuredContent"];
            assert_eq!(r["ok"], true, "{res}");
            if name != "prove_design" {
                assert_eq!(r["data"]["url"], format!("http://{addr}/"))
            }
        }
    }
    assert_eq!(
        isolated_run(root, "living status", 0)["data"]["designs"][0]["proof"],
        "simulated"
    );
}

#[cfg(unix)]
#[test]
fn hooks_follow_symlinks_and_keep_unrelated_edits() {
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let target = root.join("settings.json");
    let link = root.join(".claude/settings.json");
    fs::create_dir(root.join(".claude")).unwrap();
    fs::write(
        &target,
        r#"{"first":true,"hooks":{"Stop":[{"hooks":[{"command":"other"}]}]}}"#,
    )
    .unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    symlink(&target, &link).unwrap();
    isolated_run(root, "hooks install --cli claude", 0);
    assert!(link.is_symlink());
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    let mut doc = decode(&fs::read_to_string(&target).unwrap());
    doc["new_key"] = json!("unchanged");
    fs::write(&target, doc.to_string()).unwrap();
    isolated_run(root, "hooks uninstall --cli claude", 0);
    assert!(link.is_symlink());
    let restored = decode(&fs::read_to_string(&target).unwrap());
    assert_eq!(restored["new_key"], "unchanged");
    assert_eq!(restored["hooks"]["Stop"][0]["hooks"][0]["command"], "other");
    assert_eq!(restored["hooks"]["Stop"].as_array().unwrap().len(), 1);
    assert_eq!(
        restored.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["first", "hooks", "new_key"]
    );
}

#[test]
fn living_save_and_cli_prove_sync_without_hooks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("a.trustle");
    std::fs::write(&path, LOGIN).unwrap();
    isolated_run(root, "living init", 0);
    let (_server, addr) = watch_server("127.0.0.1", &path);
    let saved = decode(&request(
        &addr,
        "POST",
        "/api/save",
        json!({"base_source":LOGIN,"source":LOGIN.replace("未ログイン","開始")}),
    ));
    assert_eq!(saved["data"]["saved"], true);
    let status = || isolated_run(root, "living status --check", 0)["data"]["designs"][0].clone();
    assert_eq!(status()["version"], 2);
    isolated_run(root, "prove a.trustle --target rattle --worker fake", 0);
    assert_eq!(status()["proof"], "simulated");
}
