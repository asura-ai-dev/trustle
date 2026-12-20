use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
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
    let mut socket = TcpStream::connect(addr).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let body = if method == "POST" {
        body.to_string()
    } else {
        String::new()
    };
    write!(socket,"{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    let mut result = String::new();
    socket.read_to_string(&mut result).unwrap();
    assert!(result.starts_with("HTTP/1.1 200"), "{result}");
    result.split_once("\r\n\r\n").unwrap().1.into()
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
    let tools = decode(&request(
        addr,
        "POST",
        "/mcp",
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    ));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 8);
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

#[test]
fn watched_file_pushes_a_new_result() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model.trustle");
    std::fs::write(&file, BUGGY).unwrap();
    let mut server = Server(
        cli()
            .args(["serve", "--port", "0", "--watch"])
            .arg(&file)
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
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    write!(stream, "GET /api/live HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    let mut events = BufReader::new(stream)
        .lines()
        .filter_map(|line| line.unwrap().strip_prefix("data: ").map(decode));
    assert_eq!(events.next().unwrap()["diagnostics"][0]["code"], "E101");
    let begin = std::time::Instant::now();
    std::fs::write(&file, LOGIN).unwrap();
    let update = events
        .find(|event| event["data"]["source"] == LOGIN)
        .unwrap();
    assert_eq!(update["status"], "passed");
    eprintln!("SSE update in {:?}", begin.elapsed());
    assert!(begin.elapsed() < Duration::from_secs(1));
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
