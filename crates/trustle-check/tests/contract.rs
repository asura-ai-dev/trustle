use trustle_check::*;
use trustle_core::parse;
#[test]
fn all_cases() {
    let r = selftest(None);
    assert_eq!(r["data"]["passed"], 14, "{r}");
    assert_eq!(r["ok"], true, "{r}");
}
#[test]
fn shortest_and_limits() {
    let m = parse(BUGGY).unwrap();
    let r = check(&m, LIMIT, DEPTH, false);
    let trace = r["diagnostics"][0]["trace"].as_array().unwrap();
    let events = trace
        .iter()
        .skip(1)
        .map(|v| v["event"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        [
            "password_ng",
            "password_ng",
            "password_ng_lock",
            "reset_password"
        ]
    );
    let sim = simulate(&m, &events);
    for (i, s) in trace.iter().enumerate() {
        assert_eq!(s["vars"], sim["data"]["steps"][i]["vars"])
    }
    for (n, d) in [(0, 1), (1, 1000), (1000, 3)] {
        let r = check(&m, n, d, false);
        assert_eq!(r["status"], "incomplete");
        assert_eq!(r["ok"], false);
        assert!(r["diagnostics"].as_array().unwrap().is_empty())
    }
}
#[test]
fn simultaneous_and_bool() {
    let m = parse(
        r#"model x "例" states { a "開始" } initial a
 var b: bool = false "完了" var x: int(-1..1) = -1 "値"
 on go "更新" from a when !b -> a do x = x + 1; b = x == -1
 invariant once "一回": b => x == 0"#,
    )
    .unwrap();
    assert_eq!(check(&m, 2, 1, false)["status"], "warning");
    assert_eq!(check(&m, 2, 1, true)["ok"], false);
    assert_eq!(
        simulate(&m, &["go".into()])["data"]["steps"][1]["vars"]["b"],
        true
    );
}

#[test]
fn replay_ambiguous_branch() {
    let m = parse(
        r#"model switch "電源" states { off "切", on "入" } initial off
 on toggle "待機" from off -> off
 on toggle "起動" from off -> on
 invariant safe "起動しない": state == off"#,
    )
    .unwrap();
    let r = check(&m, LIMIT, DEPTH, false);
    let e = r["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "E101")
        .unwrap();
    let event = format!("@{}", e["trace"][1]["transition"]);
    let sim = simulate(&m, &[event]);
    assert_eq!(sim["data"]["steps"][1]["state"], "on");
}

#[test]
fn incomplete_with_evidence_and_overflow() {
    let m = parse(&format!(
        "{LOGIN}\ninvariant start \"初期違反\": state != logged_out"
    ))
    .unwrap();
    let r = check(&m, 1, DEPTH, false);
    assert_eq!(r["status"], "incomplete");
    assert_eq!(r["diagnostics"][0]["code"], "E101");
    assert!(r["verified"].to_string().contains("違反"));
    assert!(r["not_verified"].to_string().contains("打ち切り"));
    let m = parse(&LOGIN.replace("do fail_count = 3", "do fail_count = fail_count + 2")).unwrap();
    let r = check(&m, LIMIT, DEPTH, false);
    assert_eq!(r["diagnostics"][0]["trace"][3]["rejected"], true);
    assert!(r["not_verified"]
        .to_string()
        .contains("範囲超過した遷移の先は未確認"));
    assert!(!r["verified"].to_string().contains("すべての到達状態"));
    let hint =
        check(&parse(BUGGY).unwrap(), LIMIT, DEPTH, false)["diagnostics"][0]["hint_for_ai"].clone();
    assert!(hint.as_str().unwrap().contains("fail_count=3"));
}

#[test]
fn terminal_spec_and_trivial_rules() {
    let example = trustle_core::SPEC
        .split("\n\n")
        .find(|p| p.starts_with("model login "))
        .unwrap();
    let m = parse(example).unwrap();
    assert_eq!(check(&m, LIMIT, DEPTH, true)["status"], "passed");
    assert_eq!(
        parse(&trustle_core::to_source(&m)).unwrap().states,
        m.states
    );
    assert!(parse(&format!("{example}\nterminal unknown")).is_err());
    assert!(parse(&format!("{example}\nterminal out")).is_err());
    for expr in [
        "1 + 2 == 3",
        "state == lock || state != lock",
        "n == n",
        "n < 2 || n >= 2",
        "true || n > 2",
        "false => n == 1",
    ] {
        let m = parse(&format!("{example}\ninvariant fake \"例\": {expr}")).unwrap();
        let r = check(&m, LIMIT, DEPTH, false);
        assert_eq!(r["diagnostics"][0]["code"], "E104", "{expr}");
        assert_eq!(r["ok"], false);
    }
}
