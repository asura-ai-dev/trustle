//! The ledger indexes immutable, checked snapshots. Working files never feed the renderer.
mod html;
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use trustle_check::{check, published_diff, response, syntax, DEPTH, LIMIT};
use trustle_core::{parse, SpecIr};

pub const DIR: &str = ".trustle-living";
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}
pub fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}
pub fn ir_hash(m: &SpecIr) -> String {
    // Source positions are the only non-semantic fields in SpecIr.
    let mut value = json!(m);
    for key in ["states", "vars", "transitions", "invariants", "reachables"] {
        for item in value[key].as_array_mut().unwrap() {
            item.as_object_mut().unwrap().remove("span");
        }
    }
    value.sort_all_objects();
    hash(value.to_string().as_bytes())
}

pub fn root(start: &Path) -> Result<PathBuf> {
    let start = start.canonicalize()?;
    let start = if start.is_file() {
        start.parent().unwrap()
    } else {
        &start
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    for p in start.ancestors() {
        if p.join(DIR).exists() || p.join(".git").exists() {
            return Ok(p.into());
        }
        if Some(p) == home.as_deref() {
            break;
        }
    }
    Ok(start.into())
}
pub fn initialized(root: &Path) -> bool {
    root.join(DIR).join("ledger.json").is_file()
}
fn safe(path: &Path) -> Result<()> {
    if path.is_symlink() {
        return Err(format!("リンクは使えません: {}", path.display()).into());
    }
    Ok(())
}
fn directory(path: &Path) -> Result<()> {
    safe(path)?;
    if !path.is_dir() {
        fs::create_dir(path)?
    }
    Ok(())
}
fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    safe(path)?;
    Ok(serde_json::from_slice(&fs::read(path)?).map_err(|e| format!("{}: {e}", path.display()))?)
}

#[derive(Serialize, Deserialize)]
struct Ledger {
    schema: u8,
    title: String,
    include: Vec<String>,
    exclude: Vec<String>,
    next_id: u64,
    url: String,
    updated_at: String,
    designs: Vec<Design>,
    #[serde(default)]
    retired: Vec<Design>,
}
impl Ledger {
    fn page_digest(&self) -> String {
        // A comment-only edit updates the scan cache, not the published page.
        // ir_hash, version and working status still participate in the digest.
        let mut ledger = json!(self);
        for design in ledger["designs"].as_array_mut().unwrap() {
            design.as_object_mut().unwrap().remove("source_hash");
        }
        hash(ledger.to_string().as_bytes())
    }
}
#[derive(Serialize, Deserialize, Default)]
struct Design {
    id: String,
    slug: String,
    path: String,
    title: String,
    version: usize,
    source_hash: String,
    ir_hash: String,
    check: String,
    proof: String,
    working: String,
    updated_at: String,
}
#[derive(Serialize, Deserialize)]
struct State {
    schema: u8,
    id: String,
    versions: Vec<Version>,
    proof: Proof,
    working: Working,
}
#[derive(Serialize, Deserialize, Default)]
struct Working {
    status: String,
    source_hash: String,
    seen_at: String,
    #[serde(default)]
    diagnostics: Vec<Value>,
}
#[derive(Serialize, Deserialize, Default)]
struct Proof {
    status: String,
    last: Option<Evidence>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Evidence {
    v: usize,
    ir_hash: String,
    target: String,
    worker: String,
    proved: bool,
    at: String,
    not_verified: Vec<String>,
    #[serde(default)]
    template: bool,
}
#[derive(Serialize, Deserialize)]
struct Version {
    v: usize,
    at: String,
    source_hash: String,
    ir_hash: String,
    snapshot: String,
    #[serde(default)]
    preview: Option<html::Preview>,
    check: Value,
    summary_ja: Vec<String>,
    note: Option<String>,
    by: String,
    #[serde(default)]
    proved: bool,
}
impl Evidence {
    fn real(&self) -> bool {
        self.proved
            && !self.template
            && self.target == "rattle"
            && matches!(self.worker.as_str(), "ssh" | "docker" | "local")
    }
}
impl State {
    fn badge(&self, current: &str) -> &'static str {
        match &self.proof.last {
            None => "none",
            Some(p) if p.worker == "fake" || p.template || p.target != "rattle" => "simulated",
            Some(p) if !p.proved => "failed",
            Some(p)
                if p.real()
                    && p.ir_hash == current
                    && self.working.status == "clean"
                    && self.versions.first().is_some_and(|v| v.ir_hash == current) =>
            {
                "proved"
            }
            _ => "stale",
        }
    }
}
fn model(dir: &Path, v: &Version) -> Result<SpecIr> {
    if v.snapshot != format!("versions/v{:04}.source", v.v) {
        return Err("版のパスが不正です".into());
    }
    let path = dir.join(&v.snapshot);
    safe(&path)?;
    let src = fs::read_to_string(path)?;
    let m = parse(&src).map_err(|_| "版の構文が壊れています")?;
    if hash(src.as_bytes()) != v.source_hash || ir_hash(&m) != v.ir_hash {
        return Err("版の内容が台帳と違います".into());
    }
    Ok(m)
}
fn patterns(list: &[String]) -> Result<globset::GlobSet> {
    let mut set = globset::GlobSetBuilder::new();
    for item in list {
        set.add(globset::Glob::new(item)?);
    }
    Ok(set.build()?)
}
fn scan(root: &Path, l: &Ledger) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    let include = patterns(&l.include)?;
    let exclude = patterns(&l.exclude)?;
    let walk = ignore::WalkBuilder::new(root)
        .hidden(false)
        .parents(false)
        .require_git(false)
        .git_global(false)
        .filter_entry(|e| {
            e.depth() == 0
                || !matches!(
                    e.file_name().to_str(),
                    Some(DIR | ".git" | "node_modules" | "target")
                )
        })
        .build();
    for entry in walk {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type().is_some_and(|t| t.is_file())
            || path.extension().is_none_or(|s| s != "trustle")
        {
            continue;
        }
        let rel = path.strip_prefix(root)?;
        if include.is_match(rel) && !exclude.is_match(rel) {
            files.insert(
                rel.to_str().ok_or("UTF-8 以外のパス")?.to_owned(),
                hash(&fs::read(path)?),
            );
        }
    }
    Ok(files)
}
fn register(l: &mut Ledger, files: &BTreeMap<String, String>) -> HashSet<String> {
    let mut new = HashSet::new();
    for (path, h) in files {
        if l.designs.iter().chain(&l.retired).any(|d| d.path == *path) {
            continue;
        }
        if let Some(d) = l
            .designs
            .iter_mut()
            .find(|d| !files.contains_key(&d.path) && d.source_hash == *h)
        {
            d.path = path.clone();
            continue;
        }
        let mut slug = Path::new(path)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>();
        if slug.is_empty() {
            slug = "design".into()
        }
        while l
            .designs
            .iter()
            .chain(&l.retired)
            .any(|d| d.slug.eq_ignore_ascii_case(&slug))
        {
            slug.push_str(&format!("-{}", l.next_id))
        }
        let id = format!("D{}", l.next_id);
        l.next_id += 1;
        new.insert(id.clone());
        l.designs.push(Design {
            id,
            slug,
            path: path.clone(),
            ..Default::default()
        })
    }
    new
}

// Only the writer holding .lock may stage files. Do not follow links or
// descend outside the ledger, design and versions directories.
fn clean_stages(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_name().to_string_lossy().starts_with(".stage-") {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else if kind.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

// Stage every write before publishing anything. The single HTML rename is last.
#[derive(Default)]
struct Batch(Vec<(PathBuf, Vec<u8>)>);
impl Batch {
    fn add(&mut self, path: PathBuf, bytes: Vec<u8>) -> Result<()> {
        safe(&path)?;
        match fs::read(&path) {
            Ok(old) if old == bytes => return Ok(()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => (),
        }
        self.0.push((path, bytes));
        Ok(())
    }
    fn json(&mut self, path: PathBuf, v: &impl Serialize) -> Result<()> {
        self.add(path, serde_json::to_vec_pretty(v)?)
    }
    fn publish(self, deadline: Option<Instant>) -> Result<()> {
        let mut staged = vec![];
        for (path, data) in self.0 {
            let mut tmp = tempfile::Builder::new()
                .prefix(".stage-")
                .tempfile_in(path.parent().unwrap())?;
            tmp.write_all(&data)?;
            tmp.flush()?;
            // Retain a rollback copy until the last rename (index.html) succeeds.
            let backup = if path.is_file() {
                let mut old = tempfile::Builder::new()
                    .prefix(".stage-")
                    .tempfile_in(path.parent().unwrap())?;
                io::copy(&mut File::open(&path)?, &mut old)?;
                Some(old)
            } else {
                None
            };
            staged.push((tmp, path, backup));
        }
        if deadline.is_some_and(|end| Instant::now() >= end) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "更新が時間切れです").into());
        }
        let mut published: Vec<(PathBuf, Option<tempfile::NamedTempFile>)> = vec![];
        for (tmp, path, backup) in staged {
            if let Err(error) = tmp.persist(&path) {
                for (dest, old) in published.into_iter().rev() {
                    if let Some(old) = old {
                        old.persist(dest)?;
                    } else {
                        fs::remove_file(dest)?
                    }
                }
                return Err(error.into());
            }
            published.push((path, backup));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Options<'a> {
    pub init: bool,
    pub title: Option<String>,
    pub include: Vec<String>,
    pub status: bool,
    pub strict: bool,
    pub paths: Vec<String>,
    pub note: Option<String>,
    pub annotate: Option<String>,
    pub remove: Option<String>,
    pub proof: Option<&'a Value>,
    pub url: Option<String>,
    pub hook: Option<&'a str>,
    pub deadline: Option<Instant>,
    pub dashboard: bool,
    pub polling: bool,
}
fn evaluate(m: &SpecIr, end: Option<Instant>) -> Option<Value> {
    let Some(end) = end else {
        return Some(check(m, LIMIT, DEPTH, false));
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let m = m.clone();
    std::thread::spawn(move || {
        let _ = tx.send(check(&m, 20_000, DEPTH, false));
    });
    rx.recv_timeout(
        end.saturating_duration_since(Instant::now())
            .min(Duration::from_millis(500)),
    )
    .ok()
}

fn update_version(
    dir: &Path,
    s: &mut State,
    m: &SpecIr,
    src: &str,
    opts: &Options,
    batch: &mut Batch,
) -> Result<()> {
    let ir = ir_hash(m);
    if s.versions.first().is_some_and(|v| v.ir_hash == ir) {
        return Ok(());
    }
    let w = &mut s.working;
    let Some(r) = evaluate(m, opts.deadline) else {
        w.status = "pending".into();
        return Ok(());
    };
    w.diagnostics = r["diagnostics"].as_array().unwrap().clone();
    if w.diagnostics.iter().any(|v| v["severity"] == "error") {
        w.status = "draft_errors".into();
        return Ok(());
    }
    if r["status"] == "incomplete" && opts.hook.is_some() {
        w.status = "pending".into();
        return Ok(());
    }
    let summary_ja = if let Some(v) = s.versions.first() {
        serde_json::from_value(
            published_diff(&model(dir, v)?, m, &r["status"])["summary_ja"].clone(),
        )?
    } else {
        vec!["最初の版".into()]
    };
    let v = s.versions.len() + 1;
    let snapshot = format!("versions/v{v:04}.source");
    let check = json!({"status":r["status"],"states_checked":r["data"]["states_checked"],"warnings":w.diagnostics.len(),"diagnostics":w.diagnostics,"verified":r["verified"],"not_verified":r["not_verified"]});
    batch.add(dir.join(&snapshot), src.as_bytes().to_vec())?;
    s.versions.insert(
        0,
        Version {
            v,
            at: now(),
            source_hash: w.source_hash.clone(),
            preview: Some(html::Preview::new(m, ir.clone())),
            ir_hash: ir,
            snapshot,
            check,
            summary_ja,
            note: opts.note.clone(),
            by: opts
                .hook
                .map_or("build".into(), |cli| format!("hook:{cli}")),
            proved: false,
        },
    );
    Ok(())
}
fn evidence(r: &Value) -> Option<Evidence> {
    let data = &r["data"];
    if data["target"] != "rattle"
        || !(data["proved"] == true
            || data["worker"] == "fake"
            || r["diagnostics"]
                .as_array()?
                .iter()
                .any(|v| v["code"] == "E301"))
    {
        return None;
    }
    let m: SpecIr = serde_json::from_value(data["ir"].clone()).ok()?;
    Some(Evidence {
        v: 0,
        at: now(),
        ir_hash: ir_hash(&m),
        target: "rattle".into(),
        worker: data["worker"].as_str()?.into(),
        proved: data["proved"] == true,
        template: data["template"] == true,
        not_verified: serde_json::from_value(r["not_verified"].clone()).ok()?,
    })
}

pub fn run(root: &Path, mut opts: Options) -> Result<Value> {
    let base = root.join(DIR);
    if opts.init {
        directory(&base)?
    }
    safe(&base)?;
    let ledger = base.join("ledger.json");
    if !opts.init && !ledger.is_file() {
        return Err("台帳がありません。trustle living init を実行してください".into());
    }
    let lock = base.join(".lock");
    safe(&lock)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if lock.metadata().is_ok_and(|m| m.nlink() != 1) {
            return Err("ロックが共有されています".into());
        }
    }
    let guard = if opts.status {
        None
    } else {
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock)?;
        if opts.hook.is_some() {
            if file.try_lock().is_err() {
                file.set_len(1)?;
                return Ok(response(json!({"changed":false})));
            }
        } else {
            file.lock()?
        }
        clean_stages(&base)?;
        Some(file)
    };
    let result = run_locked(root, &base, &ledger, &mut opts);
    if let Some(file) = guard {
        if file.metadata()?.len() > 0 {
            file.set_len(0)?;
            let mut retry = Options {
                hook: opts.hook,
                deadline: opts.deadline,
                ..Default::default()
            };
            let follow = run_locked(root, &base, &ledger, &mut retry)?;
            if follow["data"]["changed"] == true || result.is_err() {
                return Ok(follow);
            }
        }
    }
    result
}

fn run_locked(root: &Path, base: &Path, ledger: &Path, opts: &mut Options) -> Result<Value> {
    let fresh = !ledger.exists();
    let mut l: Ledger = if fresh && opts.init {
        Ledger {
            schema: 1,
            title: opts.title.take().unwrap_or("Trustle 設計手帖".into()),
            include: if opts.include.is_empty() {
                vec!["**/*.trustle".into()]
            } else {
                std::mem::take(&mut opts.include)
            },
            exclude: vec![
                ".trustle-living/**".into(),
                "target/**".into(),
                "node_modules/**".into(),
            ],
            next_id: 1,
            url: "http://127.0.0.1:3457/".into(),
            updated_at: now(),
            designs: vec![],
            retired: vec![],
        }
    } else {
        read(ledger)?
    };
    if l.schema != 1 {
        return Err("台帳の形式が違います".into());
    }
    let mut ids = HashSet::new();
    let mut slugs = HashSet::new();
    for d in l.designs.iter().chain(&l.retired) {
        if d.slug.is_empty()
            || !d
                .slug
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            || !slugs.insert(d.slug.to_lowercase())
            || !ids.insert(&d.id)
            || d.id
                .strip_prefix('D')
                .and_then(|i| i.parse::<u64>().ok())
                .is_none_or(|i| i >= l.next_id)
        {
            return Err("台帳の識別子が不正です".into());
        }
    }
    let before = json!(l);
    if let Some(url) = opts.url.take() {
        l.url = url
    }
    if let Some(slug) = &opts.remove {
        let index = l
            .designs
            .iter()
            .position(|d| &d.slug == slug)
            .ok_or("設計がありません")?;
        l.retired.push(l.designs.remove(index));
    }
    if opts
        .annotate
        .as_ref()
        .is_some_and(|slug| !l.designs.iter().any(|d| &d.slug == slug))
    {
        return Err("設計がありません".into());
    }
    let files = scan(root, &l)?;
    let new = register(&mut l, &files);
    let moved = json!(l) != before;
    let selected = opts
        .paths
        .iter()
        .map(|p| {
            let path = Path::new(p);
            let path = if path.is_absolute() {
                path.into()
            } else {
                root.join(path)
            };
            let rel = path
                .strip_prefix(root)?
                .to_string_lossy()
                .trim_start_matches("./")
                .to_owned();
            if !l.designs.iter().any(|d| d.path == rel) {
                return Err(format!("対象外の設計です: {rel}").into());
            }
            Ok(rel)
        })
        .collect::<Result<HashSet<_>>>()?;
    let proof = opts.proof.and_then(evidence);
    let mut batch = Batch::default();
    let mut rows = vec![];
    let mut states = vec![];
    let mut diagnostics = vec![];
    let mut verified = vec![];
    let mut pending = vec![];
    let mut dirty = fresh;
    let mut messages = vec![];
    let mut visible_change =
        fresh || opts.remove.is_some() || opts.annotate.is_some() || proof.is_some();
    for d in &mut l.designs {
        let dir = base.join(&d.slug);
        let path = dir.join("state.json");
        safe(&dir)?;
        safe(&dir.join("versions"))?;
        if !opts.status {
            for path in [&dir, &dir.join("versions")] {
                if path.is_dir() {
                    clean_stages(path)?;
                }
            }
        }
        let mut s: State = if new.contains(&d.id) {
            if path.exists() {
                return Err("未登録の版履歴があります。台帳を確認してください".into());
            }
            State {
                schema: 1,
                id: d.id.clone(),
                versions: vec![],
                proof: Proof::default(),
                working: Working::default(),
            }
        } else {
            read(&path)?
        };
        if s.schema != 1
            || s.id != d.id
            || s.versions
                .iter()
                .enumerate()
                .any(|(i, v)| v.v != s.versions.len() - i)
        {
            return Err("版の記録が不正です".into());
        }
        let previous = s.versions.len();
        let old_proof = d.proof.clone();
        let old_working = d.working.clone();
        let w = &s.working;
        let h = files.get(&d.path);
        let changed =
            h.is_none_or(|h| *h != w.source_hash) || w.status == "missing" || w.status == "pending";
        let can_build = !opts.status
            && opts.annotate.is_none()
            && opts.remove.is_none()
            && (selected.is_empty() || selected.contains(&d.path));
        let mut current = String::new();
        if let Some(h) = h {
            if changed || proof.is_some() || s.proof.last.is_some() {
                let bytes = fs::read(root.join(&d.path))?;
                if hash(&bytes) != *h {
                    return Err("検査中に設計が更新されました".into());
                }
                let src = std::str::from_utf8(&bytes);
                let parsed = src
                    .map_err(|_| {
                        trustle_check::error(
                            "E001",
                            "設計が UTF-8 ではありません",
                            "UTF-8 で保存してください",
                        )
                    })
                    .and_then(|src| parse(src).map_err(syntax));
                if let Ok(m) = &parsed {
                    current = ir_hash(m)
                }
                if changed {
                    dirty = true;
                    s.working = Working {
                        status: "clean".into(),
                        source_hash: h.clone(),
                        seen_at: if w.status == "pending" && w.source_hash == *h {
                            w.seen_at.clone()
                        } else {
                            now()
                        },
                        diagnostics: vec![],
                    };
                    match parsed {
                        Err(e) => {
                            s.working.status = "draft_syntax".into();
                            s.working.diagnostics = e["diagnostics"].as_array().unwrap().clone()
                        }
                        Ok(m) if can_build => {
                            update_version(&dir, &mut s, &m, src?, opts, &mut batch)?;
                            if previous != s.versions.len() {
                                d.title = m.title
                            }
                        }
                        Ok(_) if s.versions.first().is_none_or(|v| v.ir_hash != current) => {
                            s.working.status = "pending".into()
                        }
                        _ => (),
                    }
                }
            }
        } else if s.working.status != "missing" {
            s.working.status = "missing".into();
            s.working.seen_at = now();
            s.working.diagnostics.clear()
        }
        if opts.annotate.as_ref() == Some(&d.slug) {
            s.versions.first_mut().ok_or("確定版がありません")?.note = opts.note.clone();
        }
        if let Some(p) = proof
            .as_ref()
            .filter(|p| p.ir_hash == current && s.working.status == "clean")
        {
            if let Some(v) = s.versions.first_mut().filter(|v| v.ir_hash == current) {
                let mut p = p.clone();
                p.v = v.v;
                v.proved |= p.real();
                s.proof.last = Some(p)
            }
        }
        s.proof.status = s.badge(&current).into();
        d.version = s.versions.len();
        d.source_hash = s.working.source_hash.clone();
        d.proof = s.proof.status.clone();
        d.working = s.working.status.clone();
        d.updated_at = s.working.seen_at.clone();
        let mut summary = vec![];
        if let Some(v) = s.versions.first() {
            d.ir_hash = v.ir_hash.clone();
            d.check = v.check["status"]
                .as_str()
                .ok_or("検査結果が不正です")?
                .into();
            d.updated_at = v.at.clone();
            summary = v.summary_ja.clone();
            for (out, key) in [(&mut verified, "verified"), (&mut pending, "not_verified")] {
                if d.working == "clean" {
                    for line in v.check[key].as_array().ok_or("検査結果が不正です")? {
                        if d.proof == "proved"
                            && line.as_str().unwrap_or("").contains("Lean / Rattle")
                        {
                            continue;
                        }
                        out.push(json!(format!("{} {}", d.id, line.as_str().unwrap_or(""))));
                    }
                }
            }
        }
        if d.working != "clean" {
            dirty = true;
            pending.push(json!(format!("{} 作業中の変更あり", d.id)))
        }
        if d.proof == "proved" {
            verified.push(json!(format!("{} Rattle 証明済み", d.id)));
            pending.push(json!(format!("{} reachable の到達性", d.id)))
        }
        if previous != d.version {
            messages.push(format!("{} を v{} に更新", d.id, d.version))
        }
        if d.proof == "stale" && old_proof == "proved" {
            messages.push(format!("{} は要再証明", d.id))
        }
        if d.working.starts_with("draft") && d.working != old_working {
            messages.push(format!("{} は作業中の変更あり", d.id))
        }
        if d.working == "pending" && opts.hook.is_some() {
            messages.push(format!("{} は確認待ち（次回再検査）", d.id))
        }
        visible_change |= previous != d.version || d.working != old_working || d.proof != old_proof;
        if !opts.dashboard {
            diagnostics.extend(s.working.diagnostics.iter().cloned());
        }
        let mut row = json!(d);
        row["bumped"] = json!(d.version != previous);
        row["previous_version"] = json!(previous);
        row["summary_ja"] = json!(summary);
        if old_proof != d.proof {
            row["proof_changed"] = json!(format!("{old_proof}→{}", d.proof))
        }
        rows.push(row);
        if !opts.status {
            directory(&dir)?;
            directory(&dir.join("versions"))?;
            // Backfill pre-cache histories once, using validated snapshots.
            for v in &mut s.versions {
                if !v.preview.as_ref().is_some_and(|p| p.valid_for(v)) {
                    v.preview = Some(html::Preview::new(&model(&dir, v)?, v.ir_hash.clone()));
                }
            }
            batch.json(path, &s)?;
        }
        states.push(s);
    }
    let mut changed = false;
    let mut dashboard = None;
    if !opts.status {
        if fresh {
            batch.add(
                base.join(".gitignore"),
                b"index.html\nhook.log\n.lock\n.stage-*\n".to_vec(),
            )?
        }
        if (moved || visible_change) && (json!(l) != before || !batch.0.is_empty()) {
            l.updated_at = now()
        }
        let digest = l.page_digest();
        batch.json(ledger.into(), &l)?;
        if !batch.0.is_empty()
            || (!opts.polling && opts.hook.is_none())
            || !html::matches_ledger(base, &digest)?
        {
            let (html, data) = html::render(base, &l, &states, &batch, &digest)?;
            if opts.dashboard {
                dashboard = Some(data)
            }
            batch.add(base.join("index.html"), html.into_bytes())?;
        }
        changed = !batch.0.is_empty();
        if changed {
            if scan(root, &l)? != files {
                return Err("公開前に設計が更新されました".into());
            }
            batch.publish(opts.deadline)?;
            if let Some(cli) = opts.hook {
                log(root, cli, "updated", "")
            }
        }
    } else if before != json!(l) || !html::matches_ledger(base, &l.page_digest())? {
        dirty = true
    }
    let mut r = response(
        json!({"root":root,"url":l.url,"html":".trustle-living/index.html","designs":rows,"changed":changed,"messages":messages,"hook":history(root),"outdated":if opts.status{dirty}else{l.designs.iter().any(|d|d.working!="clean")}}),
    );
    if (!opts.init
        && !opts.status
        && opts.annotate.is_none()
        && opts.remove.is_none()
        && l.designs.iter().any(|d| d.working.starts_with("draft")))
        || opts.strict && dirty
    {
        r["ok"] = json!(false);
        r["status"] = json!("failed")
    }
    if let Some(data) = dashboard {
        r["data"]["dashboard"] = data;
    }
    if opts.status {
        r["data"]["ledger"] = json!(l);
    }
    if l.designs.iter().any(|d| d.proof == "stale") {
        r["data"]["hint_for_ai"] =
            json!("変更あり・要再証明の設計があります。必要なら Rattle で再証明してください。")
    }
    r["diagnostics"] = json!(diagnostics);
    r["verified"] = json!(verified);
    r["not_verified"] = json!(pending);
    Ok(r)
}
pub fn history(root: &Path) -> Value {
    let mut data = json!({"last_run":{},"last_error":null});
    for line in fs::read_to_string(root.join(DIR).join("hook.log"))
        .unwrap_or_default()
        .lines()
    {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            if let Some(cli) = v["cli"].as_str() {
                data["last_run"][cli] = v["at"].clone()
            }
            if v["status"] == "error" {
                data["last_error"] = v;
            }
        }
    }
    data
}
pub fn log(root: &Path, cli: &str, status: &str, message: &str) {
    let base = root.join(DIR);
    if base.is_symlink() || !initialized(root) {
        return;
    }
    let path = base.join("hook.log");
    if path.is_symlink() {
        return;
    }
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut lines = old.lines().rev().take(199).collect::<Vec<_>>();
    lines.reverse();
    let line = json!({"at":now(),"cli":cli,"status":status,"message":message}).to_string();
    lines.push(&line);
    // Error logging can run outside .lock. Keep its temporary file out of .stage-*.
    if let Ok(mut tmp) = tempfile::NamedTempFile::new_in(&base) {
        if writeln!(tmp, "{}", lines.join("\n")).is_ok() {
            let _ = tmp.persist(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trustle_check::{BUGGY, LOGIN};
    #[test]
    fn small_hook_reuses_large_version_previews() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let large = root.join("large.trustle");
        let small = root.join("small.trustle");
        fs::write(&small, LOGIN).unwrap();
        // Five independent counters with eight values each = 32,768 positions.
        for version in 1..=3 {
            let mut src =
                format!(r#"model big "大規模{version}" states {{ a "開始" }} initial a "#);
            for i in 0..5 {
                src.push_str(&format!(r#"var x{i}: int(0..7) = 0 "値{i}" "#));
            }
            for i in 0..5 {
                src.push_str(&format!(
                    r#"on step{i} "進む" from a when x{i} < 7 -> a do x{i} = x{i} + 1 "#
                ));
            }
            src.push_str(r#"invariant limit "上限": x0 <= 7"#);
            fs::write(&large, src).unwrap();
            run(
                root,
                Options {
                    init: version == 1,
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let path = root.join(DIR).join("large/state.json");
        let state: State = read(&path).unwrap();
        assert_eq!(state.versions.len(), 3);
        for v in &state.versions {
            assert_eq!(v.check["states_checked"], 32768);
            assert!(v.preview.as_ref().unwrap().valid_for(v));
        }
        // A fast machine could meet the deadline even after a cache regression.
        // Count actual preview generations as well as measuring elapsed time.
        html::PREVIEWS_BUILT.set(0);
        fs::write(small, LOGIN.replace("未ログイン", "ログイン前")).unwrap();
        let start = Instant::now();
        let budget = Duration::from_millis(800);
        let result = run(
            root,
            Options {
                hook: Some("git"),
                deadline: Some(start + budget),
                ..Default::default()
            },
        )
        .unwrap();
        let elapsed = start.elapsed();
        eprintln!("small hook with 3 cached versions: {elapsed:?}");
        assert!(elapsed < budget);
        assert_eq!(html::PREVIEWS_BUILT.get(), 1);
        let row = &result["data"]["designs"][1];
        assert_eq!(row["working"], "clean");
        assert_eq!(row["version"], 2);
    }

    #[test]
    fn next_hook_checks_unchanged_pending_source() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for name in ["a.trustle", "b.trustle"] {
            fs::write(root.join(name), LOGIN).unwrap();
        }
        // A partial build leaves b with the same pending status and source hash as a timeout.
        let first = run(
            root,
            Options {
                init: true,
                paths: vec!["a.trustle".into()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(first["data"]["designs"][1]["working"], "pending");
        let next = run(
            root,
            Options {
                hook: Some("git"),
                ..Default::default()
            },
        )
        .unwrap();
        let row = &next["data"]["designs"][1];
        assert_eq!(row["working"], "clean");
        assert_eq!(row["version"], 1);
        assert_eq!(next["data"]["messages"], json!(["D2 を v1 に更新"]));
    }

    #[test]
    fn repair_interrupted_publication_and_clean_only_staging_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let base = root.join(DIR);
        let src = root.join("a.trustle");
        let page = base.join("index.html");
        let ledger = base.join("ledger.json");
        fs::write(&src, LOGIN).unwrap();
        run(
            root,
            Options {
                init: true,
                ..Default::default()
            },
        )
        .unwrap();
        let old = fs::read(&page).unwrap();
        fs::write(&src, LOGIN.replace("ログアウトする", "終了")).unwrap();
        run(root, Options::default()).unwrap();
        let current = fs::read(&page).unwrap();
        let bytes = fs::read(&ledger).unwrap();
        assert!(
            html::matches_ledger(&base, &read::<Ledger>(&ledger).unwrap().page_digest()).unwrap()
        );
        let stale = base.join(".stage-abandoned");
        fs::create_dir(&stale).unwrap();
        fs::write(stale.join("partial"), "data").unwrap();
        let orphan = base.join("a/versions/.stage-interrupted");
        fs::write(&orphan, "data").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root, base.join(".stage-link")).unwrap();
        for hook in [Some("git"), None] {
            for missing in [false, true] {
                if missing {
                    fs::remove_file(&page).unwrap();
                } else {
                    fs::write(&page, &old).unwrap();
                }
                let status = run(
                    root,
                    Options {
                        status: true,
                        strict: true,
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(status["ok"], false);
                let result = run(
                    root,
                    Options {
                        hook,
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(result["data"]["changed"], true);
                assert_eq!(result["data"]["designs"][0]["version"], 2);
                assert!(fs::read(&page).unwrap() == current);
                assert_eq!(fs::read(&ledger).unwrap(), bytes);
                assert!(!stale.exists() && !orphan.exists());
                #[cfg(unix)]
                assert!(base.join(".stage-link").is_symlink());
            }
        }
    }

    #[test]
    fn proof_is_bound_to_checked_content() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let src = root.join("login.trustle");
        fs::write(&src, LOGIN).unwrap();
        run(
            root,
            Options {
                init: true,
                ..Default::default()
            },
        )
        .unwrap();
        let mut result = check(&parse(LOGIN).unwrap(), LIMIT, DEPTH, false);
        result["data"]["target"] = json!("rattle");
        result["data"]["worker"] = json!("ssh");
        result["data"]["proved"] = json!(true);
        let apply = |proof: &Value| {
            run(
                root,
                Options {
                    proof: Some(proof),
                    ..Default::default()
                },
            )
            .unwrap()["data"]["designs"][0]["proof"]
                .clone()
        };
        let badge = || {
            run(
                root,
                Options {
                    status: true,
                    ..Default::default()
                },
            )
            .unwrap()["data"]["designs"][0]["proof"]
                .clone()
        };
        let check_kpi = |proved: bool| {
            let r = run(
                root,
                Options {
                    dashboard: true,
                    ..Default::default()
                },
            )
            .unwrap();
            let status = &r["data"]["dashboard"]["designs"][0]["proofStatus"];
            assert_eq!(status["proved"], proved);
            assert_eq!(status["needsAttention"], !proved);
        };
        check_kpi(false); // Unproved
        assert_eq!(apply(&result), "proved");
        check_kpi(true);
        fs::write(&src, format!("# note\n{LOGIN}")).unwrap();
        assert_eq!(badge(), "proved");
        for text in ["model", BUGGY, &LOGIN.replace("未ログイン", "未認証")] {
            fs::write(&src, text).unwrap();
            assert_eq!(badge(), "stale");
            assert_eq!(apply(&result), "stale");
            check_kpi(false); // Working draft or stale published version
            let page = fs::read_to_string(root.join(DIR).join("index.html")).unwrap();
            assert!(!page.contains("\"proved\":true"));
            assert!(page.contains("変更あり・要再証明"));
        }
        fs::write(&src, LOGIN).unwrap();
        result["data"]["worker"] = json!("fake");
        assert_eq!(apply(&result), "simulated");
        check_kpi(false);
        result["data"]["worker"] = json!("local");
        result["data"]["template"] = json!(true);
        assert_ne!(apply(&result), "proved");
    }
    #[test]
    fn deadline_and_damaged_ledger_preserve_publication() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let path = root.join("a.trustle");
        fs::write(&path, LOGIN).unwrap();
        run(
            root,
            Options {
                init: true,
                ..Default::default()
            },
        )
        .unwrap();
        let page = root.join(DIR).join("index.html");
        let old = fs::read(&page).unwrap();
        fs::write(&path, LOGIN.replace("ログアウトする", "終了")).unwrap();
        assert!(run(
            root,
            Options {
                hook: Some("git"),
                deadline: Some(Instant::now()),
                ..Default::default()
            }
        )
        .is_err());
        assert_eq!(fs::read(&page).unwrap(), old);
        fs::write(root.join(DIR).join("ledger.json"), "{").unwrap();
        assert!(run(root, Options::default()).is_err());
        assert_eq!(fs::read(page).unwrap(), old);
    }
}
