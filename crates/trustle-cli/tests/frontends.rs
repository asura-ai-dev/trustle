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
    write!(socket,"{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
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
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 10);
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
