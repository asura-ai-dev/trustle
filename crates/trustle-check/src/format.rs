use super::*;
use serde::Deserialize;

pub const API_LIMITS: [(&str, u64); 2] = [("max_states", 500_000), ("max_depth", 10_000)];
pub const SOURCE_LIMIT: usize = 256 * 1024;

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Fields {
    Transition {
        transition: usize,
        guard: String,
        effects: Vec<(String, String)>,
    },
    Invariant {
        invariant: usize,
        expr: String,
    },
}

fn apply_fields(m: &mut SpecIr, fields: Fields) -> Result<(), Value> {
    let field = |name: &str, english: &str, text: &str, kind| {
        parse_expression(m, text, kind).map_err(|mut e| {
            e.message = format!("{}の式を確認してください。{}", name, e.message);
            e.message_en = format!("Check the expression for {english}. {}", e.message_en);
            syntax(e)
        })
    };
    match fields {
        Fields::Transition {
            transition,
            guard,
            effects,
        } => {
            let guard = if guard.trim().is_empty() {
                None
            } else {
                Some(field("発動条件", "the guard", &guard, Kind::Bool)?)
            };
            let mut updates = Vec::new();
            for (var, text) in effects {
                let Some(v) = m.vars.iter().find(|v| v.id == var) else {
                    return Err(config("更新する変数がありません"));
                };
                let expr = field(&v.label, &v.label, &text, v.kind)?;
                updates.push(Effect { var, expr });
            }
            let t = m
                .transitions
                .get_mut(transition)
                .ok_or_else(|| config("操作がありません"))?;
            t.guard = guard;
            t.effects = updates;
        }
        Fields::Invariant { invariant, expr } => {
            let expr = field("守る約束", "the invariant", &expr, Kind::Bool)?;
            m.invariants
                .get_mut(invariant)
                .ok_or_else(|| config("約束がありません"))?
                .expr = expr;
        }
    }
    Ok(())
}

// Spans describe the old file. Everything else must survive the round trip,
// including IDs that could otherwise be interpreted as multiple tokens.
fn without_spans(m: &SpecIr) -> Value {
    let mut value = json!(m);
    for key in ["states", "vars", "transitions", "invariants", "reachables"] {
        for item in value[key].as_array_mut().unwrap() {
            item.as_object_mut().unwrap().remove("span");
        }
    }
    value
}

pub fn format_design(q: &Value) -> Value {
    for (key, max) in API_LIMITS {
        if q.get(key)
            .is_some_and(|v| v.as_u64().is_none_or(|n| n > max))
        {
            return config(&format!("{key} は 0〜{max} の整数で指定してください"));
        }
    }
    if serde_json::to_vec(&q["ir"]).unwrap().len() > SOURCE_LIMIT {
        return config("設計は 256 KiB までです");
    }
    let Ok(mut m) = serde_json::from_value::<SpecIr>(q["ir"].clone()) else {
        return config("ir の形式が不正です");
    };
    if m.schema_version != 1
        || m.vars.iter().any(|v| match v.kind {
            Kind::Int => v.min.is_none() || v.max.is_none(),
            Kind::Bool => v.min.is_some() || v.max.is_some(),
        })
    {
        return config("ir のバージョンまたは変数の範囲が不正です");
    }
    if let Some(fields) = q.get("expressions") {
        let Ok(fields) = serde_json::from_value(fields.clone()) else {
            return config("式の指定が不正です");
        };
        if let Err(r) = apply_fields(&mut m, fields) {
            return r;
        }
    }
    let source = to_source(&m);
    if source.len() > SOURCE_LIMIT {
        return config("設計は 256 KiB までです");
    }
    let parsed = match parse(&source) {
        Ok(model) => model,
        Err(e) => return syntax(e),
    };
    if without_spans(&m) != without_spans(&parsed) {
        let mut r = error(
            "E001",
            "識別子または式が不正です",
            "ID と式の構造を確認してください",
        );
        r["diagnostics"][0]["summary_en"] = json!("Invalid identifier or expression structure");
        return r;
    }
    let mut r = evaluate(&parsed, "check", q);
    if r["data"]["ir"].is_object() {
        r["data"]["source"] = json!(source);
    }
    r
}
