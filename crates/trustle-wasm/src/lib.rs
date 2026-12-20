use serde_json::Value;
use trustle_check::*;
pub fn run(input: &str) -> Value {
    let Ok(q) = serde_json::from_str::<Value>(input) else {
        return config("JSON が不正です");
    };
    if !q.is_object() {
        return config("引数はオブジェクトで指定してください");
    }
    let Some(source) = q["source"].as_str() else {
        return config("source が必要です");
    };
    let m = match trustle_core::parse(source) {
        Ok(m) => m,
        Err(e) => return syntax(e),
    };
    evaluate(&m, q["action"].as_str().unwrap_or("check"), &q)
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
