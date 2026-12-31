//! Where App Center and Asima Setup find the tools installed in the home folder
//! (apps/common/devtools.cpp).

use std::path::Path;

pub fn dev_kinds() -> [&'static str; 5] {
    ["python", "node", "rust", "go", "conda"]
}

pub fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

pub fn share() -> String {
    std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.local/share", home()))
}

pub fn cache() -> String {
    std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.cache", home()))
}

pub fn config() -> String {
    std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.config", home()))
}

pub fn tools_dir() -> String {
    format!("{}/asimaos", share())
}

pub fn apps_dir() -> String {
    format!("{}/Applications", home())
}

pub fn menu_dir() -> String {
    format!("{}/applications", share())
}

fn executable(path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

pub fn find_in_path(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    if name.starts_with('/') {
        return if executable(name) {
            name.to_string()
        } else {
            String::new()
        };
    }
    for dir in std::env::var("PATH").unwrap_or_default().split(':') {
        let p = format!("{dir}/{name}");
        if executable(&p) {
            return p;
        }
    }
    // The home-folder tools may not be on the PATH of a fresh session.
    let h = home();
    let td = tools_dir();
    for dir in [
        format!("{h}/.local/bin"),
        format!("{h}/.cargo/bin"),
        format!("{td}/node/bin"),
        format!("{td}/go/bin"),
        format!("{h}/go/bin"),
        "/home/linuxbrew/.linuxbrew/bin".to_string(),
        format!("{h}/miniforge3/bin"),
    ] {
        let p = format!("{dir}/{name}");
        if executable(&p) {
            return p;
        }
    }
    String::new()
}

pub fn program(kind: &str) -> String {
    let h = home();
    let local = match kind {
        "homebrew" => "/home/linuxbrew/.linuxbrew/bin/brew".to_string(),
        "python" => format!("{h}/.local/bin/pipx"),
        "node" => format!("{}/node/bin/npm", tools_dir()),
        "rust" => format!("{h}/.cargo/bin/cargo"),
        "go" => format!("{}/go/bin/go", tools_dir()),
        "conda" => format!("{h}/miniforge3/bin/conda"),
        _ => String::new(),
    };
    if executable(&local) {
        return local;
    }
    let name = match kind {
        "homebrew" => "brew",
        "python" => "pipx",
        "node" => "npm",
        "rust" => "cargo",
        "go" => "go",
        "conda" => "conda",
        "nix" => "nix",
        "containers" => "distrobox",
        _ => return String::new(),
    };
    find_in_path(name)
}

/// The PATH the home-folder tools need (and Homebrew's quiet mode).
pub fn tool_path() -> String {
    let h = home();
    let td = tools_dir();
    let prefix = [
        format!("{h}/.local/bin"),
        format!("{h}/.cargo/bin"),
        format!("{td}/go/bin"),
        format!("{h}/go/bin"),
        format!("{td}/node/bin"),
        "/home/linuxbrew/.linuxbrew/bin".to_string(),
        format!("{h}/miniforge3/bin"),
    ];
    let mut out = prefix.join(":");
    if let Ok(path) = std::env::var("PATH") {
        if !path.is_empty() {
            out.push(':');
            out.push_str(&path);
        }
    }
    out
}

pub fn exists(path: &str) -> bool {
    Path::new(path).exists()
}
