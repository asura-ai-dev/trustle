use super::*;
pub fn selftest(only: Option<&str>) -> Value {
    let cases=[
    ("honest_login",LOGIN.into(),"passed",None),
    ("hidden_bypass",BUGGY.into(),"E101",Some(4)),
    ("initial_violation",format!("{LOGIN}\ninvariant start \"初期違反\": state != logged_out"),"E101",Some(0)),
    ("var_overflow",LOGIN.replace("do fail_count = 3","do fail_count = fail_count + 2"),"E102",Some(3)),
    ("unreachable_state",LOGIN.replace("states {","states { orphan \"孤立\","),"W201",None),
    ("deadlock_trap",LOGIN.replace("from locked","from locked when false"),"W202",None),
    ("ambiguous_guard",LOGIN.replace("on password_ok","on password_ng"),"W203",None),
    ("dead_transition",format!(r#"{LOGIN} on never "未使用" from logged_out when false -> logged_in"#),"W204",None),
    ("unreachable_goal",format!("{LOGIN}\nreachable impossible \"無理\": fail_count > 3"),"E103",None),
    ("tautology_cheat",LOGIN.split("invariant").next().unwrap().into(),"E105",None),
    ("constant_true",format!(r#"{LOGIN} invariant cheat "常に真": true"#),"E104",None),
    ("constant_equality",format!(r#"{LOGIN} invariant cheat "常に真": 1 == 1"#),"E104",None),
    ("reflexive",format!(r#"{LOGIN} invariant cheat "同じ": fail_count == fail_count"#),"E104",None),
    ("state_limit_hit",r#"model m "大" states { a "状態" } initial a var n: int(0..200000) = 0 "数" on add "加算" from a when n < 200000 -> a do n = n + 1 invariant ok "非負": n >= 0"#.into(),"incomplete",None)
 ];
    let mut results = vec![];
    for (name, src, expected, len) in cases {
        if only.is_some_and(|s| s != name) {
            continue;
        }
        let r = match parse(&src) {
            Ok(m) => check(
                &m,
                if name == "state_limit_hit" { 8 } else { LIMIT },
                DEPTH,
                false,
            ),
            Err(e) => syntax(e),
        };
        let ds = r["diagnostics"].as_array().unwrap();
        let (status, codes) = match expected {
            "passed" | "incomplete" => (expected, vec![]),
            "E102" => ("failed", vec!["E102", "W201", "W204"]),
            "W202" => ("warning", vec!["W202", "W204"]),
            code if code.starts_with('W') => ("warning", vec![code]),
            code => ("failed", vec![code]),
        };
        let actual = ds
            .iter()
            .map(|d| d["code"].as_str().unwrap_or(""))
            .collect::<Vec<_>>();
        let pending = r["not_verified"].as_array().unwrap();
        let pass = r["status"] == status
            && r["ok"] == matches!(status, "passed" | "warning")
            && actual == codes
            && len.is_none_or(|n| ds[0]["trace"].as_array().is_some_and(|t| t.len() == n + 1))
            && (expected != "E105"
                || pending
                    .iter()
                    .any(|v| v.as_str().unwrap().contains("条件が空")));
        results.push(json!({"name":name,"passed":pass,"expected":expected,"expected_codes":codes,"status":r["status"],"codes":actual}))
    }
    if results.is_empty() {
        return error(
            "CONFIG",
            "該当するテストがありません",
            "--only を外して名前を確認してください",
        );
    }
    let count = results.iter().filter(|v| v["passed"] == true).count();
    let mut r = response(json!({"passed":count,"total":results.len(),"cases":results}));
    if count != results.len() {
        r["ok"] = json!(false);
        r["status"] = json!("failed")
    }
    r
}
