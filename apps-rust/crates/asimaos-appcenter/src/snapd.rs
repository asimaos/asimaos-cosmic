//! snapd's REST API over /run/snapd.socket (port of snapd.cpp): requests with
//! X-Allow-Interaction so snapd asks polkit, and following a change until it is ready.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const SOCKET: &str = "/run/snapd.socket";

pub fn available() -> bool {
    std::path::Path::new(SOCKET).exists()
}

pub fn request(method: &str, path: &str, body: Option<&str>) -> Value {
    let Ok(mut stream) = UnixStream::connect(SOCKET) else {
        return Value::Null;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let payload = body.unwrap_or("");
    let mut req =
        format!("{method} {path} HTTP/1.0\r\nHost: snapd\r\nX-Allow-Interaction: true\r\n");
    if !payload.is_empty() {
        req.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            payload.len()
        ));
    }
    req.push_str("\r\n");
    req.push_str(payload);
    if stream.write_all(req.as_bytes()).is_err() {
        return Value::Null;
    }
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    let text = String::from_utf8_lossy(&response);
    let Some(pos) = text.find("\r\n\r\n") else {
        return Value::Null;
    };
    serde_json::from_str(&text[pos + 4..]).unwrap_or(Value::Null)
}

/// A change to its end; returns Ok(()) on Done, or Err(snapd's message / unavailable).
pub fn change(
    method: &str,
    path: &str,
    body: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    let r = request(method, path, Some(body));
    if r.is_null() {
        return Err("The Snap service (snapd) didn't answer.".into());
    }
    if r["type"].as_str() == Some("async") {
        let id = r["change"].as_str().unwrap_or("").to_string();
        if id.is_empty() {
            return Err("The Snap service (snapd) didn't answer.".into());
        }
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = request(
                    "POST",
                    &format!("/v2/changes/{id}"),
                    Some(r#"{"action":"abort"}"#),
                );
                return Err("Cancelled.".into());
            }
            std::thread::sleep(Duration::from_millis(1000));
            let resp = request("GET", &format!("/v2/changes/{id}"), None);
            let c = &resp["result"];
            if c.as_object().is_none_or(|o| o.is_empty()) {
                return Err("The Snap service (snapd) didn't answer.".into());
            }
            if !c["ready"].as_bool().unwrap_or(false) {
                let tasks = c["tasks"].as_array().cloned().unwrap_or_default();
                let mut share = 0.0;
                for t in &tasks {
                    let total = t["progress"]["total"].as_f64().unwrap_or(0.0);
                    if total > 0.0 {
                        share +=
                            (t["progress"]["done"].as_f64().unwrap_or(0.0) / total).clamp(0.0, 1.0);
                    }
                }
                if !tasks.is_empty() {
                    progress((100.0 * share / tasks.len() as f64) as i32);
                }
                continue;
            }
            let status = c["status"].as_str().unwrap_or("");
            if status == "Done" {
                return Ok(());
            }
            let err = c["err"].as_str().unwrap_or("");
            return Err(if err.is_empty() {
                "The Snap change failed.".into()
            } else {
                err.to_string()
            });
        }
    }
    let message = r["result"]["message"].as_str().unwrap_or("");
    Err(if message.is_empty() {
        "The Snap service (snapd) didn't answer.".into()
    } else {
        message.to_string()
    })
}

#[allow(dead_code)]
pub fn _json() -> Value {
    json!({})
}
