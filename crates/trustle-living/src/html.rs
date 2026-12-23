use super::*;
use chrono::{DateTime, Local};
use std::io::Read;

const TEMPLATE: &str = include_str!("../../../web/living.html");
const SCRIPT: &str = include_str!("../../../web/dist/living.js");

pub(super) fn matches_ledger(base: &Path, digest: &str) -> Result<bool> {
    let path = base.join("index.html");
    safe(&path)?;
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let mut header = Vec::new();
    file.take(256).read_to_end(&mut header)?;
    Ok(String::from_utf8_lossy(&header).contains(&format!(
        r#"<meta name="trustle-ledger" content="{digest}">"#
    )))
}

fn date(s: &str) -> String {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Local).format("%m/%d %H:%M").to_string())
        .unwrap_or_default()
}
fn badges(d: &Design, v: &Version, s: &State) -> (Value, Value) {
    let latest = d.version == v.v;
    let c = &v.check;
    let (tone, label) = match c["status"].as_str() {
        Some("passed") => ("ok", "抜け道なし"),
        Some("warning") => ("warn", "注意あり"),
        _ => ("warn", "注意あり・確認が不完全"),
    };
    let mut detail = format!("{} 通りを確認しました。", c["states_checked"]);
    if let Some(ds) = c["diagnostics"].as_array() {
        for item in ds {
            detail.push_str(item["summary_ja"].as_str().unwrap_or_default())
        }
    }
    let check = json!({"tone":tone,"passed":tone=="ok","label":label,"detail":detail,"status":c["status"],"diagnostics":c["diagnostics"]});
    let (tone, label, detail) = match d.proof.as_str() {
        _ if !latest => (
            "neutral",
            "過去の版",
            "当時の証明記録は版の履歴で確認できます。".into(),
        ),
        "proved" => (
            "ok",
            "Rattle 証明済み",
            format!("v{} の守る約束を証明しました。", v.v),
        ),
        "stale" => (
            "warn",
            "変更あり・要再証明",
            format!(
                "前回の証明は v{} です。手元の設計が変わりました。",
                s.proof.last.as_ref().unwrap().v
            ),
        ),
        "failed" => (
            "danger",
            "証明できず",
            "守る約束を見直してください。".into(),
        ),
        "simulated" => (
            "neutral",
            "模擬実行のみ",
            "実際の証明は行っていません。".into(),
        ),
        _ => (
            "neutral",
            "未証明",
            "この設計の証明記録はありません。".into(),
        ),
    };
    (
        check,
        json!({"tone":tone,"label":label,"detail":detail,"status":if latest {d.proof.as_str()}else{"past"},"lastVersion":s.proof.last.as_ref().map(|p|p.v),"proved":tone=="ok","needsAttention":tone!="ok"||d.working!="clean"}),
    )
}

pub(super) fn render(
    base: &Path,
    l: &Ledger,
    states: &[State],
    batch: &Batch,
    digest: &str,
) -> Result<(String, Value)> {
    let mut designs = vec![];
    let mut feed = vec![];
    for (d, s) in l.designs.iter().zip(states) {
        if s.versions.is_empty() {
            continue;
        }
        let dir = base.join(&d.slug);
        let mut versions = vec![];
        let mut previous = None;
        for v in s.versions.iter().rev() {
            let path = dir.join(&v.snapshot);
            let m = if let Some((_, bytes)) = batch.0.iter().find(|(p, _)| p == &path) {
                parse(std::str::from_utf8(bytes)?).map_err(|_| "版の構文が不正です")?
            } else {
                model(&dir, v)?
            };
            let diff = previous
                .as_ref()
                .map(|a| published_diff(a, &m, &v.check["status"]));
            let (check, proof) = badges(d, v, s);
            let mut pending = v.check["not_verified"].clone();
            if proof["proved"] == true {
                pending = json!(s.proof.last.as_ref().unwrap().not_verified);
                for item in ["到達目標の数理証明", "本番アプリが設計どおりに動くか"]
                {
                    if !pending.as_array().unwrap().contains(&json!(item)) {
                        pending.as_array_mut().unwrap().push(json!(item))
                    }
                }
            }
            let preview = v.preview.as_ref().ok_or("版の表示データがありません")?;
            let summary = v.note.as_ref().or(v.summary_ja.first());
            let title = if v.v == 1 {
                "最初の版".into()
            } else {
                format!("v{} から v{} で変わったこと", v.v - 1, v.v)
            };
            versions.push(json!({
                "v":v.v, "title":m.title, "date":date(&v.at), "summary":summary,
                "note":v.note,"diffTitle":title, "diffNotes":v.summary_ja, "diff":diff,
                "provedInThisVersion":v.proved, "statesChecked":v.check["states_checked"],
                "verified":v.check["verified"], "notVerified":pending,
                "checkStatus":check, "proofStatus":proof,
                "model":m, "promises":preview.promises, "flows":preview.flows
            }));
            feed.push(json!({"designId":d.id,"v":v.v,"date":date(&v.at),"at":v.at,"title":format!("{} {} v{}",d.id,m.title,v.v),"text":summary}));
            previous = Some(m);
        }
        versions.reverse();
        let latest = &versions[0];
        let working = match d.working.as_str() {
            "missing" => Some("ファイルなし"),
            "pending" => Some("確認待ち"),
            "clean" => None,
            _ => Some("作業中の変更あり"),
        };
        let tone = if d.proof == "failed" || d.working.starts_with("draft") {
            "danger"
        } else if d.check != "passed" || d.proof == "stale" || working.is_some() {
            "warn"
        } else {
            "ok"
        };
        designs.push(json!({"id":d.id,"slug":d.slug,"title":latest["title"],"subtitle":d.path,"latestVersion":d.version,"updated":date(&d.updated_at),
            "tone":tone,"workingNote":working,"working":d.working,"checkStatus":latest["checkStatus"],"proofStatus":latest["proofStatus"],"versions":versions}));
    }
    feed.sort_by(|a, b| b["at"].as_str().cmp(&a["at"].as_str()));
    feed.truncate(10);
    let data = json!({"meta":{"title":l.title,"repo":base.parent().and_then(Path::file_name).and_then(|s|s.to_str()),"updatedAt":date(&l.updated_at),"revision":digest},"designs":designs,"recentUpdates":feed});
    let page = TEMPLATE
        .replace("/*LIVING_DIGEST*/", digest)
        .replace("/*LOCALE*/", include_str!("../../../web/locale.js"))
        .replace("/*LIVING_JS*/", SCRIPT)
        .replace("/*LIVING_DATA*/", &data.to_string().replace('<', "\\u003c"));
    Ok((page, data))
}

#[cfg(test)]
thread_local! {
    pub(super) static PREVIEWS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Serialize, Deserialize)]
pub(super) struct Preview {
    schema: u8,
    ir_hash: String,
    promises: Vec<Value>,
    flows: Vec<Value>,
}
impl Preview {
    const SCHEMA: u8 = 2;

    pub(super) fn valid_for(&self, v: &Version) -> bool {
        self.schema == Self::SCHEMA && self.ir_hash == v.ir_hash
    }

    pub(super) fn new(m: &SpecIr, ir_hash: String) -> Self {
        #[cfg(test)]
        PREVIEWS_BUILT.set(PREVIEWS_BUILT.get() + 1);
        Self {
            schema: Self::SCHEMA,
            ir_hash,
            promises: m.invariants.iter().map(|r| promise(m, r)).collect(),
            flows: flows(m),
        }
    }
}

fn promise(m: &SpecIr, rule: &trustle_core::Rule) -> Value {
    use trustle_core::Expr;
    let mut states = HashSet::new();
    let mut vars = HashSet::new();
    let mut stack = vec![&rule.expr];
    while let Some(e) = stack.pop() {
        match e {
            Expr::State { state } => {
                states.insert(state);
            }
            Expr::Var { var } => {
                vars.insert(var);
            }
            Expr::Unary { arg, .. } => stack.push(arg),
            Expr::Binary { left, right, .. } => {
                stack.push(left);
                stack.push(right);
            }
            _ => {}
        }
    }
    // Only expand the original references, not the neighbours found along the way.
    let mut related = states.clone();
    let mut edges = vec![];
    for (i, t) in m.transitions.iter().enumerate() {
        if states.contains(&t.from)
            || states.contains(&t.to)
            || t.effects.iter().any(|a| vars.contains(&a.var))
        {
            // For variable-only rules show where the writes happen. Explicit
            // state references already identify exactly which boxes to light.
            if states.is_empty() {
                related.extend([&t.from, &t.to]);
            }
            edges.push(i);
        }
    }
    // Declaration order keeps the embedded bytes stable across builds and SSE polls.
    let ids: Vec<_> = m
        .states
        .iter()
        .map(|s| &s.id)
        .filter(|id| related.contains(id))
        .collect();
    json!({"id":rule.id,"text":rule.label,"related_states":ids,"related_transitions":edges})
}

fn flows(m: &SpecIr) -> Vec<Value> {
    let mut flows = vec![];
    for (label, label_en, path) in trustle_check::localized_paths(m) {
        let mut steps = vec![json!({
            "node":m.initial, "label":m.state_label(&m.initial),
            "action":"はじまり","actionEn":"Start","noteEn":"The flow starts here.", "note":"ここから始まります。"
        })];
        for i in path {
            let t = &m.transitions[i];
            let dest = m.states.iter().find(|s| s.id == t.to).unwrap();
            let (note, note_en) = if let Some(note) = &dest.note {
                (
                    note.split_inclusive('。').next().unwrap_or(note).to_owned(),
                    note.clone(),
                )
            } else if dest.terminal {
                (
                    "ここで流れが終わります。".to_owned(),
                    "The flow ends here.".to_owned(),
                )
            } else if let Some(effect) = t.effects.first() {
                (
                    format!("「{}」を更新します。", m.variable(&effect.var).label),
                    format!("Update “{}”.", m.variable(&effect.var).label),
                )
            } else if t.from == t.to {
                (
                    "同じ状態にとどまります。".to_owned(),
                    "Stay in the same state.".to_owned(),
                )
            } else if t.to == m.initial {
                (
                    "最初の状態に戻ります。".to_owned(),
                    "Return to the initial state.".to_owned(),
                )
            } else {
                (
                    format!("「{}」から移ります。", m.state_label(&t.from)),
                    format!("Move from “{}”.", m.state_label(&t.from)),
                )
            };
            steps.push(json!({
                "node":t.to, "via":i, "label":dest.label, "action":t.label, "note":note,"noteEn":note_en
            }));
        }
        flows.push(json!({"label":label,"labelEn":label_en,"steps":steps}));
    }
    flows
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_state_and_variable_references_are_not_transitive() {
        let m = parse(
            r#"model m "試験" states {a "甲", b "乙", c "丙", d "丁", e "戊", f "己"} initial a
var x: bool = false "旗"
var y: bool = false "固定"
on ab "進む" from a -> b
on bc "進む" from b -> c
on cd "進む" from c -> d
on de "立てる" from d -> e do x = true
on ef "進む" from e -> f
invariant flag "条件": !(state == b && x)
invariant var_only "変数": !x
invariant common "共通": !y"#,
        )
        .unwrap();
        let p = promise(&m, &m.invariants[0]);
        assert_eq!(p["related_states"], json!(["b"]));
        assert_eq!(p["related_transitions"], json!([0, 1, 3]));
        let p = promise(&m, &m.invariants[1]);
        assert_eq!(p["related_states"], json!(["d", "e"]));
        assert_eq!(p["related_transitions"], json!([3]));
        let p = promise(&m, &m.invariants[2]);
        assert_eq!(p["related_states"], json!([]));
        assert_eq!(p["related_transitions"], json!([]));
    }

    #[test]
    fn generated_flow_labels_keep_both_languages() {
        let m=parse(r#"model test "Test" states { a "Start", b "Done" } initial a terminal b on finish "Finish" from a -> b"#).unwrap();
        let f = &flows(&m)[0];
        assert_eq!(f["label"], "Doneまで");
        assert_eq!(f["labelEn"], "To Done");
        assert_eq!(f["steps"][0]["actionEn"], "Start");
        assert_eq!(f["steps"][1]["noteEn"], "The flow ends here.");
    }

    #[test]
    fn self_contained_and_script_safe() {
        let dir = tempfile::tempdir().unwrap();
        let attack = "</script><img src=x onerror=alert(1)>";
        fs::write(
            dir.path().join("a.trustle"),
            trustle_check::LOGIN.replace("未ログイン", attack),
        )
        .unwrap();
        run(
            dir.path(),
            Options {
                init: true,
                ..Default::default()
            },
        )
        .unwrap();
        let page = fs::read_to_string(dir.path().join(DIR).join("index.html")).unwrap();
        assert!(page.contains(r#"\u003c/script>\u003cimg"#));
        for bad in [
            attack,
            "<script src",
            "stylesheet",
            "@import",
            "https://",
            "http://",
            "new EventSource",
            "fetch(",
        ] {
            assert!(!page.contains(bad), "{bad}");
        }
    }
}
