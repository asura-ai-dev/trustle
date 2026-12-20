use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use trustle_check::*;
use trustle_core::SpecIr;
use trustle_export::{export, Files};
use wait_timeout::ChildExt;

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| {
        !s.is_empty()
            && !s.starts_with('-')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-./:@".contains(&c))
    })
}
fn plan(
    worker: &str,
    target: &str,
    path: &Path,
    host: Option<String>,
    image: Option<String>,
) -> Result<Vec<String>, String> {
    let tool = if target == "lean" {
        vec!["lean", "Model.lean"]
    } else {
        vec!["rattle", "build", "--crate-name", "trustle", "src/lib.rt"]
    };
    let mut argv: Vec<String> = match worker {
        "local" => vec![],
        "docker" => vec![
            "docker".into(),
            "run".into(),
            "--rm".into(),
            "--platform".into(),
            "linux/amd64".into(),
            "-v".into(),
            format!("{}:/work", path.display()),
            "-w".into(),
            "/work".into(),
            image.ok_or("TRUSTLE_DOCKER_IMAGE を設定してください")?,
        ],
        "ssh" => {
            return Ok(vec![
                "ssh".into(),
                "-oBatchMode=yes".into(),
                "-oConnectTimeout=5".into(),
                host.ok_or("TRUSTLE_SSH_HOST を設定してください")?,
                "sh -s".into(),
            ])
        }
        _ => return Err("worker が不正です".into()),
    };
    argv.extend(tool.into_iter().map(str::to_string));
    Ok(argv)
}
fn remote(files: &Files, target: &str) -> String {
    let mut script =
        "set -eu\nd=$(mktemp -d)\ntrap 'rm -rf \"$d\"' EXIT\ncd \"$d\"\nmkdir src specs\n"
            .to_string();
    for (file, content) in files {
        script.push_str(&format!(
            "printf %s '{}' > {}\n",
            content.replace('\'', "'\"'\"'"),
            file
        ));
    }
    script.push_str(if target == "lean" {
        "lean Model.lean\n"
    } else {
        "rattle build --crate-name trustle src/lib.rt\n"
    });
    script
}
fn run(
    argv: &[String],
    path: &Path,
    input: Option<String>,
    seconds: u64,
) -> io::Result<(bool, String)> {
    let mut log = tempfile::tempfile()?;
    let mut stdin = Stdio::null();
    if let Some(text) = input {
        let mut f = tempfile::tempfile()?;
        f.write_all(text.as_bytes())?;
        f.rewind()?;
        stdin = Stdio::from(f)
    }
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(path)
        .stdin(stdin)
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .spawn()?;
    let Some(status) = child.wait_timeout(Duration::from_secs(seconds))? else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "実行時間の上限です",
        ));
    };
    log.rewind()?;
    let mut bytes = vec![];
    log.take(16384).read_to_end(&mut bytes)?;
    Ok((
        status.success(),
        String::from_utf8_lossy(&bytes).into_owned(),
    ))
}
fn execute(worker: &str, target: &str, files: &Files) -> Result<(bool, String), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    for (file, content) in files {
        let p = dir.path().join(file);
        fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| fs::write(p, content))
            .map_err(|e| e.to_string())?
    }
    let argv = plan(
        worker,
        target,
        dir.path(),
        setting("TRUSTLE_SSH_HOST"),
        setting("TRUSTLE_DOCKER_IMAGE"),
    )?;
    run(
        &argv,
        dir.path(),
        (worker == "ssh").then(|| remote(files, target)),
        60,
    )
    .map_err(|e| format!("{}: {e}", argv[0]))
}
pub fn prove(m: &SpecIr, target: &str, worker: &str) -> Value {
    let Some(files) = export(m, target) else {
        return error(
            "CONFIG",
            "対象が不正です",
            "lean / rattle を指定してください",
        );
    };
    let mut r = check(m, LIMIT, DEPTH, false);
    r["data"]["worker"] = json!(worker);
    r["data"]["target"] = json!(target);
    r["data"]["proved"] = json!(false);
    if worker == "fake" {
        r["data"]["proof_status"] = json!("SIMULATED");
        return r;
    }
    match execute(worker, target, &files) {
        Ok((true, log)) => {
            r["data"]["proof_status"] = json!("TEMPLATE_CHECKED");
            r["data"]["log"] = json!(log);
            r["verified"].as_array_mut().unwrap().push(json!(format!(
                "{worker} で {target} のひな形を処理しました。証明は未完了です"
            )));
        }
        result => {
            let msg = match result {
                Ok((_, log)) => format!("外部コマンドが失敗しました。{log}"),
                Err(e) => e,
            };
            let e = error(
                "WORKER",
                &msg,
                "trustle doctor で設定と依存を確認し、生成したひな形の未証明部分を確認してください",
            );
            r["diagnostics"]
                .as_array_mut()
                .unwrap()
                .push(e["diagnostics"][0].clone());
            r["ok"] = json!(false);
            r["status"] = json!("worker_error");
            r["data"]["proof_status"] = json!("FAILED");
        }
    }
    r
}
pub fn available_workers() -> Vec<&'static str> {
    let info = &doctor()["data"];
    let mut workers = vec!["fake"];
    if info["lean"]["available"] == true || info["rattle"]["available"] == true {
        workers.push("local");
    }
    if info["docker_image_configured"] == true && info["docker"]["available"] == true {
        workers.push("docker");
    }
    if info["ssh_host_configured"] == true && info["ssh"]["available"] == true {
        workers.push("ssh");
    }
    workers
}

pub fn doctor() -> Value {
    let mut data = json!({"fake":true,"os":env::consts::OS,"arch":env::consts::ARCH,"docker_image_configured":setting("TRUSTLE_DOCKER_IMAGE").is_some()});
    for (name, args) in [
        ("lean", vec!["lean", "--version"]),
        ("rattle", vec!["rattle", "--help"]),
        ("docker", vec!["docker", "version"]),
        ("ssh", vec!["ssh", "-V"]),
    ] {
        let mut cmd: Vec<_> = args.into_iter().map(str::to_string).collect();
        if name == "ssh" {
            if let Some(host) = setting("TRUSTLE_SSH_HOST") {
                data["ssh_host_configured"] = json!(true);
                cmd = vec![
                    "ssh".into(),
                    "-oBatchMode=yes".into(),
                    "-oConnectTimeout=3".into(),
                    host,
                    "command -v lean || command -v rattle".into(),
                ]
            } else {
                data["ssh_host_configured"] = json!(false)
            }
        }
        data[name] = match run(&cmd, Path::new("."), None, 5) {
            Ok((ok, s)) => json!({"available":ok,"detail":s.lines().next()}),
            Err(e) => json!({"available":false,"detail":e.to_string()}),
        }
    }
    response(data)
}
#[test]
fn modes() {
    let dir = Path::new("/tmp/model");
    assert_eq!(
        plan("local", "lean", dir, None, None).unwrap(),
        ["lean", "Model.lean"]
    );
    assert!(plan("ssh", "lean", dir, None, None).is_err());
    assert_eq!(
        plan("ssh", "lean", dir, Some("host".into()), None).unwrap()[3],
        "host"
    );
    assert!(plan("docker", "rattle", dir, None, Some("proof".into()))
        .unwrap()
        .contains(&"linux/amd64".into()));
    let m = trustle_core::parse(LOGIN).unwrap();
    let result = prove(&m, "lean", "fake");
    assert_eq!(result["data"]["proved"], false);
    assert_eq!(result["data"]["proof_status"], "SIMULATED");
    assert!(run(&["trustle-nonexistent".into()], Path::new("."), None, 1).is_err());
    assert!(remote(&export(&m, "rattle").unwrap(), "rattle").contains("specs/Lib.antt"))
}
