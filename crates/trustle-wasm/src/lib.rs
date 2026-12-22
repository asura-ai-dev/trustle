use serde_json::Value;
use trustle_check::*;
pub fn run(input: &str) -> Value {
    let Ok(q) = serde_json::from_str::<Value>(input) else {
        return config("JSON が不正です");
    };
    if !q.is_object() {
        return config("引数はオブジェクトで指定してください");
    }
    let action = q["action"].as_str().unwrap_or("check");
    // Same snapshot as GET /api/options, with no server selection or URL.
    if action == "options" {
        let mut result = options_request(action, &q);
        if result["ok"] == true {
            let set = result["data"].take();
            result["data"] = serde_json::json!({"options_set":set,"selection":null});
        }
        return result;
    }
    if matches!(action, "suggest" | "evaluate_options") {
        return options_request(action, &q);
    }
    if action == "format" {
        if input.len() > SOURCE_LIMIT {
            return config("設計は 256 KiB までです");
        }
        return format_design(&q);
    }
    let Some(source) = q["source"].as_str() else {
        return config("source が必要です");
    };
    let m = match trustle_core::parse(source) {
        Ok(m) => m,
        Err(e) => return syntax(e),
    };
    evaluate(&m, action, &q)
}

// Each instance owns its input and output. The host copies the bytes before the next call.
#[cfg(target_arch = "wasm32")]
mod abi {
    use std::cell::RefCell;
    thread_local! {static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
    #[no_mangle]
    pub extern "C" fn reserve(len: usize) -> *mut u8 {
        BUFFER.with_borrow_mut(|buf| {
            buf.resize(len, 0);
            buf.as_mut_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn execute() -> usize {
        BUFFER.with_borrow_mut(|buf| {
            let r = super::run(std::str::from_utf8(buf).unwrap_or(""));
            *buf = serde_json::to_vec(&r).unwrap();
            buf.len()
        })
    }
    #[no_mangle]
    pub extern "C" fn result() -> *const u8 {
        BUFFER.with_borrow(|buf| buf.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn format_checks_and_rejects_invalid_models() {
        let mut ir = run(&json!({"source":LOGIN}).to_string())["data"]["ir"].clone();
        let format = |m: &Value| run(&json!({"action":"format","ir":m}).to_string());
        let report = format(&ir);
        assert_eq!(report["status"], "passed");
        assert_eq!(
            report["data"]["source"],
            trustle_core::to_source(&trustle_core::parse(LOGIN).unwrap())
        );
        ir["states"][0]["note"] = json!("開始");
        ir["states"][0]["files"] = json!(["src/login.rs"]);
        let enriched = format(&ir);
        let checked = run(&json!({"source":enriched["data"]["source"]}).to_string());
        assert_eq!(checked["data"]["ir"], enriched["data"]["ir"]);
        assert_eq!(
            checked["data"]["ir"]["states"][0]["files"],
            json!(["src/login.rs"])
        );
        assert_eq!(checked["data"]["ir"]["states"][0]["note"], "開始");
        ir["initial"] = json!("unknown");
        assert_eq!(format(&ir)["diagnostics"][0]["code"], "E001");
        assert_eq!(format(&Value::Null)["diagnostics"][0]["code"], "CONFIG");
        assert_eq!(run("{")["diagnostics"][0]["code"], "CONFIG");
    }
}
