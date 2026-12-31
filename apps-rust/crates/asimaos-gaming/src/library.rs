//! The games on this computer and the disks they are on (port of apps/asimaos-gaming/src/
//! gamelibrary.cpp): Steam's libraries and manifests and Heroic's Epic and GOG games, offline.

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Profile {
    pub power: String,
    pub scheduler: String,
}

impl Profile {
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.power.is_empty() && self.scheduler.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub store: String,
    pub kind: String,
    pub size: f64,
    #[allow(dead_code)]
    pub library: String,
    pub profile: Profile,
}

#[derive(Debug, Clone, Default)]
pub struct LibraryInfo {
    pub path: String,
    #[allow(dead_code)]
    pub store: String,
    pub size: f64,
    pub games: i32,
    pub free: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Default)]
pub struct GameLibrary {
    pub games: Vec<Game>,
    #[allow(dead_code)]
    pub libraries: Vec<LibraryInfo>,
}

fn home(rel: &str) -> String {
    let h = std::env::var("HOME").unwrap_or_default();
    format!("{h}/{rel}")
}

fn profile_dir() -> String {
    home(".config/asimaos-gaming/profiles")
}

fn read_text(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn read_string(bytes: &[u8], i: &mut usize) -> String {
    let mut out = String::new();
    *i += 1;
    while *i < bytes.len() {
        let b = bytes[*i];
        if b == b'"' {
            *i += 1;
            break;
        }
        if b == b'\\' && *i + 1 < bytes.len() {
            let n = bytes[*i + 1];
            if n == b'\\' || n == b'"' {
                out.push(n as char);
            } else {
                out.push('\\');
                out.push(n as char);
            }
            *i += 2;
            continue;
        }
        out.push(b as char);
        *i += 1;
    }
    out
}

fn vdf_pairs(text: &str) -> Vec<(String, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let key = read_string(bytes, &mut i);
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'"' {
                let value = read_string(bytes, &mut i);
                out.push((key, value));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn vdf_map(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (k, v) in vdf_pairs(text) {
        out.entry(k).or_insert(v);
    }
    out
}

fn steam_roots() -> Vec<String> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    for rel in [
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ".var/app/com.valvesoftware.Steam/data/Steam",
        ".local/share/Steam",
        ".steam/steam",
    ] {
        let p = home(rel);
        if let Ok(real) = std::fs::canonicalize(&p) {
            let s = real.to_string_lossy().into_owned();
            if Path::new(&format!("{s}/steamapps")).exists() && seen.insert(s.clone()) {
                roots.push(s);
            }
        }
    }
    roots
}

fn read_profile(id: &str) -> Profile {
    let mut p = Profile::default();
    for line in read_text(&format!("{}/{id}.conf", profile_dir())).lines() {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        match key.trim() {
            "POWER" => p.power = value.trim().to_string(),
            "SCHEDULER" => p.scheduler = value.trim().to_string(),
            _ => {}
        }
    }
    p
}

fn parse_size(v: &Value) -> f64 {
    if let Some(n) = v.as_f64() {
        return n;
    }
    let Some(s) = v.as_str() else {
        return -1.0;
    };
    let trimmed = s.trim();
    let end = trimmed
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || *c == '.'))
        .map(|(i, _)| i)
        .unwrap_or(trimmed.len());
    if end == 0 {
        return -1.0;
    }
    let num: f64 = match trimmed[..end].parse() {
        Ok(n) => n,
        Err(_) => return -1.0,
    };
    let rest = trimmed[end..].trim_start();
    let unit = rest
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or(' ');
    let power = match unit {
        'K' => 1,
        'M' => 2,
        'G' => 3,
        'T' => 4,
        _ => 0,
    };
    num * 1024f64.powi(power)
}

fn disk_space(path: &str) -> (f64, f64) {
    use std::ffi::CString;
    let Ok(c) = CString::new(path) else {
        return (0.0, 0.0);
    };
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return (0.0, 0.0);
    }
    let frsize = st.f_frsize as f64;
    (st.f_bavail as f64 * frsize, st.f_blocks as f64 * frsize)
}

fn absolute_parent(path: &str) -> String {
    let p = Path::new(path);
    let parent = p.parent().unwrap_or(p);
    std::fs::canonicalize(parent)
        .map(|q| q.to_string_lossy().into_owned())
        .unwrap_or_else(|_| parent.to_string_lossy().into_owned())
}

pub fn read() -> GameLibrary {
    let mut games: Vec<Game> = Vec::new();
    let mut libraries: HashMap<String, LibraryInfo> = HashMap::new();
    let mut add_to_library = |path: &str, store: &str, bytes: f64| {
        let e = libraries
            .entry(path.to_string())
            .or_insert_with(|| LibraryInfo {
                path: path.to_string(),
                store: store.to_string(),
                ..Default::default()
            });
        e.size += bytes.max(0.0);
        e.games += 1;
    };

    let is_tool = |name: &str| {
        [
            "Proton",
            "Steam Linux Runtime",
            "Steamworks Common",
            "SteamVR",
        ]
        .iter()
        .any(|p| name.starts_with(p))
    };

    let mut seen_apps: HashSet<String> = HashSet::new();
    for root in steam_roots() {
        let mut libs = vec![root.clone()];
        let folders = vdf_pairs(&read_text(&format!("{root}/steamapps/libraryfolders.vdf")));
        for (k, v) in folders {
            if k == "path" {
                libs.push(v);
            }
        }
        libs.dedup();
        let mut seen_lib = HashSet::new();
        for lib in libs {
            if !seen_lib.insert(lib.clone()) {
                continue;
            }
            let apps = format!("{lib}/steamapps");
            let mut manifests: Vec<String> = std::fs::read_dir(&apps)
                .map(|rd| {
                    rd.flatten()
                        .filter_map(|e| e.file_name().into_string().ok())
                        .filter(|n| n.starts_with("appmanifest_") && n.ends_with(".acf"))
                        .collect()
                })
                .unwrap_or_default();
            manifests.sort();
            for acf in manifests {
                let m = vdf_map(&read_text(&format!("{apps}/{acf}")));
                let Some(id) = m.get("appid").cloned() else {
                    continue;
                };
                if id.is_empty() || !seen_apps.insert(id.clone()) {
                    continue;
                }
                let name = m.get("name").cloned().unwrap_or_else(|| id.clone());
                let bytes: f64 = m
                    .get("SizeOnDisk")
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                let lib_path = std::fs::canonicalize(&lib)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| lib.clone());
                add_to_library(&lib_path, "steam", bytes);
                games.push(Game {
                    id: id.clone(),
                    kind: if is_tool(&name) { "tool" } else { "game" }.into(),
                    name,
                    store: "steam".into(),
                    size: bytes,
                    library: lib_path,
                    profile: read_profile(&id),
                });
            }
        }
    }

    let heroic = home(".var/app/com.heroicgameslauncher.hgl/config/heroic");
    let epic_text = read_text(&format!(
        "{heroic}/legendaryConfig/legendary/installed.json"
    ));
    if let Ok(Value::Object(epic)) = serde_json::from_str::<Value>(&epic_text) {
        for (id, g) in epic {
            let path = g["install_path"].as_str().unwrap_or("").to_string();
            let bytes = parse_size(&g["install_size"]);
            let lib = absolute_parent(&path);
            add_to_library(&lib, "epic", bytes);
            let name = g["title"].as_str().unwrap_or(&id).to_string();
            games.push(Game {
                id,
                name,
                store: "epic".into(),
                kind: "game".into(),
                size: bytes,
                library: lib,
                profile: Profile::default(),
            });
        }
    }
    let gog_text = read_text(&format!("{heroic}/gog_store/installed.json"));
    if let Ok(v) = serde_json::from_str::<Value>(&gog_text) {
        for g in v["installed"].as_array().into_iter().flatten() {
            let path = g["install_path"].as_str().unwrap_or("").to_string();
            let bytes = parse_size(&g["install_size"]);
            let lib = absolute_parent(&path);
            add_to_library(&lib, "gog", bytes);
            let name = Path::new(path.trim_end_matches('/'))
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            games.push(Game {
                id: g["appName"].as_str().unwrap_or("").to_string(),
                name,
                store: "gog".into(),
                kind: "game".into(),
                size: bytes,
                library: lib,
                profile: Profile::default(),
            });
        }
    }

    games.sort_by(|a, b| {
        b.size
            .partial_cmp(&a.size)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut libs: Vec<LibraryInfo> = libraries.into_values().collect();
    libs.sort_by(|a, b| a.path.cmp(&b.path));
    for lib in &mut libs {
        let (free, total) = disk_space(&lib.path);
        lib.free = free;
        lib.total = total;
    }
    GameLibrary {
        games,
        libraries: libs,
    }
}

pub fn save_profile(id: &str, name: &str, power: &str, scheduler: &str) -> bool {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let dir = profile_dir();
    let path = format!("{dir}/{id}.conf");
    if power.is_empty() && scheduler.is_empty() {
        if std::fs::remove_file(&path).is_err() && Path::new(&path).exists() {
            return false;
        }
        return true;
    }
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let clean = name.replace('\n', "");
    let body = format!(
        "# Asima Gaming: this game's profile, applied while it runs (asimaos-game-profiles).\n\
         NAME={clean}\nPOWER={power}\nSCHEDULER={scheduler}\n"
    );
    std::fs::write(&path, body).is_ok()
}

pub fn demo() -> GameLibrary {
    let home_steam = "/home/asha/.var/app/com.valvesoftware.Steam/.local/share/Steam";
    let games_dir = "/run/media/asha/Games/SteamLibrary";
    let game = |id: &str, name: &str, gb: f64, lib: &str, power: &str, scheduler: &str| Game {
        id: id.into(),
        name: name.into(),
        store: "steam".into(),
        kind: "game".into(),
        size: gb * 1e9,
        library: lib.into(),
        profile: Profile {
            power: power.into(),
            scheduler: scheduler.into(),
        },
    };
    GameLibrary {
        games: vec![
            game(
                "1091500",
                "Cyberpunk 2077",
                71.3,
                games_dir,
                "performance",
                "lavd",
            ),
            game("1245620", "ELDEN RING", 49.6, games_dir, "performance", ""),
            game("1086940", "Baldur's Gate 3", 128.2, home_steam, "", ""),
            game(
                "413150",
                "Stardew Valley",
                0.6,
                home_steam,
                "power-saver",
                "",
            ),
            Game {
                id: "Fortnite".into(),
                name: "Fortnite".into(),
                store: "epic".into(),
                kind: "game".into(),
                size: 33.4e9,
                library: "/home/asha/Games/Heroic".into(),
                profile: Profile::default(),
            },
            Game {
                id: "1493710".into(),
                name: "Proton Experimental".into(),
                store: "steam".into(),
                kind: "tool".into(),
                size: 1.2e9,
                library: home_steam.into(),
                profile: Profile::default(),
            },
        ],
        libraries: vec![
            LibraryInfo {
                path: home_steam.into(),
                store: "steam".into(),
                size: 130.0e9,
                games: 3,
                free: 412e9,
                total: 1000e9,
            },
            LibraryInfo {
                path: games_dir.into(),
                store: "steam".into(),
                size: 120.9e9,
                games: 2,
                free: 820e9,
                total: 2000e9,
            },
            LibraryInfo {
                path: "/home/asha/Games/Heroic".into(),
                store: "epic".into(),
                size: 33.4e9,
                games: 1,
                free: 412e9,
                total: 1000e9,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vdf_pairs_read_quotes_and_escapes() {
        let pairs = vdf_pairs(
            "\"appid\" \"1091500\"\n\"name\" \"Cyberpunk 2077\"\n\"path\" \"D:\\\\Games\"",
        );
        assert!(pairs.contains(&("appid".into(), "1091500".into())));
        assert!(pairs.contains(&("name".into(), "Cyberpunk 2077".into())));
        assert!(pairs.contains(&("path".into(), "D:\\Games".into())));
    }

    #[test]
    fn heroic_sizes_are_read() {
        assert_eq!(parse_size(&serde_json::json!(42.0)), 42.0);
        assert_eq!(
            parse_size(&serde_json::json!("12.4 GiB")),
            12.4 * 1024f64.powi(3)
        );
        assert_eq!(parse_size(&serde_json::json!("nonsense")), -1.0);
    }

    #[test]
    fn profiles_keep_only_numeric_ids() {
        assert!(!save_profile("Fortnite", "Fortnite", "performance", ""));
    }

    #[test]
    fn demo_library_has_games_and_libraries() {
        let l = demo();
        assert_eq!(l.games.len(), 6);
        assert_eq!(l.games[0].name, "Cyberpunk 2077");
        assert_eq!(l.libraries.len(), 3);
    }
}
