use crate::{server::App, service::*};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const TOOLS: [(&str, &str, &str); 13] = [
    (
        "living_status",
        "living_status",
        "設計の版と作業中の変更、証明を確認する",
    ),
    (
        "living_build",
        "living_build",
        "検査を通った版を育つ正本に反映する",
    ),
    ("living_url", "living_url", "正本の URL を取得する"),
    ("get_spec", "spec", "設計の書き方と中間表現のスキーマを読む"),
    (
        "get_example",
        "examples",
        "例題の一覧、または name で指定した例題を読む",
    ),
    ("explain_design", "explain", "設計を日本語に訳す"),
    (
        "export_formal",
        "export",
        "Lean / Rattle のひな形を生成する",
    ),
    ("check_design", "check", "全通りを調べ最短の抜け道を返す"),
    (
        "prove_design",
        "prove",
        "本家 Rattle で契約を証明する。Lean はひな形の検査、fake は模擬実行",
    ),
    (
        "simulate_design",
        "simulate",
        "順番に操作して各時点の状態を返す",
    ),
    (
        "preview_url",
        "preview",
        "人が開ける設計の確認用リンクを発行する",
    ),
    (
        "present_options",
        "present",
        "設計案を実測して図で比較できる URL を返す",
    ),
    ("get_selection", "selection", "人が採用した設計案を受け取る"),
];
const PROMPT: &str = "design_from_plain_japanese";
fn tools(default: bool) -> Value {
    Value::Array(TOOLS.map(|(name,action,description)|{
    let mut props=json!({});let mut required=vec![];
    if !action.starts_with("living_") && !matches!(action,"spec"|"examples"|"present"|"selection"){
        props["source"]=json!({"type":"string","description":"設計テキスト"});
        if !default{required.push("source")}
    }
    match action{
        "living_build"=>{props["paths"]=json!({"type":"array","items":{"type":"string"}});props["note"]=json!({"type":"string"})}
        "living_url"=>props["slug"]=json!({"type":"string"}),
        "present"=>{
            required.extend(["question","options"]);
            props["base_source"]=json!({"type":"string","description":"比較元の設計。ファイル指定時は現在の内容と一致させる"});
            props["question"]=json!({"type":"string","maxLength":300});
            props["options"]=json!({"type":"array","minItems":1,"maxItems":4,"items":{
                "type":"object","required":["id","title","source"],"properties":{
                    "id":{"type":"string","maxLength":64},"title":{"type":"string","maxLength":200},
                    "label":{"type":"string","maxLength":40},"source":{"type":"string"},
                    "recommended":{"type":"boolean"},"reason":{"type":"string","maxLength":500},
                    "pros":{"type":"array","maxItems":5,"items":{"type":"string","maxLength":200}},
                    "cons":{"type":"array","maxItems":5,"items":{"type":"string","maxLength":200}}
                }
            }});
            for (k,max) in API_LIMITS {props[k]=json!({"type":"integer","minimum":0,"maximum":max})}
        }
        "examples"=>props["name"]=json!({"type":"string","enum":EXAMPLES.map(|v|v.0)}),
        "check"=>{for (k,max) in API_LIMITS {props[k]=json!({"type":"integer","minimum":0,"maximum":max})}props["strict"]=json!({"type":"boolean"})}
        "simulate"=>props["events"]=json!({"type":"array","items":{"type":"string"}}),
        "export"|"prove"=>{
            props["target"]=json!({"type":"string","enum":["lean","rattle"]});
            if action=="prove"{props["worker"]=json!({"type":"string","enum":["fake","local","docker","ssh"]})}
        }
        _=>()
    }
    json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}})
 }).into())
}
fn resources() -> Vec<Value> {
    let mut list = vec![json!({"uri":"trustle://spec","name":"spec","mimeType":"text/plain"})];
    for (name, _) in EXAMPLES {
        list.push(
            json!({"uri":format!("trustle://examples/{name}"),"name":name,"mimeType":"text/plain"}),
        )
    }
    list.push(
        json!({"uri":"trustle://living/ledger","name":"ledger","mimeType":"application/json"}),
    );
    list
}
pub enum Source<'a> {
    Snapshot(&'a str),
    File(&'a std::path::Path),
}
pub fn rpc(
    bytes: &[u8],
    source: Option<Source<'_>>,
    app: &App,
    can_write_living: bool,
) -> Option<Value> {
    let base = &app.base;
    let fail = |id: &Value, code: i32, msg: &str| {
        Some(
            json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg,"data":{"hint_for_ai":"tools/list と引数の型を確認してください"}}}),
        )
    };
    let Some(v) = std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
    else {
        return fail(&Value::Null, -32700, "Parse error");
    };
    let id = &v["id"];
    if v["jsonrpc"] != "2.0" || !v["method"].is_string() {
        return fail(id, -32600, "Invalid Request");
    }
    v.get("id")?;
    let p = &v["params"];
    let result = match v["method"].as_str()? {
        "initialize" => {
            let ver = p["protocolVersion"]
                .as_str()
                .filter(|v| {
                    matches!(
                        *v,
                        "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"
                    )
                })
                .unwrap_or("2025-06-18");
            json!({"protocolVersion":ver,"capabilities":{"tools":{},"resources":{},"prompts":{}},"serverInfo":{"name":"trustle","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":tools(source.is_some())}),
        "tools/call" => {
            let Some((_, action, _)) = TOOLS.iter().find(|(n, _, _)| p["name"] == *n) else {
                return fail(id, -32602, "Unknown tool");
            };
            let empty = json!({});
            let args = p.get("arguments").unwrap_or(&empty);
            let r = match source {
                _ if *action == "living_build" && !can_write_living => {
                    config("読み取り専用の HTTP MCP では living_build を実行できません")
                }
                _ if action.starts_with("living_") => {
                    crate::living::mcp(action, args, app.living_path().as_deref())
                }
                _ if *action == "present" => app.present(args),
                _ if *action == "selection" => app.selection(),
                Some(Source::File(path))
                    if args.get("source").is_none() && !matches!(*action, "spec" | "examples") =>
                {
                    match crate::read(path) {
                        Ok(src) => api(action, args, Some(&src), base),
                        Err(e) => config(&e.to_string()),
                    }
                }
                Some(Source::Snapshot(src)) => api(action, args, Some(src), base),
                _ => api(action, args, None, base),
            };
            if can_write_living && *action == "prove" && r["data"]["target"] == "rattle" {
                crate::living::sync(app.living_path().as_deref(), Some(&r))
            }
            let text = if *action == "spec" {
                r["data"]["text"].as_str().unwrap().to_string()
            } else {
                r.to_string()
            };
            json!({"content":[{"type":"text","text":text}],"structuredContent":r,"isError":r["ok"]==false})
        }
        "resources/list" => json!({"resources":resources()}),
        "resources/templates/list" => json!({"resourceTemplates":[]}),
        "resources/read" if p["uri"] == "trustle://living/ledger" => {
            let r = crate::living::mcp("living_status", &json!({}), app.living_path().as_deref());
            json!({"contents":[{"uri":p["uri"],"mimeType":"application/json","text":r["data"]["ledger"].to_string()}]})
        }
        "resources/read" => {
            let Some(i) = resources().iter().position(|r| r["uri"] == p["uri"]) else {
                return fail(id, -32002, "Resource not found");
            };
            let text = if i == 0 {
                trustle_core::SPEC
            } else {
                EXAMPLES[i - 1].1
            };
            json!({"contents":[{"uri":p["uri"],"mimeType":"text/plain","text":text}]})
        }
        "prompts/list" => {
            json!({"prompts":[{"name":PROMPT,"description":"日本語の要望から設計を検証する","arguments":[{"name":"request","required":true}]}]})
        }
        "prompts/get" if p["name"] == PROMPT => {
            let Some(request) = p["arguments"]["request"].as_str() else {
                return fail(id, -32602, "request is required");
            };
            json!({"messages":[{"role":"user","content":{"type":"text","text":format!("get_spec を読み、次の要望を設計にして check_design で抜け道を修正してください。業務判断は人に確認し、explain_design と preview_url で確認済み・未確認の範囲も伝えてください。要望は「{request}」です。確定したら living_status で遅れを確認し、living_url を人に渡してください。")}}]})
        }
        "prompts/get" => return fail(id, -32602, "Unknown prompt"),
        _ => return fail(id, -32601, "Method not found"),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn stdio(file: Option<std::path::PathBuf>, app: App) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut buf = Vec::new();
    while input.read_until(b'\n', &mut buf)? != 0 {
        if let Some(v) = rpc(&buf, file.as_deref().map(Source::File), &app, true) {
            writeln!(out, "{v}")?;
            out.flush()?;
        }
        buf.clear();
    }
    Ok(())
}
