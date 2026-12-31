//! HTTPS JSON with a small on-disk cache, through `curl` (the same role as the Qt app's
//! QNetworkAccessManager): cache in ~/.cache/asimaos-appcenter/http, a 30 s timeout, redirects.

use serde_json::Value;
use std::process::{Command, Stdio};
use std::time::SystemTime;

const UA: &str = "AsimaAppCenter/0.1 (+https://github.com/asimaos/asimaos-cosmic)";

pub fn http_dir() -> String {
    format!("{}/http", crate::devtools::cache())
}

fn hash_key(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// curl with the app's user agent and redirects; returns (body, ok).
pub fn curl_text(url: &str, post: Option<&str>) -> (String, bool) {
    let mut cmd = Command::new("curl");
    cmd.args(["-sSL", "--max-time", "30", "--retry", "1", "-A", UA]);
    if let Some(body) = post {
        cmd.args([
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            body,
        ]);
    }
    cmd.arg(url);
    cmd.stdin(Stdio::null());
    match cmd.output() {
        Ok(o) if o.status.success() => (String::from_utf8_lossy(&o.stdout).into_owned(), true),
        _ => (String::new(), false),
    }
}

/// The last cached answer for `url + post`, when it is younger than `max_age_hours`.
pub fn cached_json(url: &str, post: Option<&str>, max_age_hours: u32) -> Option<Value> {
    let key = hash_key(&format!("{url}{}", post.unwrap_or("")));
    let path = format!("{}/{key}.json", http_dir());
    let meta = std::fs::metadata(&path).ok()?;
    let modified = meta.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).ok()?;
    if age.as_secs() >= max_age_hours as u64 * 3600 {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&text).ok()
}

fn cache_json(url: &str, post: Option<&str>, body: &str) {
    let key = hash_key(&format!("{url}{}", post.unwrap_or("")));
    let dir = http_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = std::fs::write(format!("{dir}/{key}.json"), body);
}

/// Fetch JSON with the cache; the caller handles alternative addresses after an error.
pub fn fetch_json(url: &str, max_age_hours: u32, post: Option<&str>) -> (Value, bool) {
    if let Some(v) = cached_json(url, post, max_age_hours) {
        return (v, true);
    }
    let (body, ok) = curl_text(url, post);
    if ok {
        if let Ok(v) = serde_json::from_str::<Value>(&body) {
            cache_json(url, post, &body);
            return (v, true);
        }
    }
    match cached_json(url, post, 24 * 365 * 10) {
        Some(v) => (v, false),
        None => (Value::Null, false),
    }
}

/// Download a file with curl (no cache); returns Ok(()) or an error sentence.
pub fn download(url: &str, path: &str) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "600",
            "--retry",
            "2",
            "-A",
            UA,
            "-o",
            path,
            url,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() {
            "The download failed.".to_string()
        } else {
            msg
        })
    }
}

/// The first 64-hex-digit SHA-256 in a checksum text: matching `name` when it appears, else the
/// first one.
pub fn checksum_line(text: &str, name: &str) -> Option<String> {
    let mut first: Option<String> = None;
    for line in text.lines() {
        let h = line.split_whitespace().next().unwrap_or("");
        if h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) {
            if line.contains(name) {
                return Some(h.to_ascii_lowercase());
            }
            if first.is_none() {
                first = Some(h.to_ascii_lowercase());
            }
        }
    }
    first
}

pub fn file_sha256(path: &str) -> Option<String> {
    let out = Command::new("sha256sum").arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(
        text.split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase(),
    )
}

pub fn file_sha1(path: &str) -> Option<String> {
    let out = Command::new("sha1sum").arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(
        text.split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase(),
    )
}
