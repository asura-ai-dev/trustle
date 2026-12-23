mod paths;
pub use paths::{localized_paths, representative_paths};
mod engine;
mod format;
pub use format::{format_design, API_LIMITS, SOURCE_LIMIT};
mod selftest;
use engine::*;
pub use selftest::selftest;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use trustle_core::*;

pub const LOGIN: &str = include_str!("../../../examples/login-lock.trustle");
pub const BUGGY: &str = include_str!("../../../examples/login-lock-buggy.trustle");
pub const LIMIT: usize = 100_000;
pub const DEPTH: usize = 1_000;
pub fn response(data: Value) -> Value {
    json!({"ok":true,"status":"passed","data":data,"diagnostics":[],"verified":[],"not_verified":[]})
}
pub fn error(code: &str, summary: &str, hint: &str) -> Value {
    json!({"ok":false,"status":"failed","data":{},"diagnostics":[{"severity":"error","code":code,"summary_ja":summary,"hint_for_ai":hint}],"verified":[],"not_verified":["設計の確認は完了していません"]})
}
pub fn syntax(e: ParseError) -> Value {
    let mut r = error("E001", &e.message, &e.hint_for_ai);
    r["diagnostics"][0]["span"] = json!(e.span);
    r["diagnostics"][0]["summary_en"] = json!(e.message_en);
    r
}
pub fn explanation(m: &SpecIr) -> Value {
    let lines = explain(m);
    response(json!({"title":m.title,"lines":lines,"text":lines.join("\n")}))
}
struct Node {
    pos: Position,
    prev: Option<(usize, usize)>,
    depth: usize,
}
fn trace(m: &SpecIr, nodes: &[Node], mut i: usize) -> Vec<Value> {
    let mut steps = Vec::new();
    loop {
        let n = &nodes[i];
        steps.push(n.pos.step(m, n.depth, n.prev.map(|p| p.1), false));
        if let Some((parent, _)) = n.prev {
            i = parent
        } else {
            break;
        }
    }
    steps.reverse();
    steps
}
fn diagnostic(code: &str, span: &Span, msg: String, english: String, hint: &str) -> Value {
    json!({"code":code,"span":span,"severity":if code.starts_with('W'){"warning"}else{"error"},"summary_ja":msg,"summary_en":english,"hint_for_ai":hint})
}
pub fn check(m: &SpecIr, max_states: usize, max_depth: usize, strict: bool) -> Value {
    let mut ds = vec![];
    let mut nodes = vec![Node {
        pos: Position::new(m),
        prev: None,
        depth: 0,
    }];
    let mut visited = HashSet::from([nodes[0].pos.clone()]);
    let mut states = HashSet::new();
    let mut violations = HashSet::new();
    let mut goals = HashSet::new();
    let mut fired = HashSet::new();
    let mut deadlocks = HashSet::new();
    let mut overlaps = HashSet::new();
    let mut overflow = HashSet::new();
    let mut cut = max_states == 0;
    let mut i = 0;
    if m.invariants.is_empty() {
        ds.push(diagnostic(
            "E105",
            &m.states[0].span,
            "守る条件が空です".into(),
            "No invariants are defined.".into(),
            "invariant で守りたい条件を明示してください",
        ))
    }
    let mut trivial = 0;
    for r in &m.invariants {
        if constant(&r.expr) == Some(1) {
            trivial += 1;
            let mut d = diagnostic(
                "E104",
                &r.span,
                format!("「{}」は常に真になるため、違反を検出できません。", r.label),
                format!("“{}” is always true and cannot detect violations.", r.label),
                "禁止したい状態や変数の組み合わせを明示してください",
            );
            d["invariant_id"] = json!(r.id);
            ds.push(d);
        }
    }
    // The insertion order is the BFS queue. Only predecessor links are stored.
    while i < nodes.len() && max_states > 0 {
        let n = &nodes[i];
        let p = n.pos.clone();
        let depth = n.depth;
        states.insert(p.state.clone());
        for r in &m.invariants {
            if !p.test(&r.expr) && violations.insert(&r.id) {
                let hint = if let Some((_, idx)) = n.prev {
                    let t = &m.transitions[idx];
                    let mut context = format!("state={}", p.state);
                    for (id, value) in &p.vars {
                        use std::fmt::Write;
                        match value {
                            Scalar::Int(n) => write!(context, ", {id}={n}"),
                            Scalar::Bool(b) => write!(context, ", {id}={b}"),
                        }
                        .unwrap();
                    }
                    format!(
                        "{} 行の {} で {context} になります。when でこの組み合わせに至る操作を除外するか、遷移先と do の更新を「{}」が成立するように修正してください。",
                        t.span.line, t.event, r.label
                    )
                } else {
                    "初期状態または変数の初期値を見直してください".into()
                };
                let mut d = diagnostic(
                    "E101",
                    &r.span,
                    format!("{depth}回の操作で「{}」に反します。", r.label),
                    format!("Invariant “{}” fails at step {depth}.", r.label),
                    &hint,
                );
                d["invariant_id"] = json!(r.id);
                d["invariant_label"] = json!(r.label);
                d["trace"] = json!(trace(m, &nodes, i));
                ds.push(d)
            }
        }
        for r in &m.reachables {
            if p.test(&r.expr) {
                goals.insert(&r.id);
            }
        }
        let mut events = HashMap::new();
        for (idx, t) in p.enabled(m) {
            fired.insert(idx);
            if events.insert(&t.event, idx).is_some() && overlaps.insert(idx) {
                ds.push(diagnostic(
                    "W203",
                    &t.span,
                    format!(
                        "「{}」で「{}」の行き先が複数あります",
                        m.state_label(&p.state),
                        t.label
                    ),
                    format!(
                        "“{}” has multiple possible outcomes in “{}”.",
                        t.label,
                        m.state_label(&p.state)
                    ),
                    "同じイベントの when が同時に成立しないようにしてください",
                ))
            }
            let next = match p.apply(m, t) {
                Ok(pos) => pos,
                Err(mut d) => {
                    if overflow.insert(idx) {
                        let mut steps = trace(m, &nodes, i);
                        steps.push(json!({"step":depth+1,"event":t.event,"label":t.label,"transition":idx,"state":p.state,"vars":p.vars,"rejected":true}));
                        d["trace"] = json!(steps);
                        ds.push(d)
                    }
                    continue;
                }
            };
            if visited.contains(&next) {
                continue;
            }
            if depth >= max_depth || nodes.len() >= max_states {
                cut = true;
                continue;
            }
            visited.insert(next.clone());
            nodes.push(Node {
                pos: next,
                prev: Some((i, idx)),
                depth: depth + 1,
            });
        }
        if events.is_empty() && deadlocks.insert(p.state.clone()) {
            let s = m.states.iter().find(|s| s.id == p.state).unwrap();
            if !s.terminal {
                ds.push(diagnostic(
                    "W202",
                    &s.span,
                    format!("「{}」で操作ができなくなります", s.label),
                    format!(
                        "No actions are available in “{}”, which is not marked as terminal.",
                        s.label
                    ),
                    "意図した終了なら terminal で宣言し、それ以外は抜け出す遷移を追加してください",
                ))
            }
        }
        i += 1;
    }
    if !cut {
        for r in &m.reachables {
            if !goals.contains(&r.id) {
                let mut d = diagnostic(
                    "E103",
                    &r.span,
                    format!("「{}」に到達できません", r.label),
                    format!("The goal “{}” cannot be reached.", r.label),
                    "遷移を追加するか when を見直してください",
                );
                d["reachable_id"] = json!(r.id);
                ds.push(d)
            }
        }
        for s in &m.states {
            if !states.contains(&s.id) {
                ds.push(diagnostic(
                    "W201",
                    &s.span,
                    format!("「{}」には到達しません", s.label),
                    format!("The state “{}” is unreachable.", s.label),
                    "この状態へ入る遷移を足すか、状態を削除してください",
                ))
            }
        }
        for (idx, t) in m.transitions.iter().enumerate() {
            if !fired.contains(&idx) {
                ds.push(diagnostic(
                    "W204",
                    &t.span,
                    format!("「{}」は一度も起きません", t.label),
                    format!("The action “{}” never runs.", t.label),
                    "出発状態と when に矛盾がないか確認してください",
                ))
            }
        }
    }
    let failed = ds.iter().any(|d| d["severity"] == "error") || strict && !ds.is_empty();
    let mut verified = vec![format!(
        "到達できる状態と変数の組み合わせを{i}通り調べました"
    )];
    let mut pending = vec![
        "本番アプリが設計どおりに動くか".to_string(),
        "Lean / Rattle による外部証明".to_string(),
    ];
    if cut {
        pending.push(format!("探索上限で打ち切りました。max_states ({max_states}) または max_depth ({max_depth}) を増やしてください"))
    }
    if m.invariants.is_empty() {
        pending.push("守る条件が空です".into())
    }
    if trivial > 0 {
        pending.push(format!("常に真になる約束{trivial}件は設計を検査できません"));
    }
    if !overflow.is_empty() {
        pending.push("範囲超過した遷移の先は未確認です".into());
    }
    if !violations.is_empty() {
        verified.push(format!(
            "調べた範囲で{}件の約束に違反する抜け道を確認しました",
            violations.len()
        ));
    }
    if !cut
        && overflow.is_empty()
        && trivial == 0
        && violations.is_empty()
        && !m.invariants.is_empty()
    {
        verified.push(format!(
            "全{}件の約束をすべての到達状態で確認しました",
            m.invariants.len()
        ))
    }
    if !cut && ds.is_empty() {
        verified
            .push("行き止まり、未到達の状態や目標、重複・未使用の操作、範囲超過はありません".into())
    }
    json!({"ok":!cut&&!failed,"status":if cut{"incomplete"}else if failed{"failed"}else if !ds.is_empty(){"warning"}else{"passed"},
 "data":{"ir":m,"states_checked":i},"diagnostics":ds,"verified":verified,"not_verified":pending})
}

pub fn simulate(m: &SpecIr, events: &[String]) -> Value {
    let mut p = Position::new(m);
    let mut steps = vec![p.step(m, 0, None, true)];
    for (i, event) in events.iter().enumerate() {
        // A transition index disambiguates enabled branches sharing an event name.
        let selected = event
            .strip_prefix('@')
            .and_then(|id| id.parse::<usize>().ok());
        let Some((idx, t)) = p
            .enabled(m)
            .find(|(i, t)| selected.map_or(t.event == *event, |j| j == *i))
        else {
            let mut r = error(
                "E002",
                &format!("{}手目の操作は選べません", i + 1),
                "直前の enabled からイベントまたは @遷移番号を選んでください",
            );
            r["data"] = json!({"steps":steps});
            return r;
        };
        match p.apply(m, t) {
            Ok(next) => p = next,
            Err(d) => {
                let mut r = error("E102", "", "");
                r["diagnostics"][0] = d;
                r["data"] = json!({"steps":steps});
                return r;
            }
        }
        steps.push(p.step(m, i + 1, Some(idx), true))
    }
    response(json!({"steps":steps}))
}

pub fn config(s: &str) -> Value {
    error(
        "CONFIG",
        s,
        "trustle --help または get_spec で入力を確認してください",
    )
}
pub fn evaluate(m: &SpecIr, action: &str, q: &Value) -> Value {
    match action {
        "check" => {
            let limit = |key: &str, def: usize| {
                q.get(key).map_or(Some(def), |v| {
                    v.as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .map(|n| n as usize)
                })
            };
            let (Some(states), Some(depth), Some(strict)) = (
                limit("max_states", LIMIT),
                limit("max_depth", DEPTH),
                q.get("strict").map_or(Some(false), Value::as_bool),
            ) else {
                return config("上限は非負整数、strict は真偽値で指定してください");
            };
            check(m, states, depth, strict)
        }
        "simulate" => match serde_json::from_value::<Vec<String>>(
            q.get("events").cloned().unwrap_or(json!([])),
        ) {
            Ok(events) => simulate(m, &events),
            Err(_) => config("events は文字列配列で指定してください"),
        },
        "explain" => explanation(m),

        _ => config("check / simulate / explain を指定してください"),
    }
}

mod options;
pub use options::{diff, evaluate_options, options_request, published_diff, suggest};

#[test]
fn syntax_keeps_japanese_and_reports_the_cause_in_english() {
    for (src, ja, en) in [
        ("model", "識別子が必要です", "Expected an identifier"),
        (
            "model m \"M\"",
            "「states」が必要です",
            "Expected \"states\"",
        ),
        (
            "model m \"M\" states { a \"A\" } initial nope",
            "未定義の状態「nope」",
            "Undefined state \"nope\"",
        ),
        (
            "model m \"M\" states { a \"A\" } initial a invariant i \"I\": nope",
            "未定義の変数「nope」",
            "Undefined variable \"nope\"",
        ),
        (
            "model m \"M\" states { a \"A\" } initial a invariant i \"I\": 1",
            "式の型が違います。Bool が必要です",
            "Expected Bool, found Int",
        ),
        (
            "model m \"M\" states { a \"A\" } initial a invariant i \"I\": true + 1",
            "演算子と左右の型が合いません",
            "Operator \"+\" cannot combine Bool and Int",
        ),
    ] {
        let report = syntax(parse(src).unwrap_err());
        let d = &report["diagnostics"][0];
        assert_eq!(d["code"], "E001");
        assert_eq!(d["summary_ja"], ja);
        assert_eq!(d["summary_en"], en);
        assert_eq!(d["span"]["line"], 1);
    }
}

#[test]
fn replay_prefix_restores_actions_for_the_current_step() {
    let model = parse(BUGGY).unwrap();
    let report = check(&model, LIMIT, DEPTH, false);
    let trace = report["diagnostics"][0]["trace"].as_array().unwrap();
    let mut events = Vec::new();
    for (i, step) in trace.iter().enumerate().take(trace.len() - 1) {
        let sim = simulate(&model, &events);
        let current = &sim["data"]["steps"][i];
        assert_eq!(current["state"], step["state"]);
        assert_eq!(current["vars"], step["vars"]);
        let next = &trace[i + 1]["transition"];
        assert!(current["enabled"]
            .as_array()
            .unwrap()
            .iter()
            .any(|action| action["transition"] == *next));
        events.push(format!("@{next}"));
    }
}
