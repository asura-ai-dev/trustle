use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use flate2::{write::GzEncoder, Compression};
use serde_json::{json, Value};
use std::io::Write;
use trustle_check::*;
use trustle_core::{parse, schema, SPEC};

pub use trustle_check::API_LIMITS;
pub const EXAMPLES: [(&str, &str); 2] = [("login-lock", LOGIN), ("login-lock-buggy", BUGGY)];
pub use trustle_check::config;
pub fn api(action: &str, q: &Value, default: Option<&str>, base: &str) -> Value {
    if !q.is_object() {
        return config("引数はオブジェクトで指定してください");
    }
    if matches!(action, "suggest" | "evaluate_options") {
        return options_request(action, q);
    }
    match action {
        "format" => return format_design(q),
        "spec" => return response(json!({"text":SPEC,"schema":schema()})),
        "examples" => {
            return match q.get("name") {
                Some(name) => EXAMPLES.iter().find(|(n, _)| name == n).map_or_else(
                    || config("例題がありません"),
                    |(name, source)| response(json!({"name":name,"source":source})),
                ),
                None => response(
                    json!({"examples":EXAMPLES.map(|(name,source)|json!({"name":name,"source":source}))}),
                ),
            }
        }
        _ => (),
    }
    let source = match q.get("source") {
        None => default,
        Some(v) => v.as_str(),
    };
    let Some(src) = source else {
        return config("source が必要です");
    };
    if action == "check" {
        for (key, max) in API_LIMITS {
            if q.get(key)
                .is_some_and(|v| v.as_u64().is_none_or(|n| n > max))
            {
                return config(&format!("{key} は 0〜{max} の整数で指定してください"));
            }
        }
    }
    let m = match parse(src) {
        Ok(m) => m,
        Err(e) => return syntax(e),
    };
    if action == "preview" {
        if src.len() > 256 * 1024 {
            return config("共有できる設計は 256 KiB までです");
        }
        let mut z = GzEncoder::new(vec![], Compression::fast());
        z.write_all(src.as_bytes()).unwrap();
        let hash = URL_SAFE_NO_PAD.encode(z.finish().unwrap());
        return response(json!({"url":format!("{base}/#s={hash}")}));
    }
    let target = q.get("target").map_or("lean", |v| v.as_str().unwrap_or(""));
    match action {
        "check" | "simulate" | "explain" => evaluate(&m, action, q),
        "export" => match trustle_export::export(&m, target) {
            Some(files) => {
                let mut r =
                    response(json!({"files":files,"target":target,"template":true,"proved":false}));
                r["not_verified"] = json!([format!(
                    "{target} のひな形です。実環境での型検査と証明は未実施です"
                )]);
                r
            }
            None => config("target は lean / rattle です"),
        },
        "prove" => {
            let worker = q.get("worker").map_or("fake", |v| v.as_str().unwrap_or(""));
            if !matches!(worker, "fake" | "local" | "docker" | "ssh") {
                return config("worker は fake / local / docker / ssh です");
            }
            trustle_worker::prove(&m, target, worker)
        }
        _ => config("未定義の操作です"),
    }
}
