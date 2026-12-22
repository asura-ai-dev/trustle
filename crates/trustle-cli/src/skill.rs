use crate::service::config;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use trustle_check::response;

macro_rules! skill {
    ($name:literal, [$($file:literal),* $(,)?]) => {
        (
            $name,
            &[$((
                $file,
                include_str!(concat!("../../../skills/", $name, "/", $file)),
            )),*],
        )
    };
}
/// Each skill is a folder: `SKILL.md` first, then the references it links to.
pub const SKILLS: [(&str, &[(&str, &str)]); 2] = [
    skill!(
        "trustle",
        [
            "SKILL.md",
            "references/design-and-spec.md",
            "references/options-and-review.md",
            "references/living-and-rattle.md",
            "references/gotchas.md",
        ]
    ),
    skill!(
        "trustle-init",
        [
            "SKILL.md",
            "references/cli-hooks-guide.md",
            "references/mcp-and-rattle-setup.md",
        ]
    ),
];
pub const NAMES: [&str; 2] = [SKILLS[0].0, SKILLS[1].0];
pub const HELP: &str = "配置するスキル（フォルダごと。SKILL.md と references/*.md）
  trustle       設計の検査・確認画面・証明
  trustle-init  導入後の初期設定（hooks・育つ設計手帖・MCP・Rattle 接続）
配置先
  claude   ~/.claude/skills/<スキル名>/
  codex    ~/.codex/skills/<スキル名>/
  agents   ~/.agents/skills/<スキル名>/
  project  ./.agents/skills/<スキル名>/
--target 無指定時は agents と、~/.claude や ~/.codex が存在するものが対象です。
project は明示指定時のみ対象です。
変更済みのファイルがあるスキルは、スキルごと手を付けません。--force で上書きまたは削除します。
過去の版の SKILL.md がそのまま残っている場合は、--force なしで最新に更新します。
スキルのフォルダやファイルがシンボリックリンクの場合は、何も変更せずに終了します。";

pub fn print(skill: &str, file: &str) -> Value {
    let files = SKILLS.iter().find(|(name, _)| *name == skill).unwrap().1;
    match files.iter().find(|(name, _)| *name == file) {
        Some((_, text)) => response(json!({"text":text})),
        None => config(&format!(
            "{skill} に {file} はありません。指定できるのは {} です",
            files
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join("、")
        )),
    }
}

/// SHA-256 of every `SKILL.md` a past release shipped. A file that matches one
/// was never edited by the person, so it is safe to bring up to date.
const LEGACY: [(&str, &str, &[&str]); 1] = [(
    "trustle",
    "SKILL.md",
    &[
        "caa4971553bf30dccfc3a37d126ae786d1c21a13d83a24e96542d736345ab564",
        "152e02fa6517120277850346cad6241327c0085e64d6b01e4d6532766fa0529a",
        "3b624c99edeceabb0622ea455b7cb956d1366485c0e47f25f382facf62575d25",
        "c1883ba759da7906571fc357f288f4898df9947a1dae04bc275b55eea0e7fe4c",
        "09b2762928cc103aa0b3830c0c4f0c77ab86cbb1768d4329e4fddfb5b64e3d75",
    ],
)];

fn official(skill: &str, name: &str, text: &str, bytes: &[u8]) -> bool {
    bytes == text.as_bytes()
        || LEGACY.iter().any(|(s, n, hashes)| {
            *s == skill
                && *n == name
                && hashes.contains(&format!("{:x}", Sha256::digest(bytes)).as_str())
        })
}

/// What sits at `path` itself. A symlink is reported as a symlink, never followed.
fn entry(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// `~/.claude` and `~/.claude/skills` may be symlinks to a shared folder.
/// Returns whether the folder is there. A dangling link or a file is an error.
fn shared_dir(path: &Path) -> Result<bool, String> {
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(format!("{} はフォルダではありません", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => match entry(path) {
            Ok(None) => Ok(false),
            Ok(Some(_)) => Err(format!("{} はリンク切れです", path.display())),
            Err(e) => Err(format!("{} {e}", path.display())),
        },
        Err(e) => Err(format!("{} {e}", path.display())),
    }
}

/// One skill in one place: each file with the bytes it holds now.
struct Plan {
    root: PathBuf,
    files: Vec<(PathBuf, &'static str, Option<Vec<u8>>)>,
}

/// Reads without changing anything. Inside the skill folder nothing may be a
/// symlink: writing or deleting through one would reach files outside it.
fn inspect(
    root: PathBuf,
    files: &[(&'static str, &'static str)],
    errors: &mut Vec<String>,
) -> Option<Plan> {
    let before = errors.len();
    for dir in [root.clone(), root.join("references")] {
        match entry(&dir) {
            Ok(None) => (),
            Ok(Some(meta)) if meta.is_symlink() => errors.push(format!(
                "{} はシンボリックリンクです。リンクを外してからやり直してください",
                dir.display()
            )),
            Ok(Some(meta)) if !meta.is_dir() => {
                errors.push(format!("{} はフォルダではありません", dir.display()))
            }
            Ok(Some(_)) => continue,
            Err(e) => errors.push(format!("{} {e}", dir.display())),
        }
        break;
    }
    if errors.len() > before {
        return None;
    }
    let mut plan = Plan {
        root,
        files: vec![],
    };
    for (name, text) in files {
        let file = plan.root.join(name);
        let old = match entry(&file) {
            Ok(None) => None,
            Ok(Some(meta)) if meta.is_symlink() => {
                errors.push(format!(
                    "{} はシンボリックリンクです。リンクを外してからやり直してください",
                    file.display()
                ));
                continue;
            }
            Ok(Some(meta)) if !meta.is_file() => {
                errors.push(format!("{} はファイルではありません", file.display()));
                continue;
            }
            Ok(Some(_)) => match fs::read(&file) {
                Ok(bytes) => Some(bytes),
                Err(e) => {
                    errors.push(format!("{} {e}", file.display()));
                    continue;
                }
            },
            Err(e) => {
                errors.push(format!("{} {e}", file.display()));
                continue;
            }
        };
        plan.files.push((file, text, old));
    }
    (errors.len() == before).then_some(plan)
}

/// Writes next to the target and renames over it. The rename swaps the name,
/// so a hard link elsewhere keeps its old content, and a half-written file is
/// never visible.
fn put(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(".trustle-");
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o644));
    let mut tmp = builder.tempfile_in(file.parent().unwrap())?;
    tmp.write_all(bytes)?;
    tmp.persist(file).map(drop).map_err(|e| e.error)
}

enum Undo {
    /// Put the old bytes back, or delete the file if there were none.
    File(PathBuf, Option<Vec<u8>>),
    Dir(PathBuf),
}

/// The skill folder and `references/` must be real folders, made here or
/// already checked. A symlink that appeared since the check is refused.
fn own_dir(dir: &Path, undo: &mut Vec<Undo>) -> io::Result<()> {
    match fs::create_dir(dir) {
        Ok(()) => undo.push(Undo::Dir(dir.into())),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if !fs::symlink_metadata(dir)?.is_dir() {
                return Err(e);
            }
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

fn shared_dirs(dir: &Path, undo: &mut Vec<Undo>) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent().filter(|p| !p.as_os_str().is_empty()) {
        shared_dirs(parent, undo)?;
    }
    fs::create_dir(dir)?;
    undo.push(Undo::Dir(dir.into()));
    Ok(())
}

fn apply(plan: &Plan, install: bool, undo: &mut Vec<Undo>) -> Result<(), String> {
    let refs = plan.root.join("references");
    let fail = |path: &Path, e: io::Error| format!("{} {e}", path.display());
    if install {
        let skills = plan.root.parent().unwrap();
        shared_dirs(skills, undo).map_err(|e| fail(skills, e))?;
        own_dir(&plan.root, undo).map_err(|e| fail(&plan.root, e))?;
        own_dir(&refs, undo).map_err(|e| fail(&refs, e))?;
    }
    for (file, text, old) in &plan.files {
        match old {
            Some(bytes) if install && bytes == text.as_bytes() => continue,
            None if !install => continue,
            _ => (),
        }
        if install {
            put(file, text.as_bytes())
        } else {
            fs::remove_file(file)
        }
        .map_err(|e| fail(file, e))?;
        undo.push(Undo::File(file.clone(), old.clone()));
    }
    if !install {
        // Only empty folders go. Files the person added and other tools' files stay.
        for dir in [refs, plan.root.clone()] {
            if fs::remove_dir(&dir).is_ok() {
                undo.push(Undo::Dir(dir));
            }
        }
    }
    Ok(())
}

fn roll_back(undo: Vec<Undo>, install: bool) {
    for step in undo.into_iter().rev() {
        let _ = match step {
            Undo::File(file, Some(old)) => {
                fs::create_dir_all(file.parent().unwrap()).and_then(|_| put(&file, &old))
            }
            Undo::File(file, None) => fs::remove_file(file),
            Undo::Dir(dir) if install => fs::remove_dir(dir),
            Undo::Dir(dir) => fs::create_dir_all(dir),
        };
    }
}

pub fn change(target: Option<String>, install: bool, force: bool) -> Value {
    // An empty HOME would turn `~/.agents` into `./.agents`.
    let home = env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    let mut plans = vec![];
    let mut skipped = vec![];
    let mut errors = vec![];
    // First look at every place. Nothing is written until all of them are safe.
    for kind in ["claude", "codex", "agents", "project"] {
        if target.as_deref().is_some_and(|t| t != kind) {
            continue;
        }
        let dir = if kind == "project" {
            PathBuf::from(".agents")
        } else if let Some(home) = &home {
            home.join(format!(".{kind}"))
        } else {
            return config("HOME がありません。HOME を設定してからやり直してください");
        };
        if target.is_none() && (kind == "project" || kind != "agents" && !dir.is_dir()) {
            continue;
        }
        let skills = dir.join("skills");
        match shared_dir(&dir).and_then(|there| Ok(there && shared_dir(&skills)?)) {
            Ok(true) => (),
            Ok(false) if install => (),
            Ok(false) => continue,
            Err(e) => {
                errors.push(e);
                continue;
            }
        }
        for (skill, files) in SKILLS {
            let Some(plan) = inspect(skills.join(skill), files, &mut errors) else {
                continue;
            };
            let edited: Vec<_> = plan
                .files
                .iter()
                .filter(|(file, text, old)| {
                    let name = file.strip_prefix(&plan.root).unwrap().to_str().unwrap();
                    old.as_ref()
                        .is_some_and(|bytes| !official(skill, name, text, bytes))
                })
                .map(|(file, ..)| file.clone())
                .collect();
            if force || edited.is_empty() {
                plans.push(plan)
            } else {
                // A half-updated skill would mix old and new text, so it stays whole.
                skipped.extend(edited)
            }
        }
    }
    let data = |paths: Vec<&PathBuf>| json!({"paths":paths,"installed":install,"skipped":skipped,"skills":NAMES});
    if errors.is_empty() {
        let mut undo = vec![];
        for plan in &plans {
            if let Err(e) = apply(plan, install, &mut undo) {
                roll_back(undo, install);
                errors.push(format!("{e}。今回の変更は元に戻しました"));
                break;
            }
        }
    } else {
        errors.push("何も変更していません".into());
    }
    if !errors.is_empty() {
        let mut r = config(&errors.join("、"));
        r["data"] = data(vec![]);
        return r;
    }
    let paths = plans
        .iter()
        .flat_map(|plan| &plan.files)
        .filter(|(_, _, old)| install || old.is_some())
        .map(|(file, ..)| file)
        .collect();
    let mut r = response(data(paths));
    if !skipped.is_empty() {
        let verb = if install { "更新" } else { "削除" };
        r["diagnostics"] = json!([{
            "severity":"warning",
            "code":"SKILL_EDITED",
            "summary_ja":format!("変更済みのファイルがあるスキルは、スキルごと{verb}を見送りました"),
            "hint_for_ai":format!("data.skipped のファイルは人が書き換えています。中身を確認し、同梱版で置き換えてよければ --force を付けてやり直してください。--force なしでは、そのスキルの SKILL.md と references/ をどちらも{verb}しません"),
        }]);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn on_disk(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                on_disk(&path, base, out)
            } else {
                out.insert(path.strip_prefix(base).unwrap().to_string_lossy().into());
            }
        }
    }

    #[test]
    fn every_skill_file_is_embedded_and_linked() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        let mut expected = BTreeSet::new();
        on_disk(&source, &source, &mut expected);
        let mut embedded = BTreeSet::new();
        for (skill, files) in SKILLS {
            let (first, entry) = files[0];
            assert_eq!(first, "SKILL.md");
            assert!(entry.starts_with(&format!("---\nname: {skill}\n")));
            let lines = entry.lines().count();
            assert!((80..=120).contains(&lines), "{skill}: {lines} 行");
            for (name, text) in files {
                assert!(embedded.insert(format!("{skill}/{name}")));
                assert!(!text.trim().is_empty());
                // The entry file must tell the agent when to open each reference.
                assert!(*name == "SKILL.md" || entry.contains(&format!("`{name}`")));
            }
            // A link to a reference that is not shipped would be a dead end.
            for text in files.iter().map(|(_, text)| text) {
                for link in text
                    .split('`')
                    .filter(|s| s.starts_with("references/") && s.ends_with(".md"))
                {
                    assert!(
                        SKILLS
                            .iter()
                            .any(|(_, all)| all.iter().any(|(name, _)| name == &link)),
                        "{skill}: {link}"
                    );
                }
            }
        }
        assert_eq!(embedded, expected);
    }

    #[test]
    fn print_selects_a_file_or_lists_the_choices() {
        assert_eq!(
            print("trustle", "SKILL.md")["data"]["text"],
            SKILLS[0].1[0].1
        );
        assert_eq!(
            print("trustle-init", "references/cli-hooks-guide.md")["data"]["text"],
            SKILLS[1].1[1].1
        );
        let missing = print("trustle-init", "references/gotchas.md");
        assert_eq!(missing["diagnostics"][0]["code"], "CONFIG");
        assert!(missing["diagnostics"][0]["summary_ja"]
            .as_str()
            .unwrap()
            .contains("references/mcp-and-rattle-setup.md"));
    }
}
