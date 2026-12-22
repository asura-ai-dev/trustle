use std::{collections::BTreeMap, fmt::Write};
use trustle_core::*;
pub type Files = BTreeMap<String, String>;
pub fn export(m: &SpecIr, target: &str) -> Option<Files> {
    match target {
        "lean" => Some(Files::from([("Model.lean".into(), lean(m))])),
        "rattle" => Some(rattle(m)),
        _ => None,
    }
}
fn lean_expr(e: &Expr) -> String {
    use Op::*;
    match e {
        Expr::Int { int } => format!("({int} : Int)"),
        Expr::Bool { bool: b } => b.to_string(),
        Expr::Var { var } if var == "state" => "s.loc".into(),
        Expr::Var { var } => format!("s.v_{var}"),
        Expr::State { state } => format!("State.s_{state}"),
        Expr::Unary { arg, .. } => format!("(!{})", lean_expr(arg)),
        Expr::Binary { op, left, right } => {
            let a = lean_expr(left);
            let b = lean_expr(right);
            match op {
                Implies => format!("((!{a}) || {b})"),
                Le | Lt | Gt | Ge => format!("(decide ({a} {} {b}))", op.token()),
                _ => format!("({a} {} {b})", op.token()),
            }
        }
    }
}
fn lean(m: &SpecIr) -> String {
    let mut out = String::from("inductive State where\n");
    for s in &m.states {
        writeln!(out, "  | s_{}", s.id).unwrap()
    }
    out.push_str("  deriving DecidableEq, BEq\n\nstructure Config where\n  loc : State\n");
    let mut init = format!("loc := State.s_{}", m.initial);
    let mut bounds = vec![];
    for v in &m.vars {
        let id = &v.id;
        let (ty, value) = match v.init {
            Scalar::Bool(b) => ("Bool", b.to_string()),
            Scalar::Int(n) => {
                bounds.push(format!(
                    "({} ≤ s.v_{id} ∧ s.v_{id} ≤ {})",
                    v.min.unwrap(),
                    v.max.unwrap()
                ));
                ("Int", n.to_string())
            }
        };
        writeln!(out, "  v_{id} : {ty}").unwrap();
        write!(init, ", v_{id} := {value}").unwrap()
    }
    if bounds.is_empty() {
        bounds.push("True".into())
    }
    writeln!(
        out,
        "\ndef initial : Config := {{ {init} }}\ndef bounded (s : Config) : Prop := {}\n",
        bounds.join(" ∧ ")
    )
    .unwrap();
    out.push_str("inductive Step : Config → Config → Prop where\n");
    for (i, t) in m.transitions.iter().enumerate() {
        let mut next = format!("{{ s with loc := State.s_{}", t.to);
        for e in &t.effects {
            write!(next, ", v_{} := {}", e.var, lean_expr(&e.expr)).unwrap()
        }
        next.push_str(" }");
        let guard = t.guard.as_ref().map(lean_expr).unwrap_or("true".into());
        writeln!(out,"  | t_{i}_{} (s : Config) (src : s.loc = State.s_{})\n      (guard : {guard} = true) (valid : bounded {next}) :\n      Step s {next}",t.event,t.from).unwrap()
    }
    out.push_str("\ninductive Reachable : Config → Prop where\n  | start : Reachable initial\n  | step {s t : Config} : Reachable s → Step s t → Reachable t\n");
    for r in &m.invariants {
        writeln!(
            out,
            "\ntheorem inv_{} (s : Config) (h : Reachable s) : {} = true := by\n  sorry",
            r.id,
            lean_expr(&r.expr)
        )
        .unwrap()
    }
    for r in &m.reachables {
        writeln!(
            out,
            "\ntheorem goal_{} : ∃ s : Config, Reachable s ∧ {} = true := by\n  sorry",
            r.id,
            lean_expr(&r.expr)
        )
        .unwrap()
    }
    out
}
fn state_num(m: &SpecIr, s: &str) -> usize {
    m.states.iter().position(|v| v.id == s).unwrap()
}
// Signed literals use only names present in both the contract prelude and specs.
fn signed(x: i64) -> String {
    if x < 0 {
        format!("((pos 0) -ℤ (pos {}))", x.unsigned_abs())
    } else {
        format!("(pos {x})")
    }
}

fn equality(m: &SpecIr, e: &Expr) -> &'static str {
    match e {
        Expr::Var { var } if var == "state" => "eqb",
        Expr::Var { var } if m.variable(var).kind == Kind::Int => "eqb_ℤ",
        Expr::Int { .. }
        | Expr::Binary {
            op: Op::Add | Op::Sub,
            ..
        } => "eqb_ℤ",
        _ => "beq",
    }
}

// An expression is always a value here, including comparisons nested inside
// equality or assignment. Only contract predicates lift Bool to a proposition.
fn antt(m: &SpecIr, e: &Expr) -> String {
    use Op::*;
    match e {
        Expr::Var { var } if var == "state" => "loc".into(),
        Expr::Var { var } => format!("v_{var}"),
        Expr::State { state } => state_num(m, state).to_string(),
        Expr::Int { int } => signed(*int),
        Expr::Bool { bool: b } => b.to_string(),
        Expr::Unary { arg, .. } => format!("(not {})", antt(m, arg)),
        Expr::Binary { op, left, right } => {
            let a = antt(m, left);
            let b = antt(m, right);
            match op {
                Eq => format!("({} {a} {b})", equality(m, left)),
                Ne => format!("(not ({} {a} {b}))", equality(m, left)),
                Lt => format!("(ltb_ℤ {a} {b})"),
                Le => format!("(leb_ℤ {a} {b})"),
                Gt => format!("(ltb_ℤ {b} {a})"),
                Ge => format!("(leb_ℤ {b} {a})"),
                Add => format!("({a} +ℤ {b})"),
                Sub => format!("({a} -ℤ {b})"),
                And => format!("({a} && {b})"),
                Or => format!("({a} || {b})"),
                Implies => format!("((not {a}) || {b})"),
                Not => unreachable!(),
            }
        }
    }
}

fn runtime(m: &SpecIr, e: &Expr) -> String {
    match e {
        Expr::Var { var } if var == "state" => "loc".into(),
        Expr::Var { var } if m.variable(var).kind == Kind::Int => format!("(v_{var} as i128)"),
        Expr::Var { var } => format!("v_{var}"),
        Expr::Int { int } => format!("({int}i128)"),
        Expr::Bool { bool: b } => b.to_string(),
        Expr::State { state } => state_num(m, state).to_string(),
        Expr::Unary { arg, .. } => format!("(!{})", runtime(m, arg)),
        Expr::Binary { op, left, right } => {
            let a = runtime(m, left);
            let b = runtime(m, right);
            if *op == Op::Implies {
                format!("((!{a}) || {b})")
            } else {
                format!("({a} {} {b})", op.token())
            }
        }
    }
}

fn rattle(m: &SpecIr) -> Files {
    let mut specs = String::from(
        "-- Automatic proofs in proofs/Lib.antt. Verify with Rattle before relying on these contracts.
from Prim.Native.Nat use ℕ
from native.Bool use eqb
from RattleIntegers.Integer use ℤ, pos, ◌+ℤ◌, ◌-ℤ◌, eqb_ℤ, leb_ℤ, ltb_ℤ
from std.Bool use Bool, true, false, beq, not, ◌&&◌, ◌||◌
from std.Path use ◌≡◌

",
    );
    let mut rt = String::from(
        "// Automatic proofs in proofs/Lib.antt. Verify with Rattle before relying on these contracts.
// Contracts see the mathematical models directly: u64 ↦ ℕ, i64 ↦ ℤ, bool ↦ Bool.
// Reachability goals are predicates only. A witness is still required.
",
    );
    for (i, s) in m.states.iter().enumerate() {
        writeln!(rt, "// {i} = {}", s.id).unwrap();
    }
    let mut args = vec![String::from("loc")];
    let mut types = vec!["ℕ"];
    let mut params = vec![String::from("loc: u64")];
    for v in &m.vars {
        let (ty, rty) = if v.kind == Kind::Bool {
            ("Bool", "bool")
        } else {
            ("ℤ", "i64")
        };
        types.push(ty);
        args.push(format!("v_{}", v.id));
        params.push(format!("v_{}: {rty}", v.id));
    }
    let names = args.join(" ");
    let sig = types.join(" → ");
    let results = args
        .iter()
        .map(|x| format!("result.{x}"))
        .collect::<Vec<_>>()
        .join(" ");
    writeln!(rt, "\n#[derive(Drop)]\npub struct Config {{").unwrap();
    for field in &params {
        writeln!(rt, "    pub {field},").unwrap();
    }
    rt.push_str("}\n");
    for (prefix, rules) in [("inv", &m.invariants), ("goal", &m.reachables)] {
        for r in rules {
            let name = format!("{prefix}_{}", r.id);
            writeln!(
                specs,
                "abbrev pub {name} : {sig} → Type 0\n{name} {names} = {} ≡ true\n",
                antt(m, &r.expr)
            )
            .unwrap();
        }
    }

    // Initialisation and transitions both return the entire configuration.
    for step in std::iter::once(None).chain(m.transitions.iter().enumerate().map(Some)) {
        let dest = if let Some((i, t)) = step {
            writeln!(
                rt,
                "\n#[total]\npub fn t_{i}_{}({}) -> Config\n    requires {{ loc ≡ {} }}",
                t.event,
                params.join(", "),
                state_num(m, &t.from)
            )
            .unwrap();
            for v in &m.vars {
                if let (Some(lo), Some(hi)) = (v.min, v.max) {
                    writeln!(
                        rt,
                        "    requires {{ {} ≤ℤ v_{} }}\n    requires {{ v_{} ≤ℤ {} }}",
                        signed(lo),
                        v.id,
                        v.id,
                        signed(hi)
                    )
                    .unwrap();
                }
            }
            if let Some(g) = &t.guard {
                writeln!(
                    specs,
                    "abbrev pub guard_{i} : {sig} → Bool\nguard_{i} {names} = {}\n",
                    antt(m, g)
                )
                .unwrap();
                writeln!(rt, "    requires {{ specs.guard_{i} {names} ≡ true }}").unwrap();
            }
            for r in &m.invariants {
                writeln!(rt, "    requires {{ specs.inv_{} {names} }}", r.id).unwrap();
            }
            state_num(m, &t.to)
        } else {
            writeln!(rt, "\n#[total]\npub fn initial() -> Config").unwrap();
            state_num(m, &m.initial)
        };
        writeln!(rt, "    ensures {{ result.loc ≡ {dest} }}").unwrap();
        let mut fields = vec![format!("loc: {dest}")];
        for (j, v) in m.vars.iter().enumerate() {
            let id = &v.id;
            let (expected, value) = if let Some((i, t)) = step {
                if let Some(effect) = t.effects.iter().find(|a| a.var == *id) {
                    let name = format!("next_{i}_{id}");
                    writeln!(
                        specs,
                        "abbrev pub {name} : {sig} → {}\n{name} {names} = {}\n",
                        types[j + 1],
                        antt(m, &effect.expr)
                    )
                    .unwrap();
                    let mut value = runtime(m, &effect.expr);
                    if v.kind == Kind::Int {
                        value.push_str(" as i64");
                    }
                    (format!("specs.{name} {names}"), value)
                } else {
                    (format!("v_{id}"), format!("v_{id}"))
                }
            } else {
                match v.init {
                    Scalar::Int(n) => (signed(n), n.to_string()),
                    Scalar::Bool(b) => (b.to_string(), b.to_string()),
                }
            };
            fields.push(format!("v_{id}: {value}"));
            writeln!(rt, "    ensures {{ result.v_{id} ≡ {expected} }}").unwrap();
            if let (Some(lo), Some(hi)) = (v.min, v.max) {
                writeln!(
                    rt,
                    "    ensures {{ {} ≤ℤ result.v_{id} }}\n    ensures {{ result.v_{id} ≤ℤ {} }}",
                    signed(lo),
                    signed(hi)
                )
                .unwrap();
            }
        }
        for r in &m.invariants {
            writeln!(rt, "    ensures {{ specs.inv_{} {results} }}", r.id).unwrap();
        }
        writeln!(rt, "{{\n    Config {{ {} }}\n}}", fields.join(", ")).unwrap();
    }
    Files::from([
        ("src/lib.rt".into(),rt),
        ("specs/Lib.antt".into(),specs),
        ("proofs/Lib.antt".into(), "-- Default automatic tactic for Trustle-generated obligations.\npub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic\n".into()),
        ("BUILD.bazel".into(),"load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\nrattle_library(name = \"trustle\", deps = [\"@rattle//library/std\"])\n".into())
    ])
}
#[test]
fn deterministic() {
    let m = parse(include_str!("../../../examples/login-lock-buggy.trustle")).unwrap();
    let l = lean(&m);
    assert_eq!(l, lean(&m));
    for token in [
        "inductive Step",
        "inductive Reachable",
        "inv_no_login_when_max_fail",
        "t_5_reset_password",
        "s.v_fail_count + (1 : Int)",
    ] {
        assert!(l.contains(token))
    }
    let r = rattle(&m);
    assert_eq!(r, rattle(&m));
    assert!(r["proofs/Lib.antt"]
        .contains("pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic"));
    assert!(r["BUILD.bazel"].contains("@rattle//"));
    assert!(r["specs/Lib.antt"].contains("inv_no_login_when_max_fail"));
    assert!(r["src/lib.rt"]
        .contains("ensures { specs.inv_locked_means_three_fails result.loc result.v_fail_count }"));
}

#[test]
fn typed_boolean_contracts_and_full_post_state() {
    let m = parse(
        r#"model demo "例" states { a "前", b "後" } initial a
        var f: bool = false "印" var n: int(-2..3) = -1 "値"
        on mark "付ける" from a when !f && n != 0 -> b do f = n >= -1
        invariant flag "印": f == (state == b)
        reachable goal "目標": n > -2 || f"#,
    )
    .unwrap();
    let out = rattle(&m);
    let spec = &out["specs/Lib.antt"];
    let rt = &out["src/lib.rt"];
    for token in [
        "from RattleIntegers.Integer",
        "(not v_f) && (not (eqb_ℤ v_n (pos 0)))",
        "(beq v_f (eqb loc 1)) ≡ true",
        "leb_ℤ",
        "ltb_ℤ",
    ] {
        assert!(spec.contains(token), "{spec}");
    }
    for token in [
        "specs.guard_0 loc v_f v_n ≡ true",
        "result.v_n ≡ v_n",
        "result.v_f ≡ specs.next_0_f loc v_f v_n",
        "specs.inv_flag result.loc result.v_f result.v_n",
        "result.loc ≡ 1",
    ] {
        assert!(rt.contains(token), "{rt}");
    }
}

#[test]
fn display_details_leave_formal_files_identical() {
    let plain = include_str!("../../../examples/login-lock.trustle");
    let annotated = plain.replace(
        "\"未ログイン\"",
        r#""未ログイン" note "開始" files ["login.rs"]"#,
    );
    let a = parse(plain).unwrap();
    let b = parse(&annotated).unwrap();
    assert_ne!(a.states, b.states);
    for target in ["rattle", "lean"] {
        assert_eq!(export(&a, target).unwrap(), export(&b, target).unwrap());
    }
}
