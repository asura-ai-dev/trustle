use super::*;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Position {
    pub state: String,
    pub vars: BTreeMap<String, Scalar>,
}
impl Position {
    pub fn new(m: &SpecIr) -> Self {
        Self {
            state: m.initial.clone(),
            vars: m.vars.iter().map(|v| (v.id.clone(), v.init)).collect(),
        }
    }
    // Types have already been checked. Use wide intermediates before testing bounds.
    fn eval(&self, e: &Expr) -> i128 {
        use Expr::*;
        use Op::Eq;
        match e {
            Int { int } => *int as i128,
            Bool { bool: b } => *b as i128,
            Var { var } => match self.vars[var] {
                Scalar::Bool(b) => b as i128,
                Scalar::Int(i) => i as i128,
            },
            State { .. } => unreachable!(),
            Unary { arg, .. } => (!self.test(arg)) as i128,
            Binary { op, left, right } => {
                if let State { state } = right.as_ref() {
                    return ((self.state == *state) == (*op == Eq)) as i128;
                }
                let a = self.eval(left);
                let b = self.eval(right);
                binary(*op, a, b)
            }
        }
    }
    pub fn test(&self, e: &Expr) -> bool {
        self.eval(e) != 0
    }
    pub fn enabled<'a, 'b>(
        &'b self,
        m: &'a SpecIr,
    ) -> impl Iterator<Item = (usize, &'a Transition)> + 'b
    where
        'a: 'b,
    {
        m.transitions
            .iter()
            .enumerate()
            .filter(|(_, t)| t.from == self.state && t.guard.as_ref().is_none_or(|g| self.test(g)))
    }
    pub fn apply(&self, m: &SpecIr, t: &Transition) -> Result<Self, Value> {
        let mut next = self.clone();
        next.state = t.to.clone();
        for a in &t.effects {
            let v = m.variable(&a.var);
            let n = self.eval(&a.expr);
            let x = if v.kind == Kind::Bool {
                Scalar::Bool(n != 0)
            } else {
                if !(v.min.unwrap() as i128..=v.max.unwrap() as i128).contains(&n) {
                    let mut d = diagnostic(
                        "E102",
                        &t.span,
                        format!("「{}」で{}が範囲外の{n}になります", t.label, v.label),
                        format!(
                            "“{}” would set {} to {n}, outside its allowed range.",
                            t.label, v.label
                        ),
                        &format!(
                            "{} の when で {} を制限するか変数の範囲を見直してください",
                            t.event, a.var
                        ),
                    );
                    d["var"] = json!(v.id);
                    d["attempted"] = json!(n.to_string());
                    return Err(d);
                }
                Scalar::Int(n as i64)
            };
            next.vars.insert(a.var.clone(), x);
        }
        Ok(next)
    }
    pub fn step(&self, m: &SpecIr, i: usize, idx: Option<usize>, interactive: bool) -> Value {
        let t = idx.map(|j| &m.transitions[j]);
        let mut step = json!({"step":i,"transition":idx,"event":t.map(|t|&t.event),"label":t.map(|t|&t.label),"state":self.state,"vars":self.vars});
        if interactive {
            step["enabled"] = Value::Array(
                self.enabled(m)
                    .map(|(j, t)| json!({"event":t.event,"label":t.label,"transition":j}))
                    .collect(),
            );
            step["violations"] = Value::Array(
                m.invariants
                    .iter()
                    .filter(|r| !self.test(&r.expr))
                    .map(|r| json!(r.label))
                    .collect(),
            );
        }
        step
    }
}

fn binary(op: Op, a: i128, b: i128) -> i128 {
    use Op::*;
    (match op {
        Add => return a + b,
        Sub => return a - b,
        Eq => a == b,
        Ne => a != b,
        Lt => a < b,
        Le => a <= b,
        Gt => a > b,
        Ge => a >= b,
        And => a != 0 && b != 0,
        Or => a != 0 || b != 0,
        Implies => a == 0 || b != 0,
        Not => unreachable!(),
    }) as i128
}

// Fold constants and structural identities only. A property holding in all
// reachable states is precisely what the search should establish.
pub(super) fn constant(e: &Expr) -> Option<i128> {
    use Expr::*;
    use Op::*;
    match e {
        Int { int } => Some(*int as i128),
        Bool { bool: b } => Some(*b as i128),
        State { .. } | Var { .. } => None,
        Unary { arg, .. } => Some((constant(arg)? == 0) as i128),
        Binary { op, left, right } => {
            if left == right {
                match op {
                    Eq | Le | Ge | Implies => return Some(1),
                    Sub | Ne | Lt | Gt => return Some(0),
                    _ => (),
                }
            }
            if opposite(left, right) {
                match op {
                    Or | Ne => return Some(1),
                    And | Eq => return Some(0),
                    _ => (),
                }
            }
            match (*op, constant(left), constant(right)) {
                (op, Some(a), Some(b)) => Some(binary(op, a, b)),
                (Or, Some(1), _) | (Or | Implies, _, Some(1)) | (Implies, Some(0), _) => Some(1),
                (And, Some(0), _) | (And, _, Some(0)) => Some(0),
                _ => None,
            }
        }
    }
}
fn opposite(a: &Expr, b: &Expr) -> bool {
    use Expr::*;
    use Op::*;
    match (a, b) {
        (Unary { arg, .. }, other) if arg.as_ref() == other => true,
        (other, Unary { arg, .. }) if arg.as_ref() == other => true,
        (
            Binary {
                op: x,
                left: l,
                right: r,
            },
            Binary {
                op: y,
                left: u,
                right: v,
            },
        ) if l == u && r == v => matches!(
            (x, y),
            (Eq, Ne) | (Ne, Eq) | (Le, Gt) | (Gt, Le) | (Lt, Ge) | (Ge, Lt)
        ),
        _ => false,
    }
}
