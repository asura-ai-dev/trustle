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
    let check = json!({"tone":tone,"passed":tone=="ok","label":label,"detail":detail});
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
        json!({"tone":tone,"label":label,"detail":detail,"proved":tone=="ok","needsAttention":tone!="ok"||d.working!="clean"}),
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
            let mut promises = vec![
                json!({"kind":"start","text":format!("最初は「{}」から始まります。",m.state_label(&m.initial)),"meta":"開始状態"}),
            ];
            for (rules, meta) in [(&m.invariants, "守る約束"), (&m.reachables, "到達目標")]
            {
                for r in rules {
                    let added = diff.as_ref().is_some_and(|df| {
                        df["added_invariants"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(r.id))
                    });
                    promises.push(
                        json!({"kind":if added{"added"}else{"ok"},"text":r.label,"meta":meta}),
                    )
                }
            }
            let summary = v.note.as_ref().or(v.summary_ja.first());
            let title = if v.v == 1 {
                "最初の版".into()
            } else {
                format!("v{} から v{} で変わったこと", v.v - 1, v.v)
            };
            versions.push(json!({"v":v.v,"title":m.title,"date":date(&v.at),"summary":summary,"diffTitle":title,"diffNotes":v.summary_ja,
                "provedInThisVersion":v.proved,"promises":promises,"checkStatus":check,"proofStatus":proof,"notVerified":pending,"model":m,"diff":diff}));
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
            "tone":tone,"workingNote":working,"checkStatus":latest["checkStatus"],"proofStatus":latest["proofStatus"],"versions":versions}));
    }
    feed.sort_by(|a, b| b["at"].as_str().cmp(&a["at"].as_str()));
    feed.truncate(10);
    let data = json!({"meta":{"title":l.title,"updatedAt":date(&l.updated_at),"revision":digest},"designs":designs,"recentUpdates":feed});
    let page = TEMPLATE
        .replace("/*LIVING_DIGEST*/", digest)
        .replace("/*LIVING_JS*/", SCRIPT)
        .replace("/*LIVING_DATA*/", &data.to_string().replace('<', "\\u003c"));
    Ok((page, data))
}
