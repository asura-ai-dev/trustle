use crate::service::config;
use serde_json::{json, Value};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};
use trustle_check::response;
pub const TEXT: &str = include_str!("../../../skills/trustle/SKILL.md");
pub const HELP: &str = "配置先
  claude   ~/.claude/skills/trustle/SKILL.md
  codex    ~/.codex/skills/trustle/SKILL.md
  agents   ~/.agents/skills/trustle/SKILL.md
  project  ./.agents/skills/trustle/SKILL.md
--target 無指定時は agents と、~/.claude や ~/.codex が存在するものが対象です。
project は明示指定時のみ対象です。変更済みのファイルは --force で上書きまたは削除します。";

enum Outcome {
    Changed,
    Skipped,
    Absent,
}

fn update(file: &Path, install: bool, force: bool) -> io::Result<Outcome> {
    match fs::read(file) {
        Ok(bytes) if !force && bytes != TEXT.as_bytes() => return Ok(Outcome::Skipped),
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if !install {
                return Ok(Outcome::Absent);
            }
        }
        Err(e) => return Err(e),
    }
    if install {
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, TEXT)?;
        Ok(Outcome::Changed)
    } else {
        fs::remove_file(file)?;
        Ok(Outcome::Changed)
    }
}

pub fn change(target: Option<String>, install: bool, force: bool) -> Value {
    let home = env::var_os("HOME").map(PathBuf::from);
    let mut paths = vec![];
    let mut skipped = vec![];
    let mut errors = vec![];
    for kind in ["claude", "codex", "agents", "project"] {
        if target.as_deref().is_some_and(|t| t != kind) {
            continue;
        }
        let dir = if kind == "project" {
            PathBuf::from(".agents")
        } else if let Some(home) = &home {
            home.join(format!(".{kind}"))
        } else {
            return config("HOME がありません");
        };
        if target.is_none() && (kind == "project" || kind != "agents" && !dir.is_dir()) {
            continue;
        }
        let file = dir.join("skills/trustle/SKILL.md");
        match update(&file, install, force) {
            Ok(Outcome::Skipped) => skipped.push(file),
            Ok(Outcome::Absent) => (),
            Ok(Outcome::Changed) => paths.push(file),
            Err(e) => errors.push(format!("{} {e}", file.display())),
        }
    }
    let data = json!({"paths":paths,"installed":install,"skipped":skipped});
    if errors.is_empty() {
        response(data)
    } else {
        let mut r = config(&errors.join("、"));
        r["data"] = data;
        r
    }
}
