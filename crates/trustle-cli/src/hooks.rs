//! Plan the entire change first, including JSON validation. Never reorder existing hooks.
use clap::{Args, Subcommand};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use trustle_check::{error, response};
use trustle_living::{history, root, Result};

const MARK: &str = ": trustle-living-hook=1;";
const EVENTS: [&str; 2] = ["PostToolUse", "Stop"];
const GIT_BLOCK:&str="\n# trustle-living-hook=1 begin\n: trustle-living-hook=1; command -v trustle >/dev/null 2>&1 && trustle living hook --cli git || true\n# trustle-living-hook=1 end\n";

#[derive(Subcommand)]
pub enum Action {
    Install(Flags),
    Uninstall(Flags),
    Status(Flags),
}
#[derive(Args)]
pub struct Flags {
    #[arg(long,alias="target",value_parser=["claude","codex","agy","grok","all","git"])]
    cli: Option<String>,
    #[arg(long)]
    git: bool,
    #[arg(long)]
    dry_run: bool,
    #[arg(long,default_value="user",value_parser=["user","project"])]
    scope: String,
}
fn command(cli: &str, event: &str) -> Value {
    let fallback = match (cli, event) {
        ("agy", "Stop") => r#"printf '{"decision":""}'"#,
        ("agy", _) => "printf '{}'",
        _ => "true",
    };
    let cmd=format!("{MARK} command -v trustle >/dev/null 2>&1 && trustle living hook --cli {cli} || {fallback}");
    let hook = json!({"type":"command","command":cmd,"timeout":5});
    if cli == "agy" && event == "Stop" {
        return hook;
    }
    let mut group = json!({});
    if event == "PostToolUse" && cli != "codex" {
        group["matcher"] = json!(match cli {
            "claude" => "Edit|Write|MultiEdit",
            "grok" => "Edit|Write",
            _ => "*",
        });
    }
    group["hooks"] = json!([hook]);
    group
}
fn marked(v: &Value) -> bool {
    v["command"].as_str().is_some_and(|s| s.starts_with(MARK))
}
fn owned(v: &Value) -> bool {
    marked(v)
        || v["hooks"]
            .as_array()
            .is_some_and(|a| a.len() == 1 && marked(&a[0]))
}
fn edit(doc: &mut Value, cli: &str, install: Option<bool>) -> Result<(Vec<String>, Vec<usize>)> {
    let key = if cli == "agy" {
        "trustle-living"
    } else {
        "hooks"
    };
    let obj = doc
        .as_object_mut()
        .ok_or("JSON のルートはオブジェクトが必要です")?;
    if !obj.contains_key(key) && install != Some(true) {
        return Ok(Default::default());
    }
    let group = obj
        .entry(key)
        .or_insert(json!({}))
        .as_object_mut()
        .ok_or("hooks の形式を確認してください")?;
    let was_empty = group.is_empty();
    let mut events = vec![];
    let mut positions = vec![];
    for event in EVENTS {
        if !group.contains_key(event) && install != Some(true) {
            continue;
        }
        let entries = group
            .entry(event)
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or("イベントは配列が必要です")?;
        let index = entries.iter().position(owned);
        match install {
            Some(true) => {
                let entry = command(cli, event);
                if let Some(i) = index {
                    entries[i] = entry
                } else {
                    entries.push(entry)
                }
            }
            Some(false) => {
                // An approval in Codex points at an array position. Do not renumber
                // commands someone else appended after installation.
                if cli == "codex"
                    && index.is_some_and(|i| entries[i + 1..].iter().any(|e| !owned(e)))
                {
                    return Err(format!("Codex {event} の Trustle より後ろに別の設定があります。承認位置を保つため変更を中止しました").into());
                }
                entries.retain(|e| !owned(e));
                for entry in &mut *entries {
                    if let Some(items) = entry.get_mut("hooks").and_then(Value::as_array_mut) {
                        if cli == "codex"
                            && items
                                .iter()
                                .position(marked)
                                .is_some_and(|i| items[i + 1..].iter().any(|v| !marked(v)))
                        {
                            return Err("Codex の承認位置が変わるため変更を中止しました".into());
                        }
                        items.retain(|v| !marked(v))
                    }
                }
            }
            None => (),
        }
        if let Some(i) = entries.iter().position(owned) {
            events.push(event.into());
            positions.push(i)
        }
        if index.is_some() && entries.is_empty() {
            group.shift_remove(event);
        }
    }
    if install == Some(false) && group.is_empty() && !was_empty {
        obj.shift_remove(key);
    }
    Ok((events, positions))
}
struct Plan {
    path: PathBuf,
    old: Option<String>,
    new: Option<String>,
    backup: PathBuf,
    git: bool,
}
impl Plan {
    fn apply(&self, install: bool) -> Result<()> {
        let path = &self.path;
        let old = self.old.as_ref();
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        if let Some(s) = &self.new {
            tmp.write_all(s.as_bytes())?
        }
        if old.is_some() {
            tmp.as_file()
                .set_permissions(fs::metadata(path)?.permissions())?
        }
        #[cfg(unix)]
        if self.git && !install && self.backup.is_file() {
            tmp.as_file()
                .set_permissions(fs::metadata(&self.backup)?.permissions())?;
        }
        #[cfg(unix)]
        if self.git && install {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = tmp.as_file().metadata()?.permissions();
            perms.set_mode(perms.mode() | 0o100);
            tmp.as_file().set_permissions(perms)?;
        }
        tmp.as_file().sync_all()?;
        let save_backup = install && !self.backup.try_exists()?;
        if let Some(old) = old.filter(|_| save_backup) {
            let mut bak = tempfile::NamedTempFile::new_in(parent)?;
            bak.write_all(old.as_bytes())?;
            if self.git {
                bak.as_file()
                    .set_permissions(fs::metadata(path)?.permissions())?
            }
            bak.as_file().sync_all()?;
            bak.persist_noclobber(&self.backup)?;
        }
        if path.is_symlink() || read(path)? != self.old {
            return Err("設定が別の操作で更新されました。再実行してください".into());
        }
        if self.new.is_some() {
            tmp.persist(path)?;
        } else {
            fs::remove_file(path)?;
        }
        if !install && self.backup.is_file() {
            fs::remove_file(&self.backup)?
        }
        Ok(())
    }
}
fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn git_path() -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--git-path", "hooks/pre-commit"])
        .output()?;
    if !output.status.success() {
        return Err("Git リポジトリ内で実行してください".into());
    }
    Ok(env::current_dir()?.join(std::str::from_utf8(&output.stdout)?.trim()))
}
fn plan(flags: Flags, install: Option<bool>) -> Result<Value> {
    let root = root(Path::new("."))?;
    let home = PathBuf::from(env::var_os("HOME").ok_or("HOME がありません")?);
    let project = flags.scope == "project";
    let base = if project { &root } else { &home };
    let target = flags
        .cli
        .as_deref()
        .unwrap_or(if flags.git { "git" } else { "all" });
    let mut targets = vec![];
    let mut plans = vec![];
    let history = history(&root);
    for cli in ["claude", "codex", "agy", "grok", "git"] {
        let git = cli == "git";
        if !(cli == target || (!git && target == "all") || (git && flags.git)) {
            continue;
        }
        if cli == "codex" && project {
            targets.push(json!({"cli":cli,"skipped":true}));
            continue;
        }
        let mut path = match cli {
            "claude" => base.join(".claude/settings.json"),
            "codex" => base.join(".codex/hooks.json"),
            "agy" => base.join(if project {
                ".agents/hooks.json"
            } else {
                ".gemini/config/hooks.json"
            }),
            "grok" => base.join(".grok/hooks/trustle-living.json"),
            _ => git_path()?,
        };
        if path.is_symlink() {
            path = path.canonicalize()?
        }
        let backup = path.with_file_name(format!(
            "{}.trustle-bak",
            path.file_name().unwrap().to_string_lossy()
        ));
        if backup.is_symlink() {
            return Err("バックアップがリンクです".into());
        }
        let old = read(&path)?;
        let mut new = old.clone();
        let mut positions = vec![];
        let events;
        if git {
            let previous = old.as_deref().unwrap_or("#!/bin/sh\n");
            let present = previous.contains(GIT_BLOCK);
            if previous.contains(MARK) && !present {
                return Err("既存の Trustle ブロックを確認してください".into());
            }
            if install == Some(true) && !present {
                if previous.starts_with("#!") && !previous.lines().next().unwrap().contains("sh") {
                    return Err("シェル以外の pre-commit には追記できません".into());
                }
                let pos = previous
                    .find('\n')
                    .filter(|_| previous.starts_with("#!"))
                    .map_or(0, |n| n + 1);
                new = Some(format!(
                    "{}{}{}",
                    &previous[..pos],
                    GIT_BLOCK,
                    &previous[pos..]
                ))
            } else if install == Some(false) && present {
                let restored = previous.replace(GIT_BLOCK, "");
                new = (restored != "#!/bin/sh\n" || backup.exists()).then_some(restored)
            }
            events = if new.as_ref().is_some_and(|s| s.contains(GIT_BLOCK)) {
                vec!["pre-commit".into()]
            } else {
                vec![]
            };
        } else {
            let original: Value = serde_json::from_str(old.as_deref().unwrap_or("{}"))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let mut doc = original.clone();
            (events, positions) = edit(&mut doc, cli, install)?;
            if original != doc {
                new = Some(serde_json::to_string_pretty(&doc)? + "\n");
                if install == Some(false) {
                    if let Some(saved) = read(&backup)? {
                        let mut restored: Value = serde_json::from_str(&saved)?;
                        let pristine = restored.clone();
                        edit(&mut restored, cli, Some(false))?;
                        if restored == pristine {
                            edit(&mut restored, cli, Some(true))?;
                            // Value equality ignores key ordering. Restore bytes only if order still matches.
                            if serde_json::to_vec(&restored)? == serde_json::to_vec(&original)?
                                || serde_json::to_vec(&pristine)? == serde_json::to_vec(&doc)?
                            {
                                new = Some(saved)
                            }
                        }
                    } else if doc == json!({}) {
                        new = None
                    }
                }
            }
        }
        let installed = events.len() == if git { 1 } else { 2 };
        let changed = old != new;
        let mut item = json!({"cli":cli,"file":path,"installed":installed,"events":events,"changed":changed,"last_run":history["last_run"][cli],"needs_review":false});
        if cli == "codex" && installed {
            let config = fs::read_to_string(home.join(".codex/config.toml")).unwrap_or_default();
            let review = ["post_tool_use", "stop"]
                .iter()
                .zip(positions)
                .any(|(event, i)| {
                    let key = format!("{}:{event}:{i}:0", path.display());
                    !config.split("[hooks.state.").skip(1).any(|s| {
                        s.contains(&key) && s.split('[').next().unwrap().contains("trusted_hash")
                    })
                });
            item["needs_review"] = json!(review);
            if review {
                item["hint_for_ai"] = json!("Codex を開いて Trustle の hooks を確認してください。")
            }
        }
        if flags.dry_run && changed {
            item["action"] = json!(if install == Some(true) {
                "install"
            } else {
                "uninstall"
            });
            item["entries"] = if git {
                json!(GIT_BLOCK)
            } else {
                json!({"PostToolUse":command(cli,"PostToolUse"),"Stop":command(cli,"Stop")})
            };
        }
        if changed {
            plans.push(Plan {
                path,
                old,
                new,
                backup,
                git,
            })
        }
        targets.push(item)
    }
    if !flags.dry_run {
        if let Some(add) = install {
            for plan in &plans {
                plan.apply(add)?
            }
        }
    }
    Ok(response(
        json!({"targets":targets,"changed":!plans.is_empty(),"dry_run":flags.dry_run}),
    ))
}
pub fn run(action: Action) -> Value {
    match action {
        Action::Install(f) => plan(f, Some(true)),
        Action::Uninstall(f) => plan(f, Some(false)),
        Action::Status(f) => plan(f, None),
    }
    .unwrap_or_else(|e| {
        error(
            "CONFIG",
            &e.to_string(),
            "対象ファイルの JSON と書き込み権限を確認して再実行してください",
        )
    })
}
