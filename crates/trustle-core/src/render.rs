use super::*;
use std::fmt::Write;

fn render(m: &SpecIr, e: &Expr, ja: bool) -> String {
    use Op::*;
    match e {
        Expr::Int { int } => int.to_string(),
        Expr::Bool { bool: b } => {
            if ja {
                if *b { "はい" } else { "いいえ" }.into()
            } else {
                b.to_string()
            }
        }
        Expr::State { state } => {
            if ja {
                format!("「{}」", m.state_label(state))
            } else {
                state.clone()
            }
        }
        Expr::Var { var } => {
            if !ja {
                var.clone()
            } else if var == "state" {
                "現在の状態".into()
            } else {
                m.variable(var).label.clone()
            }
        }
        Expr::Unary { arg, .. } => {
            if ja {
                format!("{}ではない", render(m, arg, true))
            } else {
                format!("!{}", render(m, arg, false))
            }
        }
        Expr::Binary { op, left, right } => {
            let a = render(m, left, ja);
            let b = render(m, right, ja);
            if !ja {
                return format!("({a} {} {b})", op.token());
            }
            match op {
                Add => format!("{a}に{b}を足した値"),
                Sub => format!("{a}から{b}を引いた値"),
                Eq => format!("{a}が{b}"),
                Ne => format!("{a}が{b}以外"),
                Lt => format!("{a}が{b}未満"),
                Le => format!("{a}が{b}以下"),
                Gt => format!("{a}が{b}より大きい"),
                Ge => format!("{a}が{b}以上"),
                And => format!("（{a}かつ{b}）"),
                Or => format!("（{a}または{b}）"),
                Implies => format!("{a}ならば、{b}"),
                Not => unreachable!(),
            }
        }
    }
}
pub fn explain(m: &SpecIr) -> Vec<String> {
    let mut lines = vec![format!(
        "最初は「{}」から始まります。",
        m.state_label(&m.initial)
    )];
    for s in m.states.iter().filter(|s| s.terminal) {
        write!(lines[0], "「{}」で終了します。", s.label).unwrap();
    }
    for v in &m.vars {
        let init = match v.init {
            Scalar::Bool(true) => "はい".into(),
            Scalar::Bool(false) => "いいえ".into(),
            Scalar::Int(n) => n.to_string(),
        };
        lines.push(format!("{}の初期値は{}です。", v.label, init));
    }
    for t in &m.transitions {
        let guard = t
            .guard
            .as_ref()
            .map(|e| format!("{}なら、", render(m, e, true)))
            .unwrap_or_default();
        let mut s = format!(
            "「{}」で{guard}「{}」を選ぶと「{}」になります。",
            m.state_label(&t.from),
            t.label,
            m.state_label(&t.to)
        );
        for a in &t.effects {
            write!(
                s,
                "{}を{}にします。",
                m.variable(&a.var).label,
                render(m, &a.expr, true)
            )
            .unwrap()
        }
        lines.push(s)
    }
    for (title, rules) in [
        ("守る約束", &m.invariants),
        ("到達したい状態", &m.reachables),
    ] {
        for r in rules {
            lines.push(format!(
                "{title}　{}（{}）",
                r.label,
                render(m, &r.expr, true)
            ))
        }
    }
    lines
}
fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}
pub fn to_source(m: &SpecIr) -> String {
    let mut s = format!(
        "model {} {}\nstates {{ {} }}\ninitial {}\n",
        m.id,
        quote(&m.title),
        m.states
            .iter()
            .map(|v| {
                let mut state = format!("{} {}", v.id, quote(&v.label));
                if let Some(note) = &v.note {
                    write!(state, " note {}", quote(note)).unwrap();
                }
                if !v.files.is_empty() {
                    write!(state, " files {}", serde_json::to_string(&v.files).unwrap()).unwrap();
                }
                state
            })
            .collect::<Vec<_>>()
            .join(", "),
        m.initial
    );
    for state in m.states.iter().filter(|s| s.terminal) {
        writeln!(s, "terminal {}", state.id).unwrap();
    }
    for v in &m.vars {
        let k = match v.kind {
            Kind::Bool => "bool".into(),
            Kind::Int => format!("int({}..{})", v.min.unwrap(), v.max.unwrap()),
        };
        writeln!(
            s,
            "var {}: {k} = {} {}",
            v.id,
            serde_json::to_string(&v.init).unwrap(),
            quote(&v.label)
        )
        .unwrap()
    }
    for t in &m.transitions {
        write!(s, "on {} {} from {}", t.event, quote(&t.label), t.from).unwrap();
        if let Some(g) = &t.guard {
            write!(s, " when {}", render(m, g, false)).unwrap()
        }
        write!(s, " -> {}", t.to).unwrap();
        for (i, a) in t.effects.iter().enumerate() {
            write!(
                s,
                "{}{} = {}",
                if i == 0 { " do " } else { "; " },
                a.var,
                render(m, &a.expr, false)
            )
            .unwrap()
        }
        s.push('\n')
    }
    for (keyword, rules) in [("invariant", &m.invariants), ("reachable", &m.reachables)] {
        for r in rules {
            writeln!(
                s,
                "{keyword} {} {}: {}",
                r.id,
                quote(&r.label),
                render(m, &r.expr, false)
            )
            .unwrap()
        }
    }
    s
}
#[test]
fn roundtrip() {
    for source in [
        include_str!("../../../examples/login-lock.trustle"),
        r#"model x "a\"b" states { a "開始" } initial a
 var b: bool = false "有効" var i: int(-3..1) = -2 "値"
 on go "進む" from a when !b && i != 0 -> a do b = true; i = i - 1
 invariant ok "条件": b || (i < 0 => state == a)"#,
    ] {
        let m = parse(source).unwrap();
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(m, serde_json::from_str(&json).unwrap());
        let s = to_source(&m);
        assert_eq!(s, to_source(&parse(&s).unwrap()));
    }
}
#[test]
fn typo() {
    let e = parse("model m \"例\" states { ready \"待機\" }\ninitial redy").unwrap_err();
    assert_eq!(e.span, Span { line: 2, col: 9 });
    assert!(e.hint_for_ai.contains("ready"));
}
