use super::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
struct Proposal {
    id: String,
    title: String,
    source: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    recommended: bool,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    pros: Vec<String>,
    #[serde(default)]
    cons: Vec<String>,
}

fn valid(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max
}

impl Proposal {
    fn valid(&self) -> bool {
        valid(&self.id, 64)
            && valid(&self.title, 200)
            && self.label.chars().count() <= 40
            && self.reason.chars().count() <= 500
            && [&self.pros, &self.cons]
                .iter()
                .all(|xs| xs.len() <= 5 && xs.iter().all(|s| valid(s, 200)))
            && self.source.len() <= SOURCE_LIMIT
    }
}

fn measured(m: &SpecIr, limits: &Value) -> Value {
    let mut r = evaluate(m, "check", limits);
    let fields = r.as_object_mut().unwrap();
    if let Some(Value::Object(data)) = fields.remove("data") {
        fields.extend(data);
    }
    let ds = r["diagnostics"].as_array().unwrap();
    let errors = ds.iter().filter(|d| d["severity"] == "error").count();
    r["warnings"] = json!(ds.len() - errors);
    r["errors"] = json!(errors);
    r
}

pub fn diff(base: &SpecIr, candidate: &SpecIr) -> Value {
    let limits = json!({});
    compare(
        base,
        candidate,
        &measured(base, &limits),
        &measured(candidate, &limits),
    )
}

fn edge(t: &Transition, index: usize) -> Value {
    json!({"index":index,"event":t.event,"label":t.label,"from":t.from,"to":t.to})
}

fn rules_changed(a: &[Rule], b: &[Rule]) -> bool {
    a.len() != b.len()
        || a.iter()
            .any(|r| !b.iter().any(|s| r.id == s.id && r.expr == s.expr))
}

// Keep the complete lists in the diff and only a few examples in the preview.
fn summarize<'a>(
    summary: &mut Vec<String>,
    english: &mut Vec<String>,
    kind: &str,
    action: &str,
    mut labels: impl Iterator<Item = &'a str>,
) {
    let Some(first) = labels.next() else { return };
    let mut names = format!("「{first}」");
    let mut more = 0;
    let mut second = None;
    for label in labels {
        more += 1;
        if second.is_none() && label != first {
            second = Some(label);
        }
    }
    if let Some(label) = second {
        names.push_str(&format!("、「{label}」"));
        more -= 1;
    }
    if more > 0 {
        names.push_str(&format!("ほか{more}件"));
    }
    let noun = match kind {
        "操作" => "action",
        "状態" => "state",
        "変数" => "variable",
        "守る約束" => "invariant",
        _ => unreachable!(),
    };
    let verb = match action {
        "追加" => "Add",
        "削除" => "Remove",
        "変更" => "Change",
        _ => unreachable!(),
    };
    let plural = if second.is_some() || more > 0 {
        "s"
    } else {
        ""
    };
    let mut line = format!("{verb} {noun}{plural} “{first}”");
    if let Some(label) = second {
        line.push_str(&format!(", “{label}”"));
    }
    if more > 0 {
        line.push_str(&format!(" and {more} more"));
    }
    english.push(line);
    summary.push(format!("{kind}{names}を{action}します"));
}

/// Structural diff for two published versions, both checked without errors.
pub fn published_diff(a: &SpecIr, b: &SpecIr, status: &Value) -> Value {
    compare(
        a,
        b,
        &json!({"errors":0}),
        &json!({"errors":0,"status":status}),
    )
}

fn compare(a: &SpecIr, b: &SpecIr, before: &Value, after: &Value) -> Value {
    let states = |m: &SpecIr, other: &SpecIr| {
        m.states
            .iter()
            .filter(|s| !other.states.iter().any(|o| o.id == s.id))
            .map(|s| s.id.clone())
            .collect::<Vec<_>>()
    };
    let added_states = states(b, a);
    let removed_states = states(a, b);
    let changed_states: Vec<_> = b
        .states
        .iter()
        .filter(|s| {
            a.states.iter().any(|o| {
                o.id == s.id
                    && (o.label != s.label
                        || o.terminal != s.terminal
                        || o.note != s.note
                        || o.files != s.files
                        || (a.initial == s.id) != (b.initial == s.id))
            })
        })
        .map(|s| s.id.clone())
        .collect();

    // An event may have several branches. Reserve exact matches before pairing
    // changed branches, so moving lines or deleting one branch doesn't shift all IDs.
    let mut used = vec![false; a.transitions.len()];
    let mut pairs = vec![None; b.transitions.len()];
    for pass in 0..4 {
        for (j, t) in b.transitions.iter().enumerate() {
            if pairs[j].is_some() {
                continue;
            }
            if let Some((i, _)) = a.transitions.iter().enumerate().find(|(i, s)| {
                if used[*i] || s.event != t.event {
                    return false;
                }
                match pass {
                    0 => {
                        s.from == t.from
                            && s.to == t.to
                            && s.guard == t.guard
                            && s.effects == t.effects
                            && s.label == t.label
                    }
                    1 => s.from == t.from && s.guard == t.guard,
                    2 => s.from == t.from && s.to == t.to,
                    _ => true,
                }
            }) {
                used[i] = true;
                pairs[j] = Some(i);
            }
        }
    }
    let mut added = vec![];
    let mut changed = vec![];
    let mut summary = vec![];
    let mut english = vec![];
    let remaining = after["errors"].as_u64().unwrap();

    let mut added_invariants = vec![];
    let mut changed_invariants = vec![];
    for rule in &b.invariants {
        match a.invariants.iter().find(|old| old.id == rule.id) {
            None => added_invariants.push(rule),
            Some(old) if old.expr != rule.expr || old.label != rule.label => {
                changed_invariants.push(rule)
            }
            _ => (),
        }
    }
    let removed_invariants: Vec<_> = a
        .invariants
        .iter()
        .filter(|old| !b.invariants.iter().any(|rule| rule.id == old.id))
        .collect();
    let mut promises = |rules: Vec<&Rule>, action| {
        summarize(
            &mut summary,
            &mut english,
            "守る約束",
            action,
            rules.iter().map(|rule| rule.label.as_str()),
        );
        rules.iter().map(|rule| rule.id.clone()).collect::<Vec<_>>()
    };
    let added_invariants = promises(added_invariants, "追加");
    let removed_invariants = promises(removed_invariants, "削除");
    let changed_invariants = promises(changed_invariants, "変更");
    // Label edits belong in the preview, but do not change the requirements.
    let invariants_changed = rules_changed(&a.invariants, &b.invariants);
    let reachables_changed = rules_changed(&a.reachables, &b.reachables);
    // Changed requirements or a truncated search cannot establish a fix.
    let resolved = if invariants_changed || reachables_changed || after["status"] == "incomplete" {
        0
    } else {
        before["errors"].as_u64().unwrap().saturating_sub(remaining)
    };
    if reachables_changed {
        english.push("Reachability goals change. Review the new requirements.".into());
        summary.push("到達したい目標が変わります（前提の変更に注意）".to_owned());
    }
    if after["status"] == "incomplete" {
        english.push("The search stopped early. The fix is unconfirmed.".into());
        summary.push("探索が途中のため、解消したかは未確認です".to_owned());
    } else if resolved > 0 {
        english.push(format!("Errors resolved: {resolved}"));
        summary.push(format!("赤い抜け道 {resolved} 件が解消します"));
    }

    for (model, ids, action) in [
        (b, &added_states, "追加"),
        (a, &removed_states, "削除"),
        (b, &changed_states, "変更"),
    ] {
        summarize(
            &mut summary,
            &mut english,
            "状態",
            action,
            ids.iter().map(|id| model.state_label(id)),
        );
    }

    let mut added_vars = vec![];
    let mut removed_vars = vec![];
    let mut changed_vars = vec![];
    for v in &b.vars {
        let Some(old) = a.vars.iter().find(|o| o.id == v.id) else {
            added_vars.push(&v.id);
            continue;
        };
        let mut fields = vec![];
        let mut fields_en = vec![];
        if old.kind != v.kind {
            fields.push("型");
            fields_en.push("type");
        }
        if old.init != v.init {
            fields.push("初期値");
            fields_en.push("initial value");
        }
        if (old.min, old.max) != (v.min, v.max) {
            fields.push("範囲");
            fields_en.push("range");
        }
        if !fields.is_empty() || old.label != v.label {
            changed_vars.push(&v.id);
            if changed_vars.len() == 1 {
                if old.label != v.label {
                    english.push(format!("Rename variable “{}” to “{}”", old.label, v.label));
                    summary.push(format!(
                        "変数「{}」の名前を「{}」に変更します",
                        old.label, v.label
                    ));
                }
                if !fields.is_empty() {
                    english.push(format!(
                        "Change the {} for “{}”",
                        fields_en.join(" and "),
                        v.label
                    ));
                    summary.push(format!(
                        "変数「{}」の{}が変わります",
                        v.label,
                        fields.join("と")
                    ));
                }
            }
        }
    }
    for v in &a.vars {
        if !b.vars.iter().any(|o| o.id == v.id) {
            removed_vars.push(&v.id);
        }
    }

    for (model, ids, action) in [(b, &added_vars, "追加"), (a, &removed_vars, "削除")] {
        summarize(
            &mut summary,
            &mut english,
            "変数",
            action,
            ids.iter().map(|id| model.variable(id).label.as_str()),
        );
    }
    if changed_vars.len() > 1 {
        english.push(format!(
            "Other variables changed: {}",
            changed_vars.len() - 1
        ));
        summary.push(format!(
            "ほか{}件の変数も変わります",
            changed_vars.len() - 1
        ));
    }

    let mut examples: Vec<(String, String, usize)> = vec![];
    let mut other_changes = 0;
    for (j, t) in b.transitions.iter().enumerate() {
        let Some(i) = pairs[j] else {
            added.push(edge(t, j));
            continue;
        };
        let s = &a.transitions[i];
        let mut changes = vec![];
        let mut changes_en = vec![];
        if s.from != t.from {
            changes_en.push(format!(
                "origin from “{}” to “{}”",
                a.state_label(&s.from),
                b.state_label(&t.from)
            ));
            changes.push(format!(
                "出発元が「{}」から「{}」に",
                a.state_label(&s.from),
                b.state_label(&t.from)
            ))
        }
        if s.to != t.to {
            changes_en.push(format!(
                "destination from “{}” to “{}”",
                a.state_label(&s.to),
                b.state_label(&t.to)
            ));
            changes.push(format!(
                "行き先が「{}」から「{}」に",
                a.state_label(&s.to),
                b.state_label(&t.to)
            ))
        }
        if s.guard != t.guard {
            changes_en.push("guard".into());
            changes.push("実行条件が".into())
        }
        if s.effects != t.effects {
            changes_en.push("variable updates".into());
            changes.push("操作後の値が".into())
        }
        if s.label != t.label {
            changes_en.push("label".into());
            changes.push("名前が".into())
        }
        if changes.is_empty() {
            continue;
        }
        let line = format!(
            "操作「{}」の{}変わります",
            t.label,
            changes.join("変わり、")
        );
        if let Some((_, _, count)) = examples.iter_mut().find(|(text, _, _)| *text == line) {
            *count += 1;
        } else if examples.len() < 2 {
            examples.push((
                line,
                format!("Change “{}” — {}", t.label, changes_en.join(", ")),
                1,
            ));
        } else {
            other_changes += 1;
        }
        changed.push(
            json!({"event":t.event,"label":t.label,"before_index":i,"after_index":j,
            "before_from":s.from,"after_from":t.from,"before_to":s.to,"after_to":t.to,
            "guard_changed":s.guard!=t.guard,"effects_changed":s.effects!=t.effects}),
        );
    }
    for (mut line, mut en, count) in examples {
        if count > 1 {
            en.push_str(&format!(" ({count} transitions)"));
            line.push_str(&format!("（{count}か所）"));
        }
        english.push(en);
        summary.push(line);
    }
    let removed: Vec<_> = a
        .transitions
        .iter()
        .enumerate()
        .filter(|(i, _)| !used[*i])
        .map(|(i, t)| edge(t, i))
        .collect();
    for (edges, action) in [(&added, "追加"), (&removed, "削除")] {
        summarize(
            &mut summary,
            &mut english,
            "操作",
            action,
            edges.iter().filter_map(|edge| edge["label"].as_str()),
        );
    }
    if other_changes > 0 {
        english.push(format!("Other actions changed: {other_changes}"));
        summary.push(format!("ほか{other_changes}件の操作も変わります"));
    }
    if summary.is_empty() {
        english.push("No changes to states or actions".into());
        summary.push("図の状態と操作に変更はありません".into())
    }
    json!({"added_states":added_states,"removed_states":removed_states,"changed_states":changed_states,
        "added_vars":added_vars,"removed_vars":removed_vars,"changed_vars":changed_vars,
        "added_invariants":added_invariants,"removed_invariants":removed_invariants,"changed_invariants":changed_invariants,
        "invariants_changed":invariants_changed,"reachables_changed":reachables_changed,
        "added_transitions":added,"removed_transitions":removed,"changed_transitions":changed,
        "resolved_errors":resolved,"remaining_errors":remaining,"summary_ja":summary,"summary_en":english})
}

fn evaluate_set(
    source: &str,
    input: Option<(&str, &Value)>,
    limits: &Value,
) -> Result<Value, Value> {
    for (key, max) in API_LIMITS {
        if limits
            .get(key)
            .is_some_and(|v| v.as_u64().is_none_or(|n| n > max))
        {
            return Err(config(&format!(
                "{key} は 0〜{max} の整数で指定してください"
            )));
        }
    }
    if limits.get("strict").is_some_and(|v| !v.is_boolean()) || source.len() > SOURCE_LIMIT {
        return Err(config("strict は真偽値、設計は 256 KiB までです"));
    }
    let auto = input.is_none();
    let mut proposals = vec![];
    let question = if let Some((question, options)) = input {
        if !valid(question, 300)
            || !options
                .as_array()
                .is_some_and(|a| (1..=4).contains(&a.len()))
        {
            return Err(config(
                "質問は300文字以内、選択肢は1〜4案で指定してください",
            ));
        }
        let mut ids = HashSet::new();
        for v in options.as_array().unwrap() {
            let p: Proposal = serde_json::from_value(v.clone())
                .map_err(|_| config("各案の id、title、source と項目の型を確認してください"))?;
            if !p.valid() || !ids.insert(p.id.clone()) {
                return Err(config(
                    "案のIDが重複しているか、文字数・件数・設計の上限（256 KiB）を超えています",
                ));
            }
            proposals.push(p);
        }
        question
    } else {
        "抜け道をどう直しますか？"
    };
    let base = parse(source).map_err(syntax)?;
    let before = measured(&base, limits);
    if auto {
        proposals = repairs(&base, &before);
    }
    let mut options = Vec::new();
    let mut models = Vec::new();
    for mut p in proposals {
        let m = match parse(&p.source) {
            Ok(m) => m,
            Err(_) if auto => continue,
            Err(e) => return Err(syntax(e)),
        };
        let check = measured(&m, limits);
        if auto
            && (check["status"] == "incomplete"
                || check["errors"].as_u64() >= before["errors"].as_u64())
        {
            continue;
        }
        let default_label = p.label.trim().is_empty();
        if default_label {
            p.label = format!("案 {}", (b'A' + options.len() as u8) as char)
        }
        let mut v = json!(p);
        if default_label {
            v["label_en"] = json!(format!("Option {}", (b'A' + options.len() as u8) as char));
        }
        v["diff"] = compare(&base, &m, &before, &check);
        v["check"] = check;
        options.push(v);
        models.push(m);
    }
    // Only surviving proposals participate. Reuse their check results for all
    // directions, including when search limits made a check incomplete.
    if options.len() > 1 {
        for (i, candidate) in models.iter().enumerate() {
            let mut comparisons = serde_json::Map::new();
            for (j, other) in models.iter().enumerate() {
                if i != j {
                    comparisons.insert(
                        options[j]["id"].as_str().unwrap().to_owned(),
                        compare(other, candidate, &options[j]["check"], &options[i]["check"]),
                    );
                }
            }
            options[i]["vs_options"] = Value::Object(comparisons);
        }
    }
    if auto {
        if let Some(best) = options
            .iter_mut()
            .filter(|v| v["check"]["errors"] == 0)
            .min_by_key(|v| (v["check"]["warnings"].as_u64(), v["id"] != "restore"))
        {
            best["recommended"] = json!(true);
        }
    }
    let mut result = response(json!({"question":question,"base_source":source,"auto":auto}));
    result["data"]["options"] = Value::Array(options);
    Ok(result)
}

fn repairs(base: &SpecIr, before: &Value) -> Vec<Proposal> {
    let Some(i) = before["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "E101")
        .find_map(|d| d["trace"].as_array()?.last()?["transition"].as_u64())
    else {
        return vec![];
    };
    let mut m = base.clone();
    let t = &mut m.transitions[i as usize];
    let label: String = t.label.chars().take(60).collect();
    t.to = m.initial.clone();
    t.effects = m
        .vars
        .iter()
        .map(|v| Effect {
            var: v.id.clone(),
            expr: match v.init {
                Scalar::Int(int) => Expr::Int { int },
                Scalar::Bool(b) => Expr::Bool { bool: b },
            },
        })
        .collect();
    let restore = Proposal {
        id: "restore".into(),
        title: format!("「{label}」で最初の状態に戻す"),
        reason: "操作を残し、最初からやり直せるようにします。".into(),
        pros: vec![format!(
            "「{}」から再開できます",
            m.state_label(&m.initial)
                .chars()
                .take(60)
                .collect::<String>()
        )],
        cons: vec!["それまでの値もすべて初期値に戻ります".into()],
        source: to_source(&m),
        ..Default::default()
    };
    m.transitions.remove(i as usize);
    let remove = Proposal {
        id: "remove".into(),
        title: format!("「{label}」を外す"),
        reason: "約束を破る直前の操作を取り除きます。".into(),
        pros: vec!["操作の流れがシンプルになります".into()],
        cons: vec!["この経路からは先に進めなくなります".into()],
        source: to_source(&m),
        ..Default::default()
    };
    vec![remove, restore]
        .into_iter()
        .filter(Proposal::valid)
        .collect()
}

pub fn suggest(source: &str, limits: &Value) -> Value {
    evaluate_set(source, None, limits).unwrap_or_else(|e| e)
}
pub fn evaluate_options(source: &str, question: &str, options: &Value, limits: &Value) -> Value {
    evaluate_set(source, Some((question, options)), limits).unwrap_or_else(|e| e)
}
pub fn options_request(action: &str, q: &Value) -> Value {
    let Some(source) = q.get("base_source").unwrap_or(&q["source"]).as_str() else {
        return config("source が必要です");
    };
    if action == "suggest" {
        suggest(source, q)
    } else {
        evaluate_options(
            source,
            q["question"].as_str().unwrap_or(""),
            &q["options"],
            q,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_diff_preserves_user_labels() {
        let base = parse(
            r#"model m "Test" states { a "Start", b "Done" } initial a on go "Go" from a -> b"#,
        )
        .unwrap();
        let mut candidate = base.clone();
        candidate.transitions[0].to = "a".into();
        let d = diff(&base, &candidate);
        assert_eq!(
            d["summary_en"],
            json!(["Change “Go” — destination from “Done” to “Start”"])
        );
        assert_eq!(
            d["summary_ja"],
            json!(["操作「Go」の行き先が「Done」から「Start」に変わります"])
        );
    }

    #[test]
    fn details_change_only_the_annotated_states() {
        let base = parse(LOGIN).unwrap();
        let mut candidate = base.clone();
        candidate.states[0].note = Some("説明".into());
        candidate.states[1].files.push("login.rs".into());
        let d = diff(&base, &candidate);
        assert_eq!(d["changed_states"], json!(["logged_out", "logged_in"]));
        assert_eq!(d["changed_transitions"], json!([]));
        assert_eq!(d["invariants_changed"], false);
    }

    #[test]
    fn summary_uses_the_first_two_distinct_labels_in_order() {
        let mut summary = vec![];
        let mut english = vec![];
        summarize(
            &mut summary,
            &mut english,
            "状態",
            "追加",
            ["A", "B", "C"].into_iter(),
        );
        summarize(
            &mut summary,
            &mut english,
            "操作",
            "削除",
            ["A", "A", "B", "C"].into_iter(),
        );
        assert_eq!(
            summary,
            [
                "状態「A」、「B」ほか1件を追加します",
                "操作「A」、「B」ほか2件を削除します",
            ]
        );
    }

    #[test]
    fn repeated_transition_changes_share_one_summary_but_keep_every_edge() {
        let a = parse(LOGIN).unwrap();
        let mut b = a.clone();
        for (t, label) in b
            .transitions
            .iter_mut()
            .zip(["入力", "入力", "失敗", "終了", "入力"])
        {
            t.label = label.into();
        }
        let d = diff(&a, &b);
        assert_eq!(d["changed_transitions"].as_array().unwrap().len(), 5);
        assert_eq!(
            d["summary_ja"],
            json!([
                "操作「入力」の名前が変わります（3か所）",
                "操作「失敗」の名前が変わります",
                "ほか1件の操作も変わります"
            ])
        );
    }

    #[test]
    fn invariant_labels_do_not_hide_a_fix_but_changed_expressions_do() {
        let buggy = parse(BUGGY).unwrap();
        let mut fixed = parse(LOGIN).unwrap();
        fixed.invariants[0].label = "失敗上限でログインを禁止".into();
        let renamed = diff(&buggy, &fixed);
        assert_eq!(
            renamed["changed_invariants"],
            json!([fixed.invariants[0].id])
        );
        assert_eq!(renamed["invariants_changed"], false);
        assert_eq!(renamed["resolved_errors"], 1);

        fixed.invariants[0].expr = fixed.invariants[1].expr.clone();
        let changed = diff(&buggy, &fixed);
        assert_eq!(changed["invariants_changed"], true);
        assert_eq!(changed["resolved_errors"], 0);
    }

    #[test]
    fn diff_matches_branches_even_when_reordered() {
        let a = parse(BUGGY).unwrap();
        let mut b = a.clone();
        b.transitions[1].event = b.transitions[0].event.clone();
        let mut c = b.clone();
        c.transitions.swap(0, 1);
        c.transitions[0].guard = None;
        c.transitions[0].from = "locked".into();
        c.transitions[0].effects.clear();
        let d = diff(&b, &c);
        assert_eq!(d["changed_transitions"].as_array().unwrap().len(), 1);
        let t = &d["changed_transitions"][0];
        assert_eq!(t["before_index"], 1);
        assert_eq!(t["after_index"], 0);
        assert_eq!(t["after_from"], "locked");
        assert_eq!(t["guard_changed"], true);
        assert_eq!(t["effects_changed"], true);
        let more = parse(LOGIN).unwrap();
        assert_eq!(
            diff(&more, &a)["added_transitions"][0]["event"],
            "reset_password"
        );
    }
    #[test]
    fn comparisons_are_from_every_other_option_to_the_selected_one() {
        let first = r#"model sample "手続き"
states { start "受付", review "審査中" }
initial start
terminal review
var attempts: int(0..2) = 0 "試行回数"
var pending: bool = false "保留"
on submit "送信" from start -> review
on retry "再試行" from start -> start
invariant limit_rule "二回まで": attempts <= 2
invariant pending_rule "保留しない": !pending"#;
        let second = r#"model sample "手続き"
states { start "受付", done "完了" }
initial start
terminal done
var attempts: int(0..3) = 0 "試行回数"
var consent: bool = true "同意済み"
on cancel "取消" from start -> start
on submit "送信" from start -> done
invariant limit_rule "一回まで": attempts <= 1
invariant consent_rule "同意が必要": consent"#;
        let input = json!([
            {"id":"alpha","title":"審査する","source":first},
            {"id":"beta","title":"即時","source":second},
            {"id":"gamma","title":"別案","source":first}
        ]);
        let result = evaluate_options(LOGIN, "どの手続き？", &input, &json!({}));
        assert_eq!(result["ok"], true, "{result}");
        let options = result["data"]["options"].as_array().unwrap();
        for option in options {
            let pairs = option["vs_options"].as_object().unwrap();
            assert_eq!(pairs.len(), 2);
            assert!(!pairs.contains_key(option["id"].as_str().unwrap()));
        }
        let d = &options[1]["vs_options"]["alpha"];
        assert_eq!(d, &options[1]["vs_options"]["gamma"]);
        assert_eq!(d, &diff(&parse(first).unwrap(), &parse(second).unwrap()));
        assert_eq!(d["added_states"], json!(["done"]));
        assert_eq!(d["removed_states"], json!(["review"]));
        assert_eq!(d["added_transitions"][0]["index"], 0);
        assert_eq!(d["removed_transitions"][0]["index"], 1);
        assert_eq!(d["changed_transitions"][0]["after_index"], 1);
        assert_eq!(d["added_invariants"], json!(["consent_rule"]));
        assert_eq!(d["removed_invariants"], json!(["pending_rule"]));
        assert_eq!(d["changed_invariants"], json!(["limit_rule"]));
        assert_eq!(d["added_vars"], json!(["consent"]));
        assert_eq!(d["removed_vars"], json!(["pending"]));
        assert_eq!(d["changed_vars"], json!(["attempts"]));
        let summary = d["summary_ja"].to_string();
        for label in [
            "審査中",
            "完了",
            "送信",
            "再試行",
            "取消",
            "同意が必要",
            "一回まで",
            "試行回数",
        ] {
            assert!(summary.contains(label));
        }
        assert!(!summary.chars().any(|c| c.is_ascii_alphabetic()));
        assert_eq!(
            options[0]["vs_options"]["beta"]["added_states"],
            d["removed_states"]
        );
        assert_eq!(
            options[0]["vs_options"]["beta"]["removed_invariants"],
            d["added_invariants"]
        );
        assert_eq!(
            options[0]["vs_options"]["gamma"]["changed_transitions"],
            json!([])
        );
    }

    #[test]
    fn suggestions_require_real_improvement() {
        let r = suggest(BUGGY, &json!({}));
        let opts = r["data"]["options"].as_array().unwrap();
        assert_eq!(opts.len(), 2);
        for p in opts {
            assert_eq!(p["check"]["errors"], 0);
            assert_eq!(p["diff"]["resolved_errors"], 1);
            assert_eq!(
                p["check"]["ir"],
                json!(parse(p["source"].as_str().unwrap()).unwrap())
            );
        }
        assert_eq!(
            opts[0]["diff"]["removed_transitions"][0]["event"],
            "reset_password"
        );
        assert_eq!(
            opts[1]["vs_options"]["remove"]["added_transitions"][0]["event"],
            "reset_password"
        );
        assert_eq!(opts[1]["recommended"], true);
        assert_eq!(
            opts[1]["diff"]["changed_transitions"][0]["after_to"],
            "logged_out"
        );
        assert_eq!(suggest(LOGIN, &json!({}))["data"]["options"], json!([]));
        assert_eq!(
            suggest(
                &format!("{BUGGY}\non other \"別経路\" from locked -> logged_in"),
                &json!({})
            )["data"]["options"],
            json!([])
        );
    }
    #[test]
    fn removing_the_promise_is_not_a_fix() {
        let a = parse(BUGGY).unwrap();
        let mut b = a.clone();
        b.invariants.remove(0);
        let d = diff(&a, &b);
        assert_eq!(d["invariants_changed"], true);
        assert_eq!(d["reachables_changed"], false);
        assert_eq!(d["resolved_errors"], 0);
        assert_eq!(d["remaining_errors"], 0);
        assert!(d["summary_ja"][0].as_str().unwrap().contains("約束"));
    }
    #[test]
    fn removing_or_relaxing_an_unreachable_goal_is_not_a_fix() {
        let goal = |limit| {
            parse(&format!(
                "{LOGIN}\nreachable extra \"失敗回数\": fail_count > {limit}"
            ))
            .unwrap()
        };
        let original = goal(3);
        let report = measured(&original, &json!({}));
        assert_eq!(report["diagnostics"][0]["code"], "E103");
        let removed = parse(LOGIN).unwrap();
        let relaxed = goal(2);
        for candidate in [&removed, &relaxed] {
            let d = diff(&original, candidate);
            assert_eq!(d["invariants_changed"], false);
            assert_eq!(d["reachables_changed"], true);
            assert_eq!(d["remaining_errors"], 0);
            assert_eq!(d["resolved_errors"], 0);
            assert_eq!(
                d["summary_ja"],
                json!(["到達したい目標が変わります（前提の変更に注意）"])
            );
        }
        assert_eq!(diff(&removed, &relaxed)["reachables_changed"], true);
    }
    #[test]
    fn variable_only_edits_identify_the_changed_fields() {
        let with_var =
            |decl: &str| parse(&format!("{LOGIN}\nvar extra: {decl} \"残り回数\"")).unwrap();
        let original = with_var("int(0..3) = 1");
        let mut renamed = original.clone();
        renamed.vars.last_mut().unwrap().label = "残りの試行回数".into();
        let d = diff(&original, &renamed);
        assert_eq!(d["changed_vars"], json!(["extra"]));
        assert_eq!(
            d["summary_ja"],
            json!(["変数「残り回数」の名前を「残りの試行回数」に変更します"])
        );
        for (decl, field) in [
            ("int(0..3) = 2", "初期値"),
            ("int(1..3) = 1", "範囲"),
            ("int(0..4) = 1", "範囲"),
            ("bool = false", "型と初期値と範囲"),
        ] {
            let d = diff(&original, &with_var(decl));
            assert_eq!(d["added_vars"], json!([]));
            assert_eq!(d["removed_vars"], json!([]));
            assert_eq!(d["changed_vars"], json!(["extra"]));
            assert_eq!(
                d["summary_ja"],
                json!([format!("変数「残り回数」の{field}が変わります")])
            );
        }
        let base = parse(LOGIN).unwrap();
        let added = diff(&base, &original);
        assert_eq!(added["added_vars"], json!(["extra"]));
        assert_eq!(added["summary_ja"], json!(["変数「残り回数」を追加します"]));
        let removed = diff(&original, &base);
        assert_eq!(removed["removed_vars"], json!(["extra"]));
        assert_eq!(
            removed["summary_ja"],
            json!(["変数「残り回数」を削除します"])
        );
    }
    #[test]
    fn reordering_goals_and_variables_does_not_change_the_diff() {
        let a = parse(&format!("{LOGIN}\nvar flag: bool = false \"確認済み\"")).unwrap();
        let mut b = a.clone();
        b.reachables.reverse();
        b.vars.reverse();
        let reordered = parse(&to_source(&b)).unwrap();
        assert_eq!(diff(&a, &reordered), diff(&a, &a));
    }
    #[test]
    fn evaluate_rechecks_and_rejects_bad_inputs() {
        let p = json!({"id":"x","title":"候補","source":BUGGY,"check":{"ok":true},"diff":{"remaining_errors":0}});
        let run = |xs: Value, q: Value| evaluate_options(LOGIN, "選択", &xs, &q);
        let r = run(json!([p]), json!({}));
        assert!(r["data"]["options"][0].get("vs_options").is_none());
        assert_eq!(r["data"]["options"][0]["check"]["ok"], false);
        assert_eq!(r["data"]["options"][0]["diff"]["remaining_errors"], 1);
        assert_eq!(
            run(json!([p]), json!({"max_depth":1}))["data"]["options"][0]["check"]["status"],
            "incomplete"
        );
        for xs in [
            json!([]),
            json!([p, p]),
            json!([p, p, p, p, p]),
            json!([{"id":"x","title":"長".repeat(201),"source":LOGIN}]),
            json!([{"id":"x","title":"案","source":"x".repeat(SOURCE_LIMIT+1)}]),
        ] {
            assert_eq!(run(xs, json!({}))["diagnostics"][0]["code"], "CONFIG");
        }
        for q in [json!({"max_depth":10001}), json!({"max_states":500001})] {
            assert_eq!(run(json!([p]), q)["diagnostics"][0]["code"], "CONFIG")
        }
        assert_eq!(
            run(
                json!([p,{"id":"y","title":"壊れた案","source":"bad"}]),
                json!({})
            )["diagnostics"][0]["code"],
            "E001"
        );
    }
}
