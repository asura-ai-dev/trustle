use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use trustle_check::*;
use trustle_core::SpecIr;
use trustle_export::{export, Files};
use wait_timeout::ChildExt;

fn safe(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-./:@".contains(&c))
}

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| safe(s))
}

fn compose_dir() -> Result<String, String> {
    let dir = match env::var("TRUSTLE_RATTLE_COMPOSE_DIR") {
        Err(env::VarError::NotPresent) => return Ok("/opt/trustle-rattle".into()),
        value => value.unwrap_or_default(),
    };
    if !safe(&dir) || !dir.starts_with('/') {
        return Err("TRUSTLE_RATTLE_COMPOSE_DIR には安全な絶対パスを指定してください".into());
    }
    Ok(dir)
}

fn timeout(value: &str) -> Result<u64, String> {
    value
        .parse()
        .ok()
        .filter(|n| (1..=1800).contains(n))
        .ok_or_else(|| "TRUSTLE_RATTLE_TIMEOUT_SECS は 1〜1800 秒で指定してください".into())
}

fn ssh(host: String, command: String) -> Vec<String> {
    vec![
        "ssh".into(),
        "-oBatchMode=yes".into(),
        "-oConnectTimeout=5".into(),
        host,
        command,
    ]
}

fn plan(
    worker: &str,
    target: &str,
    path: &Path,
    host: Option<String>,
    image: Option<String>,
) -> Result<Vec<String>, String> {
    let mut argv: Vec<String> = match worker {
        "local" => vec![],
        "docker" => {
            let mut args = vec![
                "docker".into(),
                "run".into(),
                "--rm".into(),
                "--platform".into(),
                "linux/amd64".into(),
            ];
            if target == "lean" {
                args.extend([
                    "-v".into(),
                    format!("{}:/work", path.display()),
                    "-w".into(),
                    "/work".into(),
                ]);
            } else {
                args.push("-i".into());
            }
            args.push(image.ok_or("TRUSTLE_DOCKER_IMAGE を設定してください")?);
            args
        }
        "ssh" => {
            return Ok(ssh(
                host.ok_or("TRUSTLE_SSH_HOST を設定してください")?,
                "sh -s".into(),
            ))
        }
        _ => return Err("worker が不正です".into()),
    };
    let tool = if target == "lean" {
        ["lean", "Model.lean"]
    } else {
        ["sh", "-s"]
    };
    argv.extend(tool.map(String::from));
    Ok(argv)
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

fn write_files(files: &Files) -> String {
    let mut script = String::new();
    for (file, content) in files {
        let content = if file == "BUILD.bazel" {
            content.replace("@rattle//", "//")
        } else {
            content.clone()
        };
        script.push_str(&format!(
            "printf %s {} > {}\n",
            quote(&content),
            quote(file)
        ));
    }
    script
}

fn rattle_script(files: &Files, seconds: u64, root: &str) -> String {
    format!(
        "seconds={seconds}\nroot={}\nwrite_files() {{\n{}}}\n{}",
        quote(root),
        write_files(files),
        include_str!("rattle.sh")
    )
}

fn remote(script: &str, compose: Option<&str>) -> String {
    let mut wrapper = String::from(
        r#"set -eu
trap 'exit 125' HUP INT TERM
d=$(mktemp -d /tmp/trustle.XXXXXXXXXX)
trap 'rm -rf "$d"' EXIT
cd "$d"
"#,
    );
    if let Some(dir) = compose {
        wrapper.push_str(&format!(
            r#"printf %s {} > job.sh
if [ -f '{dir}/docker-compose.yml' ]; then
    cd '{dir}'
    docker compose run --rm -T rattle-prebuilt sh -s < "$d/job.sh"
else
    sh job.sh
fi
"#,
            quote(script)
        ));
    } else {
        wrapper.push_str(script);
        wrapper.push_str("lean Model.lean\n");
    }
    wrapper
}

fn run(
    argv: &[String],
    path: &Path,
    input: Option<String>,
    seconds: u64,
) -> io::Result<(Option<i32>, String)> {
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
    // Bazel writes its final diagnostics and success line after the progress log.
    let start = log.metadata()?.len().saturating_sub(65536);
    log.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![];
    log.take(65536).read_to_end(&mut bytes)?;
    Ok((status.code(), String::from_utf8_lossy(&bytes).into_owned()))
}

fn execute(worker: &str, target: &str, files: &Files) -> Result<(Option<i32>, String), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let argv = plan(
        worker,
        target,
        dir.path(),
        setting("TRUSTLE_SSH_HOST"),
        setting("TRUSTLE_DOCKER_IMAGE"),
    )?;
    let (input, seconds) = if target == "rattle" {
        let seconds =
            timeout(&env::var("TRUSTLE_RATTLE_TIMEOUT_SECS").unwrap_or_else(|_| "180".into()))?;
        let script = rattle_script(files, seconds, "/opt/rattle/rattle");
        let script = if worker == "ssh" {
            remote(&script, Some(&compose_dir()?))
        } else {
            script
        };
        // Let timeout stop Bazel and the traps remove both directories before killing the transport.
        (Some(script), seconds + 15)
    } else if worker == "ssh" {
        (Some(remote(&write_files(files), None)), 60)
    } else {
        fs::write(dir.path().join("Model.lean"), &files["Model.lean"])
            .map_err(|e| e.to_string())?;
        (None, 60)
    };
    run(&argv, dir.path(), input, seconds).map_err(|e| format!("{}: {e}", argv[0]))
}

fn rejection(log: &str) -> Option<String> {
    // Preconditions may list several invariants. Only report the actual failed goal.
    let mut lines = log.lines().map(str::trim);
    let error = lines.find(|s| {
        s.starts_with("error:")
            && (s.contains("has goals that its tactic")
                || s.contains("unsolved goals")
                || s.contains("proof failed"))
    })?;
    let subject = error
        .strip_prefix("error: ")
        .and_then(|s| s.split_once(" has goals that its tactic"))
        .map_or(error, |(name, _)| name);
    let goal = lines
        .take_while(|l| !l.starts_with("error:"))
        .find(|l| l.starts_with("goal "))
        .and_then(|l| l.split(" where ").next())
        .unwrap_or("");
    Some(
        format!("本家 Rattle で {subject} の証明に失敗しました。{goal}")
            .chars()
            .take(600)
            .collect(),
    )
}

fn failure(r: &mut Value, code: &str, msg: &str, hint: &str) {
    r["diagnostics"]
        .as_array_mut()
        .unwrap()
        .push(error(code, msg, hint)["diagnostics"][0].clone());
    r["ok"] = json!(false);
    if code == "WORKER" {
        r["status"] = json!("worker_error");
        r["data"]["proof_status"] = json!("WORKER_ERROR");
    } else {
        r["status"] = json!("failed");
        r["data"]["proof_status"] = json!("PROOF_FAILED");
    }
}

fn apply_result(
    r: &mut Value,
    worker: &str,
    target: &str,
    result: Result<(Option<i32>, String), String>,
) {
    let (exit, log) = match result {
        Ok((exit, log)) => {
            r["data"]["log"] = json!(log);
            (exit, log)
        }
        Err(e) => (None, e),
    };
    if exit == Some(0)
        && target == "rattle"
        && log.contains("Build completed successfully")
        && log.lines().any(|l| l == "TRUSTLE_RATTLE_PROVED")
    {
        r["data"]["proved"] = json!(true);
        r["data"]["proof_status"] = json!("PROVED");
        r["verified"].as_array_mut().unwrap().push(json!(format!("外部証明（{worker} / 本家 Rattle）で全関数の契約・範囲・不変条件の定理証明を通過しました")));
        let pending = r["not_verified"].as_array_mut().unwrap();
        pending.retain(|v| {
            v != "Lean / Rattle による外部証明" && v != "本番アプリが設計どおりに動くか"
        });
        pending.push(json!("本番アプリ全体への組み込みや実行環境、到達目標（reachable）の Rattle 側証明は未確認です"));
        return;
    }
    if exit == Some(0) && (target == "lean" || log.lines().any(|l| l == "TRUSTLE_TEMPLATE_CHECKED"))
    {
        r["data"]["proof_status"] = json!("TEMPLATE_CHECKED");
        r["verified"].as_array_mut().unwrap().push(json!(format!(
            "{worker} で {target} のひな形を処理しました。証明は未完了です"
        )));
        return;
    }
    if target == "rattle" && exit == Some(1) {
        if let Some(msg) = rejection(&log) {
            failure(r, "E301", &msg, "該当する関数の条件・更新と不変条件を照合し、反例がない場合は proofs/ の証明を補ってください");
            return;
        }
    }
    let msg = match exit {
        Some(124 | 137) => "実行時間の上限または強制終了です".into(),
        Some(0) => "本家 Rattle の証明完了を確認できませんでした".into(),
        _ => {
            let lines: Vec<_> = log.lines().collect();
            let tail = &lines[lines.len().saturating_sub(6)..];
            format!("外部コマンドが失敗しました。{}", tail.join("\n"))
        }
    };
    failure(
        r,
        "WORKER",
        &msg,
        "trustle doctor で設定・接続・依存ツールを確認し、実行ログを調べてください",
    );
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
    apply_result(&mut r, worker, target, execute(worker, target, &files));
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

fn probe(dir: &str) -> String {
    format!(
        r#"if [ -f '{dir}/docker-compose.yml' ] && docker compose version >/dev/null 2>&1 && docker image inspect rattle-starter-rattle-prebuilt:local >/dev/null 2>&1; then
    echo 'rattle-prebuilt ({dir})'
elif [ -d /opt/rattle/rattle ] && command -v bazel; then
    echo 'Rattle (Bazel)'
else
    command -v rattle || command -v lean
fi"#
    )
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
                let dir = match compose_dir() {
                    Ok(dir) => dir,
                    Err(e) => {
                        data[name] = json!({"available":false,"detail":e});
                        continue;
                    }
                };
                cmd = ssh(host, probe(&dir));
            } else {
                data["ssh_host_configured"] = json!(false)
            }
        }
        if name == "rattle" && Path::new("/opt/rattle/rattle").is_dir() {
            cmd = vec!["bazel".into(), "--version".into()];
        }
        data[name] = match run(&cmd, Path::new("."), None, 8) {
            Ok((code, s)) => {
                json!({"available":code==Some(0),"detail":s.lines().find(|l| l.contains("rattle-prebuilt")).or_else(|| s.lines().next())})
            }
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
    assert!(write_files(&export(&m, "rattle").unwrap()).contains("specs/Lib.antt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(source: &str, exit: i32, log: &str) -> Value {
        let m = trustle_core::parse(source).unwrap();
        let mut r = check(&m, LIMIT, DEPTH, false);
        r["data"]["proved"] = json!(false);
        apply_result(&mut r, "ssh", "rattle", Ok((Some(exit), log.into())));
        r
    }

    #[test]
    fn evidence_and_design_are_independent() {
        let success =
            "INFO: Build completed successfully, 9 total actions\nTRUSTLE_RATTLE_PROVED\n";
        let r = report(LOGIN, 0, success);
        assert_eq!(r["data"]["proved"], true);
        assert_eq!(r["data"]["proof_status"], "PROVED");
        assert!(r["not_verified"].to_string().contains("reachable"));
        assert!(!r["not_verified"].to_string().contains("Lean / Rattle"));
        let r = report(BUGGY, 0, success);
        assert_eq!(r["ok"], false);
        assert_eq!(r["status"], "failed");
        let r = report(
            LOGIN,
            0,
            "Build completed successfully\nTRUSTLE_TEMPLATE_CHECKED",
        );
        assert_eq!(r["data"]["proved"], false);
        assert_eq!(r["data"]["proof_status"], "TEMPLATE_CHECKED");
        for (exit, log) in [
            (0, "Build completed successfully"),
            (0, "TRUSTLE_RATTLE_PROVED"),
            (1, "docker: image missing"),
            (255, success),
            (124, "error: unsolved goals"),
        ] {
            let r = report(LOGIN, exit, log);
            assert_eq!(r["data"]["proved"], false);
            assert_eq!(r["status"], "worker_error");
            assert_eq!(r["diagnostics"][0]["code"], "WORKER");
        }
    }

    #[test]
    fn rejection_reports_goal_not_hypotheses() {
        let log = "error: t_5_reset_password has goals that its tactic doesn't prove
            requires : specs.inv_locked_means_three_fails
            goal returns-clause-unnamed-5 : specs.inv_no_login_when_max_fail result.loc";
        let r = report(LOGIN, 1, log);
        assert_eq!(r["ok"], false);
        assert_eq!(r["status"], "failed");
        assert_eq!(r["data"]["proof_status"], "PROOF_FAILED");
        let d = &r["diagnostics"][0];
        assert_eq!(d["code"], "E301");
        let s = d["summary_ja"].as_str().unwrap();
        assert!(s.contains("t_5_reset_password") && s.contains("inv_no_login_when_max_fail"));
        assert!(!s.contains("inv_locked_means_three_fails"));
    }

    #[test]
    fn settings_reject_shell_syntax_and_unbounded_timeouts() {
        for s in [
            "",
            "-oProxyCommand=foo",
            "/abc;echo",
            "host\ncmd",
            "/tmp/'",
            "$(cmd)",
        ] {
            assert!(!safe(s));
        }
        for s in ["0", "-1", "1801", "180;echo", ""] {
            assert!(timeout(s).is_err());
        }
        assert_eq!(timeout("180").unwrap(), 180);
    }

    #[test]
    #[cfg(unix)]
    fn bazel_job_checks_artifacts_and_cleans_up_on_all_paths() {
        let dir = tempfile::tempdir().unwrap();
        let programs = dir.path().join("tests/programs");
        fs::create_dir_all(&programs).unwrap();
        let files = export(&trustle_core::parse(LOGIN).unwrap(), "rattle").unwrap();
        let script = rattle_script(&files, 180, dir.path().to_str().unwrap());
        for (outcome, expected) in [("ok", 0), ("missing", 125), ("failed", 1)] {
            let stub = r#"
timeout() {
    [ "$*" = "-k 5 180 bazel build --jobs=2 //$package:trustle" ]
    test -s "$package/src/lib.rt"
    test -s "$package/specs/Lib.antt"
    grep -q default_tactic "$package/proofs/Lib.antt"
    grep -q '"//bazel:rules.bzl"' "$package/BUILD.bazel"
    if [ "$outcome" = failed ]; then return 1; fi
    mkdir -p "bazel-bin/$package"
    touch "bazel-bin/$package/trustle.theorem" "bazel-bin/$package/trustle.typing"
    if [ "$outcome" = ok ]; then touch "bazel-bin/$package/trustle.tests.theorem"; fi
    echo "INFO: Build completed successfully"
}
"#;
            let input = format!("outcome={outcome}\n{stub}\n{script}");
            let (code, log) = run(&["sh".into(), "-s".into()], dir.path(), Some(input), 5).unwrap();
            assert_eq!(code, Some(expected), "{log}");
            assert_eq!(log.contains("TRUSTLE_RATTLE_PROVED"), expected == 0);
            assert_eq!(fs::read_dir(&programs).unwrap().count(), 0);
            let outputs = dir.path().join("bazel-bin/tests/programs");
            assert_eq!(fs::read_dir(outputs).unwrap().count(), 0);
        }
    }
}
