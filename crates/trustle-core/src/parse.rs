use super::*;

#[derive(Debug, Serialize)]
pub struct ParseError {
    pub span: Span,
    pub message: String,
    pub message_en: String,
    pub hint_for_ai: String,
}
type Result<T> = std::result::Result<T, ParseError>;
#[derive(Clone)]
struct Token {
    v: String,
    at: Span,
}
impl Token {
    fn error(&self, msg: impl Into<String>, english: impl Into<String>) -> ParseError {
        ParseError {
            span: self.at.clone(),
            message: msg.into(),
            message_en: english.into(),
            hint_for_ai: format!(
                "{} 行 {} 列の「{}」を trustle spec の書式に合わせてください",
                self.at.line, self.at.col, self.v
            ),
        }
    }
    fn unknown<'a>(
        &self,
        what: &str,
        english: &str,
        ids: impl Iterator<Item = &'a str>,
    ) -> ParseError {
        let mut err = self.error(
            format!("未定義の{what}「{}」", self.v),
            format!("Undefined {english} {:?}", self.v),
        );
        if let Some(id) = ids.min_by_key(|id| strsim::levenshtein(id, &self.v)) {
            err.hint_for_ai = format!(
                "{} 行 {} 列の候補は {id} です。宣言と綴りを確認してください",
                self.at.line, self.at.col
            );
        }
        err
    }
}
fn lex(src: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let mut end = Span { line: 1, col: 1 };
    for (i, line) in src.split('\n').enumerate() {
        let mut it = line.chars().enumerate().peekable();
        while let Some((j, c)) = it.next() {
            if c.is_whitespace() {
                continue;
            }
            if c == '#' || c == '/' && it.peek().map(|x| x.1) == Some('/') {
                break;
            }
            let mut t = Token {
                v: c.to_string(),
                at: Span {
                    line: i + 1,
                    col: j + 1,
                },
            };
            if c == '"' {
                let mut escaped = false;
                for (_, ch) in it.by_ref() {
                    t.v.push(ch);
                    if !escaped && ch == '"' {
                        break;
                    }
                    escaped = !escaped && ch == '\\';
                }
                if serde_json::from_str::<String>(&t.v).is_err() {
                    return Err(t.error(
                        "文字列の引用符かエスケープが不正です",
                        "Invalid quotation marks or escape sequence in string",
                    ));
                }
            } else if c.is_ascii_alphanumeric() || c == '_' {
                while let Some((_, ch)) =
                    it.next_if(|(_, ch)| ch.is_ascii_alphanumeric() || *ch == '_')
                {
                    t.v.push(ch)
                }
                if t.v.len() > 128 {
                    return Err(t.error(
                        "識別子は128文字以内です",
                        "Identifiers must be at most 128 characters long",
                    ));
                }
            } else if let Some((_, ch)) = it.peek() {
                if ["..", "==", "!=", "<=", ">=", "&&", "||", "=>", "->"]
                    .contains(&format!("{c}{ch}").as_str())
                {
                    t.v.push(*ch);
                    it.next();
                }
            }
            out.push(t);
        }
        end = Span {
            line: i + 1,
            col: line.chars().count() + 1,
        }
    }
    out.push(Token {
        v: String::new(),
        at: end,
    });
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    i: usize,
    model: SpecIr,
}
impl Parser {
    fn cur(&self) -> &Token {
        &self.tokens[self.i]
    }
    fn take(&mut self) -> Token {
        let t = self.cur().clone();
        if !t.v.is_empty() {
            self.i += 1
        }
        t
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.cur().v != s {
            return false;
        }
        self.i += 1;
        true
    }
    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self
                .cur()
                .error(format!("「{s}」が必要です"), format!("Expected {s:?}")))
        }
    }
    fn id(&mut self) -> Result<Token> {
        let t = self.take();
        if !t
            .v
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        {
            Err(t.error("識別子が必要です", "Expected an identifier"))
        } else {
            Ok(t)
        }
    }
    fn label(&mut self) -> Result<String> {
        let t = self.take();
        if !t.v.starts_with('"') {
            return Err(t.error(
                "二重引用符で囲んだ表示名が必要です",
                "Expected a label in double quotes",
            ));
        }
        serde_json::from_str(&t.v).map_err(|_| t.error("表示名が不正です", "Invalid label"))
    }
    fn number(&mut self) -> Result<i64> {
        let sign = if self.eat("-") { "-" } else { "" };
        let t = self.take();
        format!("{sign}{}", t.v).parse().map_err(|_| {
            t.error(
                "64ビット符号付き整数が必要です",
                "Expected a signed 64-bit integer",
            )
        })
    }
    fn state(&mut self) -> Result<String> {
        let t = self.id()?;
        if self.model.states.iter().any(|x| x.id == t.v) {
            Ok(t.v)
        } else {
            Err(t.unknown(
                "状態",
                "state",
                self.model.states.iter().map(|x| x.id.as_str()),
            ))
        }
    }
    fn variable(&mut self) -> Result<(Token, Kind)> {
        let t = self.id()?;
        let kind = self
            .model
            .vars
            .iter()
            .find(|x| x.id == t.v)
            .ok_or_else(|| {
                t.unknown(
                    "変数",
                    "variable",
                    self.model.vars.iter().map(|x| x.id.as_str()),
                )
            })?
            .kind;
        Ok((t, kind))
    }
    fn typed(&mut self, k: Kind) -> Result<Expr> {
        let start = self.cur().clone();
        let (expr, kind) = self.expr(1, 0)?;
        if kind != k {
            return Err(start.error(
                format!("式の型が違います。{k:?} が必要です"),
                format!("Expected {k:?}, found {kind:?}"),
            ));
        }
        Ok(expr)
    }
    // Binding powers, low to high. Implication associates to the right.
    fn expr(&mut self, min: u8, depth: u8) -> Result<(Expr, Kind)> {
        use Kind::*;
        use Op::*;
        let start = self.cur().clone();
        if depth > 32 {
            return Err(start.error("式の入れ子が深すぎます", "Expression nesting is too deep"));
        }
        let (mut lhs, mut kind) = if self.eat("(") {
            let e = self.expr(1, depth + 1)?;
            self.need(")")?;
            e
        } else if self.eat("!") {
            let (arg, k) = self.expr(6, depth + 1)?;
            if k != Bool {
                return Err(start.error("! の後には真偽値が必要です", "Expected a boolean after !"));
            }
            (
                Expr::Unary {
                    op: Not,
                    arg: Box::new(arg),
                },
                Bool,
            )
        } else if self.eat("state") {
            let op = if self.eat("==") {
                Eq
            } else {
                self.need("!=")?;
                Ne
            };
            (
                Expr::Binary {
                    op,
                    left: Box::new(Expr::Var {
                        var: "state".into(),
                    }),
                    right: Box::new(Expr::State {
                        state: self.state()?,
                    }),
                },
                Bool,
            )
        } else if self.eat("true") || self.eat("false") {
            (
                Expr::Bool {
                    bool: start.v == "true",
                },
                Bool,
            )
        } else if start.v == "-" || start.v.starts_with(|c: char| c.is_ascii_digit()) {
            (
                Expr::Int {
                    int: self.number()?,
                },
                Int,
            )
        } else {
            let (t, k) = self.variable()?;
            (Expr::Var { var: t.v }, k)
        };
        let mut n = 0;
        loop {
            let (op, p) = match self.cur().v.as_str() {
                "=>" => (Implies, 1),
                "||" => (Or, 2),
                "&&" => (And, 3),
                "==" => (Eq, 4),
                "!=" => (Ne, 4),
                "<" => (Lt, 4),
                "<=" => (Le, 4),
                ">" => (Gt, 4),
                ">=" => (Ge, 4),
                "+" => (Add, 5),
                "-" => (Sub, 5),
                _ => break,
            };
            if p < min {
                break;
            }
            n += 1;
            if n > 32 {
                return Err(start.error("式が長すぎます", "Expression is too long"));
            }
            let t = self.take();
            let (rhs, k) = self.expr(p + u8::from(op != Implies), depth + 1)?;
            if k != kind || p < 4 && k != Bool || p >= 4 && !matches!(op, Eq | Ne) && k != Int {
                return Err(t.error(
                    "演算子と左右の型が合いません",
                    format!("Operator {:?} cannot combine {kind:?} and {k:?}", t.v),
                ));
            }
            kind = if p == 5 { Int } else { Bool };
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok((lhs, kind))
    }
    fn declare(&mut self, span: Span) -> Result<()> {
        let t = self.id()?;
        if matches!(
            t.v.as_str(),
            "state" | "true" | "false" | "on" | "reachable" | "var" | "terminal" | "invariant"
        ) {
            return Err(t.error(
                "予約語は変数名に使えません",
                format!("Reserved word {:?} cannot be a variable name", t.v),
            ));
        }
        if self.model.vars.iter().any(|v| v.id == t.v) {
            return Err(t.error(
                "変数が重複しています",
                format!("Duplicate variable {:?}", t.v),
            ));
        }
        self.need(":")?;
        let (kind, min, max, init) = if self.eat("bool") {
            self.need("=")?;
            let b = if self.eat("true") {
                true
            } else {
                self.need("false")?;
                false
            };
            (Kind::Bool, None, None, Scalar::Bool(b))
        } else {
            self.need("int")?;
            self.need("(")?;
            let a = self.number()?;
            self.need("..")?;
            let b = self.number()?;
            self.need(")")?;
            self.need("=")?;
            let here = self.cur().clone();
            let v = self.number()?;
            if !(a..=b).contains(&v) {
                return Err(here.error(
                    "初期値が範囲外です",
                    format!("Initial value {v} is outside {a}..{b}"),
                ));
            }
            (Kind::Int, Some(a), Some(b), Scalar::Int(v))
        };
        let label = self.label()?;
        self.model.vars.push(Variable {
            id: t.v,
            label,
            kind,
            min,
            max,
            init,
            span,
        });
        Ok(())
    }
    fn transition(&mut self, span: Span) -> Result<()> {
        let event = self.id()?.v;
        let label = self.label()?;
        self.need("from")?;
        let from = self.state()?;
        let guard = if self.eat("when") {
            Some(self.typed(Kind::Bool)?)
        } else {
            None
        };
        self.need("->")?;
        let to = self.state()?;
        let mut effects = vec![];
        if self.eat("do") {
            loop {
                let (var, k) = self.variable()?;
                if effects.iter().any(|e: &Effect| e.var == var.v) {
                    return Err(var.error(
                        "同じ変数を2回更新できません",
                        format!("Cannot update variable {:?} twice in one action", var.v),
                    ));
                }
                self.need("=")?;
                effects.push(Effect {
                    var: var.v,
                    expr: self.typed(k)?,
                });
                if !self.eat(";")
                    || matches!(
                        self.cur().v.as_str(),
                        "" | "on" | "var" | "terminal" | "invariant" | "reachable"
                    )
                {
                    break;
                }
            }
        }
        self.model.transitions.push(Transition {
            event,
            label,
            from,
            to,
            guard,
            effects,
            span,
        });
        Ok(())
    }
    fn run(mut self) -> Result<SpecIr> {
        self.need("model")?;
        self.model.id = self.id()?.v;
        self.model.title = self.label()?;
        self.need("states")?;
        self.need("{")?;
        loop {
            let t = self.id()?;
            if self.model.states.iter().any(|x| x.id == t.v) {
                return Err(t.error("状態が重複しています", format!("Duplicate state {:?}", t.v)));
            }
            let label = self.label()?;
            let note = self.eat("note").then(|| self.label()).transpose()?;
            let mut files = Vec::new();
            if self.eat("files") {
                self.need("[")?;
                while !self.eat("]") {
                    files.push(self.label()?);
                    if self.eat("]") {
                        break;
                    }
                    self.need(",")?;
                }
            }
            self.model.states.push(State {
                id: t.v,
                label,
                note,
                files,
                span: t.at,
                terminal: false,
            });
            if !self.eat(",") || self.cur().v == "}" {
                break;
            }
        }
        self.need("}")?;
        self.need("initial")?;
        self.model.initial = self.state()?;
        loop {
            let t = self.take();
            match t.v.as_str() {
                "" => break,
                "terminal" => {
                    let id = self.state()?;
                    let state = self.model.states.iter_mut().find(|s| s.id == id).unwrap();
                    if state.terminal {
                        return Err(t.error(
                            "終了状態が重複しています",
                            format!("Duplicate terminal state {id:?}"),
                        ));
                    }
                    state.terminal = true;
                }
                "var" => self.declare(t.at)?,
                "on" => self.transition(t.at)?,
                "invariant" | "reachable" => {
                    let name = self.id()?;
                    if self
                        .model
                        .invariants
                        .iter()
                        .chain(&self.model.reachables)
                        .any(|r| r.id == name.v)
                    {
                        return Err(name.error(
                            "条件名が重複しています",
                            format!("Duplicate rule name {:?}", name.v),
                        ));
                    }
                    let label = self.label()?;
                    self.need(":")?;
                    let r = Rule {
                        id: name.v,
                        label,
                        expr: self.typed(Kind::Bool)?,
                        span: t.at,
                    };
                    if t.v == "invariant" {
                        self.model.invariants.push(r)
                    } else {
                        self.model.reachables.push(r)
                    }
                }
                _ => {
                    return Err(t.unknown(
                        "宣言",
                        "declaration",
                        ["var", "on", "terminal", "invariant", "reachable"].into_iter(),
                    ))
                }
            }
        }
        for s in self.model.states.iter().filter(|s| s.terminal) {
            if self.model.transitions.iter().any(|t| t.from == s.id) {
                return Err(Token {
                    v: s.id.clone(),
                    at: s.span.clone(),
                }
                .error(
                    "終了状態からの遷移は宣言できません",
                    format!("Cannot declare a transition from terminal state {:?}", s.id),
                ));
            }
        }
        Ok(self.model)
    }
}
pub fn parse(src: &str) -> Result<SpecIr> {
    Parser {
        tokens: lex(src)?,
        i: 0,
        model: empty_model(),
    }
    .run()
}
fn empty_model() -> SpecIr {
    SpecIr {
        schema_version: 1,
        id: String::new(),
        title: String::new(),
        states: vec![],
        initial: String::new(),
        vars: vec![],
        transitions: vec![],
        invariants: vec![],
        reachables: vec![],
    }
}

/// Parse one form field, without accepting trailing declarations or assignments.
pub fn parse_expression(m: &SpecIr, text: &str, kind: Kind) -> Result<Expr> {
    let mut parser = Parser {
        tokens: lex(text)?,
        i: 0,
        model: SpecIr {
            states: m.states.clone(),
            vars: m.vars.clone(),
            ..empty_model()
        },
    };
    let expr = parser.typed(kind)?;
    if !parser.cur().v.is_empty() {
        return Err(parser.cur().error(
            "式の後に余分な文字があります",
            "Unexpected text after the expression",
        ));
    }
    Ok(expr)
}

#[test]
fn state_details_round_trip_without_reserving_ids() {
    let src = r#"model m "例" states {
        note "前" note "引用\"と改行\n" files ["a,b", "dir/設計#1"],
        files "後" files ["a"], old "旧", n "注" note "説明"
    } initial note"#;
    let m = parse(src).unwrap();
    assert_eq!(m.states[0].note.as_deref(), Some("引用\"と改行\n"));
    assert_eq!(m.states[0].files, ["a,b", "dir/設計#1"]);
    let old = serde_json::to_value(&m.states[2]).unwrap();
    assert!(old.get("files").is_none() && old.get("note").is_none());
    let canonical = to_source(&m);
    assert_eq!(to_source(&parse(&canonical).unwrap()), canonical);
    assert!(parse(&src.replace("files [", "files ")).is_err());
    assert!(parse(&src.replace("note \"説明\"", "note 1")).is_err());
}
