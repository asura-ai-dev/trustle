mod parse;
mod render;
pub use parse::{parse, parse_expression, ParseError};
pub use render::{explain, to_source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const SPEC: &str = r#"AI が設計を書き、抜け道を直し、人に図で見せる。

model id "タイトル"
states { id "状態名", ... }
状態名の後に note "短い補足" files ["src/main.rs", "README.md"] をこの順で追加可（各項目は任意、図の説明用）。
initial 状態id
terminal 状態id （任意。操作のない終了状態ごとに宣言）
var id: int(下限..上限) = 初期値 "名前" または var id: bool = false "名前"
on id "操作" from 状態id [when 条件] -> 状態id [do 変数 = 式; ...]
invariant id "常に守る約束": 条件（1件以上。自明な恒真式は不可）
reachable id "一度は達する目標": 条件
ID は英数字と _ で数字始まり不可。宣言は使用前に置く。state == id, state != id,
== != < <= > >=, true false ! && || => (ならば), 括弧, 整数の + -。代入は同時。

model login "ログイン"
states { out "未ログイン", inside "ログイン中", lock "ロック中" }
initial out
terminal inside
terminal lock
var n: int(0..3) = 0 "失敗回数"
on ok "成功" from out -> inside do n = 0
on ng "失敗" from out when n < 2 -> out do n = n + 1
on ng "失敗" from out when n == 2 -> lock do n = 3
invariant safe "3回失敗でロック": n == 3 => state == lock
reachable goal "ログインできる": state == inside

check --json → diagnostics の trace と hint_for_ai を見て修正・再検査 → explain で日本語を確認 → serve --watch で確認 URL と確認範囲を渡す。incomplete は未完了。"#;

pub fn schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(SpecIr)).unwrap()
}

macro_rules! record {
    ($name:ident {$($key:ident:$ty:ty),* $(,)?}) => {
        #[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize,JsonSchema)]
        pub struct $name {$(pub $key:$ty),*}
    }
}
record!(SpecIr{schema_version:u8,id:String,title:String,states:Vec<State>,initial:String,vars:Vec<Variable>,transitions:Vec<Transition>,invariants:Vec<Rule>,reachables:Vec<Rule>});
record!(Span {
    line: usize,
    col: usize
});
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct State {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub terminal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    pub span: Span,
}
record!(Variable{id:String,label:String,kind:Kind,min:Option<i64>,max:Option<i64>,init:Scalar,span:Span});
record!(Transition{event:String,label:String,from:String,to:String,guard:Option<Expr>,effects:Vec<Effect>,span:Span});
record!(Effect {
    var: String,
    expr: Expr
});
record!(Rule {
    id: String,
    label: String,
    expr: Expr,
    span: Span
});

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Int,
    Bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Scalar {
    Int(i64),
    Bool(bool),
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum Expr {
    Int {
        int: i64,
    },
    Bool {
        bool: bool,
    },
    Var {
        var: String,
    },
    State {
        state: String,
    },
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Unary {
        op: Op,
        arg: Box<Expr>,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Not,
    Add,
    Sub,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Implies,
}
impl Op {
    pub fn token(self) -> &'static str {
        use Op::*;
        match self {
            Not => "!",
            Add => "+",
            Sub => "-",
            Eq => "==",
            Ne => "!=",
            Lt => "<",
            Le => "<=",
            Gt => ">",
            Ge => ">=",
            And => "&&",
            Or => "||",
            Implies => "=>",
        }
    }
}
impl SpecIr {
    pub fn state_label(&self, id: &str) -> &str {
        &self.states.iter().find(|s| s.id == id).unwrap().label
    }
    pub fn variable(&self, id: &str) -> &Variable {
        self.vars.iter().find(|s| s.id == id).unwrap()
    }
}
