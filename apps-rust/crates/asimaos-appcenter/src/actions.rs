//! Catalog fetching, installed scanning, details, sources, app files, tools and the demo data.

use crate::devtools;
use crate::engine::{
    fetch_json_alt, mark_installed, row_for, save_config, shipped, slug, valid_name, valid_remote,
    Engine, FAUGUS, KALL,
};
use crate::net;
use crate::snapd;
use crate::types::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn run_capture(program: &str, args: &[&str]) -> String {
    if program.is_empty() {
        return String::new();
    }
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env("PATH", devtools::tool_path())
        .env("HOMEBREW_NO_ANALYTICS", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    cmd.output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn json_item(o: &Value) -> Item {
    Item::new(
        "flatpak",
        o["app_id"].as_str().unwrap_or(""),
        o["name"].as_str().unwrap_or(""),
        o["summary"].as_str().unwrap_or(""),
        o["icon"].as_str().unwrap_or(""),
        "",
    )
}

fn snap_item(o: &Value, with_icon: bool) -> Item {
    let mut icon = String::new();
    if with_icon {
        for m in o["media"].as_array().into_iter().flatten() {
            if m["type"].as_str() == Some("icon") {
                icon = m["url"].as_str().unwrap_or("").to_string();
                break;
            }
        }
    }
    let mut it = Item::new(
        "snap",
        o["name"].as_str().unwrap_or(""),
        o["title"].as_str().unwrap_or(""),
        o["summary"].as_str().unwrap_or(""),
        &icon,
        o["version"].as_str().unwrap_or(""),
    );
    it.classic = o["confinement"].as_str() == Some("classic");
    it
}

impl Engine {
    pub(crate) fn installed_items(&self, kind: &str) -> Vec<Item> {
        self.installed
            .iter()
            .find(|r| r.kind == kind)
            .map(|r| r.items.clone())
            .unwrap_or_default()
    }

    pub(crate) fn spawn_browse(&mut self, kind: &str, gen: u64) {
        let tx = self.tx.clone();
        let cats = self.cats();
        let purpose = self.purpose.clone();
        let kind_s = kind.to_string();
        if kind == "windows" && purpose == "games" {
            let items = self.installed_items(kind);
            self.set_row(kind, items, "ready", "");
            return;
        }
        if !matches!(kind, "flatpak" | "snap" | "appimage") {
            let items = self.installed_items(kind);
            self.set_row(kind, items, "ready", "");
            return;
        }
        let installed_snapshot = self.installed_items(kind);
        let _ = installed_snapshot;
        std::thread::spawn(move || {
            let (items, state, message): (Vec<Item>, &str, String) = match kind_s.as_str() {
                "flatpak" => {
                    let cat = match purpose.as_str() {
                        "games" => "Game",
                        "graphics" => "Graphics",
                        "media" => "AudioVideo",
                        "office" => "Office",
                        "internet" => "Network",
                        "development" => "Development",
                        "education" => "Education",
                        "system" => "Utility",
                        _ => "",
                    };
                    let url = if purpose == "all" {
                        format!(
                            "{}/collection/popular?page=1&per_page=30",
                            shipped("flathub")
                        )
                    } else {
                        format!(
                            "{}/collection/category/{cat}?page=1&per_page=30",
                            shipped("flathub")
                        )
                    };
                    let (d, ok) = fetch_json_alt(&url, 12, None, &cats);
                    let mut items: Vec<Item> = d["hits"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(json_item)
                        .collect();
                    if !ok && items.is_empty() {
                        (
                            Vec::new(),
                            "error",
                            "Flathub can't be reached right now.".into(),
                        )
                    } else {
                        items.truncate(30);
                        (items, "ready", String::new())
                    }
                }
                "snap" => {
                    let section = match purpose.as_str() {
                        "games" => "games",
                        "graphics" => "art-and-design",
                        "media" => "photo-and-video",
                        "office" => "productivity",
                        "internet" => "social",
                        "development" => "development",
                        "education" => "education",
                        "system" => "utilities",
                        _ => "featured",
                    };
                    let r = snapd::request("GET", &format!("/v2/find?section={section}"), None);
                    if r.is_null() {
                        (
                            Vec::new(),
                            "error",
                            "The Snap Store can't be reached right now.".into(),
                        )
                    } else {
                        let mut items: Vec<Item> = r["result"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|o| snap_item(o, true))
                            .collect();
                        items.truncate(30);
                        (items, "ready", String::new())
                    }
                }
                "appimage" => {
                    let cat = match purpose.as_str() {
                        "games" => "Game",
                        "graphics" => "Graphics",
                        "media" => "AudioVideo",
                        "office" => "Office",
                        "internet" => "Network",
                        "development" => "Development",
                        "education" => "Education",
                        "system" => "Utility",
                        _ => "",
                    };
                    let (d, ok) = fetch_json_alt(
                        &format!("{}/feed.json", shipped("appimage")),
                        24,
                        None,
                        &cats,
                    );
                    let mut items = Vec::new();
                    for o in d["items"].as_array().into_iter().flatten() {
                        let mut repo = String::new();
                        for l in o["links"].as_array().into_iter().flatten() {
                            if l["type"].as_str() == Some("GitHub") {
                                repo = l["url"].as_str().unwrap_or("").to_string();
                            }
                        }
                        if repo.is_empty() {
                            continue;
                        }
                        let categories: Vec<String> = o["categories"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect();
                        if !cat.is_empty() && !categories.contains(&cat.to_string()) {
                            continue;
                        }
                        let name = o["name"].as_str().unwrap_or("");
                        let desc = o["description"].as_str().unwrap_or("");
                        let summary = desc.split('.').next().unwrap_or(desc).to_string();
                        let icon = o["icons"]
                            .as_array()
                            .and_then(|a| a.first())
                            .and_then(|v| v.as_str())
                            .map(|i| format!("{}/database/{i}", shipped("appimage")))
                            .unwrap_or_default();
                        let mut it = Item::new("appimage", name, name, &summary, &icon, "");
                        it.repo = repo;
                        it.categories = categories;
                        items.push(it);
                        if items.len() >= 30 {
                            break;
                        }
                    }
                    if !ok && items.is_empty() {
                        (
                            Vec::new(),
                            "error",
                            "AppImageHub can't be reached right now.".into(),
                        )
                    } else {
                        (items, "ready", String::new())
                    }
                }
                _ => (Vec::new(), "ready", String::new()),
            };
            let _ = tx.send(Ev::Rows {
                generation: gen,
                kind: kind_s,
                items,
                state: state.to_string(),
                message,
            });
        });
    }

    pub(crate) fn spawn_search(&mut self, kind: &str, gen: u64) {
        let text = self.query.clone();
        let tx = self.tx.clone();
        let cats = self.cats();
        let kind_s = kind.to_string();
        let by_name = |kind: &str, text: &str, summary: &str| -> Vec<Item> {
            if valid_name(text) {
                vec![Item::new(kind, text, text, summary, "", "")]
            } else {
                Vec::new()
            }
        };
        if kind == "go" {
            let items = if text.contains('/') {
                by_name("go", &text, "Go module: installed with go install …@latest")
            } else {
                Vec::new()
            };
            self.set_row(
                kind,
                items,
                "ready",
                "Type a module path, for example golang.org/x/tools/gopls.",
            );
            return;
        }
        if kind == "containers" {
            let items = by_name(
                "containers",
                &text,
                "Installed from the container's own packages, and added to your menu or terminal",
            );
            self.set_row(kind, items, "ready", "");
            return;
        }
        if !matches!(
            kind,
            "flatpak"
                | "snap"
                | "appimage"
                | "android"
                | "node"
                | "rust"
                | "python"
                | "conda"
                | "homebrew"
                | "nix"
        ) {
            self.set_row(kind, Vec::new(), "ready", "");
            return;
        }
        std::thread::spawn(move || {
            let q = percent_encode(&text);
            let items: Vec<Item> = match kind_s.as_str() {
                "flatpak" => {
                    let body = json!({"query": text, "filters": []}).to_string();
                    let (d, _) = fetch_json_alt(
                        &format!("{}/search", shipped("flathub")),
                        1,
                        Some(&body),
                        &cats,
                    );
                    let mut v: Vec<Item> = d["hits"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(json_item)
                        .collect();
                    v.truncate(30);
                    v
                }
                "snap" => {
                    let r = snapd::request("GET", &format!("/v2/find?q={q}"), None);
                    let mut v: Vec<Item> = r["result"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|o| snap_item(o, true))
                        .collect();
                    v.truncate(30);
                    v
                }
                "appimage" => {
                    let (d, _) = fetch_json_alt(
                        &format!("{}/feed.json", shipped("appimage")),
                        24,
                        None,
                        &cats,
                    );
                    let mut v = Vec::new();
                    for o in d["items"].as_array().into_iter().flatten() {
                        let name = o["name"].as_str().unwrap_or("");
                        let desc = o["description"].as_str().unwrap_or("");
                        let mut repo = String::new();
                        for l in o["links"].as_array().into_iter().flatten() {
                            if l["type"].as_str() == Some("GitHub") {
                                repo = l["url"].as_str().unwrap_or("").to_string();
                            }
                        }
                        if repo.is_empty()
                            || (!name.to_lowercase().contains(&text.to_lowercase())
                                && !desc.to_lowercase().contains(&text.to_lowercase()))
                        {
                            continue;
                        }
                        let summary = desc.split('.').next().unwrap_or(desc).to_string();
                        let icon = o["icons"]
                            .as_array()
                            .and_then(|a| a.first())
                            .and_then(|v| v.as_str())
                            .map(|i| format!("{}/database/{i}", shipped("appimage")))
                            .unwrap_or_default();
                        let mut it = Item::new("appimage", name, name, &summary, &icon, "");
                        it.repo = repo;
                        v.push(it);
                        if v.len() >= 30 {
                            break;
                        }
                    }
                    v
                }
                "android" => {
                    let (d, _) = fetch_json_alt(
                        &format!("{}/api/search_apps?lang=en&q={q}", shipped("fdroid-search")),
                        6,
                        None,
                        &cats,
                    );
                    let mut v: Vec<Item> = d["apps"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|o| {
                            let pkg = o["url"]
                                .as_str()
                                .unwrap_or("")
                                .rsplit('/')
                                .next()
                                .unwrap_or("");
                            Item::new(
                                "android",
                                pkg,
                                o["name"].as_str().unwrap_or(""),
                                o["summary"].as_str().unwrap_or(""),
                                o["icon"].as_str().unwrap_or(""),
                                "",
                            )
                        })
                        .collect();
                    v.truncate(30);
                    v
                }
                "node" => {
                    let (d, _) = fetch_json_alt(
                        &format!("{}/-/v1/search?size=20&text={q}", shipped("npm")),
                        6,
                        None,
                        &cats,
                    );
                    d["objects"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|v| {
                            let p = &v["package"];
                            Item::new(
                                "node",
                                p["name"].as_str().unwrap_or(""),
                                p["name"].as_str().unwrap_or(""),
                                p["description"].as_str().unwrap_or(""),
                                "",
                                p["version"].as_str().unwrap_or(""),
                            )
                        })
                        .collect()
                }
                "rust" => {
                    let (d, _) = fetch_json_alt(
                        &format!("{}/api/v1/crates?per_page=20&q={q}", shipped("crates")),
                        6,
                        None,
                        &cats,
                    );
                    d["crates"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|c| {
                            Item::new(
                                "rust",
                                c["name"].as_str().unwrap_or(""),
                                c["name"].as_str().unwrap_or(""),
                                c["description"].as_str().unwrap_or(""),
                                "",
                                c["max_version"].as_str().unwrap_or(""),
                            )
                        })
                        .collect()
                }
                "python" => {
                    let (d, ok) = fetch_json_alt(
                        &format!("{}/pypi/{q}/json", shipped("pypi")),
                        6,
                        None,
                        &cats,
                    );
                    let info = &d["info"];
                    if ok && info.as_object().is_some_and(|o| !o.is_empty()) {
                        vec![Item::new(
                            "python",
                            info["name"].as_str().unwrap_or(""),
                            info["name"].as_str().unwrap_or(""),
                            info["summary"].as_str().unwrap_or(""),
                            "",
                            info["version"].as_str().unwrap_or(""),
                        )]
                    } else {
                        Vec::new()
                    }
                }
                "conda" => {
                    let (d, _) = fetch_json_alt(
                        &format!("{}/search?type=conda&name={q}", shipped("anaconda")),
                        6,
                        None,
                        &cats,
                    );
                    let mut seen = HashSet::new();
                    let mut v = Vec::new();
                    for p in d.as_array().into_iter().flatten() {
                        let name = p["name"].as_str().unwrap_or("");
                        if p["owner"].as_str() != Some("conda-forge")
                            || !seen.insert(name.to_string())
                        {
                            continue;
                        }
                        v.push(Item::new(
                            "conda",
                            name,
                            name,
                            p["summary"].as_str().unwrap_or(""),
                            "",
                            "",
                        ));
                        if v.len() >= 20 {
                            break;
                        }
                    }
                    v
                }
                "homebrew" => {
                    let (d, ok) = fetch_json_alt(
                        &format!("{}/api/formula/{q}.json", shipped("homebrew")),
                        6,
                        None,
                        &cats,
                    );
                    if ok && d.as_object().is_some_and(|o| !o.is_empty()) {
                        vec![Item::new(
                            "homebrew",
                            d["name"].as_str().unwrap_or(""),
                            d["name"].as_str().unwrap_or(""),
                            d["desc"].as_str().unwrap_or(""),
                            "",
                            d["versions"]["stable"].as_str().unwrap_or(""),
                        )]
                    } else {
                        Vec::new()
                    }
                }
                "nix" => {
                    let prog = devtools::program("nix");
                    let out = run_capture(&prog, &["search", "nixpkgs", &text, "--json"]);
                    let mut v = Vec::new();
                    if let Ok(Value::Object(all)) = serde_json::from_str::<Value>(&out) {
                        for (key, o) in all {
                            let attr = key.split('.').nth(2).unwrap_or("").to_string();
                            v.push(Item::new(
                                "nix",
                                &attr,
                                o["pname"].as_str().unwrap_or(""),
                                o["description"].as_str().unwrap_or(""),
                                "",
                                o["version"].as_str().unwrap_or(""),
                            ));
                            if v.len() >= 30 {
                                break;
                            }
                        }
                    }
                    v
                }
                _ => Vec::new(),
            };
            let _ = tx.send(Ev::Rows {
                generation: gen,
                kind: kind_s,
                items,
                state: "ready".into(),
                message: String::new(),
            });
        });
    }

    pub fn refresh_installed(&mut self) {
        if self.demo {
            return;
        }
        for kind in KALL {
            let tx = self.tx.clone();
            let kind_s = kind.to_string();
            let ready = crate::engine::ready(kind, false);
            std::thread::spawn(move || {
                let (items, tools) = collect_installed(&kind_s, ready);
                let _ = tx.send(Ev::Installed {
                    kind: kind_s,
                    items,
                    tools,
                });
            });
        }
    }

    pub fn open(&mut self, it: &Item) {
        let kind = it.kind.as_str();
        let id = it.id.as_str();
        let started = if self.demo {
            false
        } else {
            match kind {
                "flatpak" => Command::new("flatpak")
                    .args(["run", id])
                    .stdin(Stdio::null())
                    .spawn()
                    .is_ok(),
                "snap" => Command::new("snap")
                    .args(["run", id])
                    .stdin(Stdio::null())
                    .spawn()
                    .is_ok(),
                "appimage" => Command::new(&it.file).spawn().is_ok(),
                "android" => Command::new("waydroid")
                    .args(["app", "launch", id])
                    .spawn()
                    .is_ok(),
                "windows" => Command::new("flatpak")
                    .args(["run", FAUGUS])
                    .spawn()
                    .is_ok(),
                "containers" => {
                    if id == "junest" {
                        open_terminal(
                            &[format!(
                                "{}/.local/share/junest/bin/junest",
                                devtools::home()
                            )],
                            true,
                        )
                    } else {
                        open_terminal(
                            &[devtools::program("containers"), "enter".into(), id.into()],
                            true,
                        )
                    }
                }
                _ => open_terminal(
                    &[
                        "sh".into(),
                        "-c".into(),
                        "echo \"$0 --help\"; \"$0\" --help".into(),
                        id.into(),
                    ],
                    true,
                ),
            }
        };
        if !started {
            self.toasts
                .push((format!("Opens {}.", it.name), "info".into()));
        }
    }

    pub fn set_up(&mut self, kind: &str) {
        self.set_up_flow(kind);
    }

    pub fn open_setup(&mut self, kind: &str) {
        let title = row_for(kind).title;
        let title = if title.is_empty() {
            "This kind of software".to_string()
        } else {
            title
        };
        let page = match kind {
            "android" => "android",
            "windows" => "windows",
            "containers" => "containers",
            _ => "tools",
        };
        let started = !self.demo
            && Command::new("asimaos-setup-asima")
                .args(["--page", page])
                .stdin(Stdio::null())
                .spawn()
                .is_ok();
        if started {
            self.toasts.push((
                format!("{title} is set up in Asima Setup, which opens now."),
                "info".into(),
            ));
        } else {
            self.toasts
                .push((format!("{title} is set up in Asima Setup."), "info".into()));
        }
    }

    pub fn tool(&mut self, kind: &str, t: &str) {
        if self.demo {
            self.toasts.push(("Done.".into(), "ok".into()));
            return;
        }
        if kind == "flatpak" && t == "unused" {
            self.enqueue(JobPlan {
                kind: kind.into(),
                title: "Removing unused runtimes".into(),
                done: "Unused Flatpak runtimes removed.".into(),
                failed: "Cleaning up Flatpak failed.".into(),
                action: String::new(),
                pending_key: String::new(),
                set_up: false,
                steps: vec![Step::Cmd {
                    title: "Removing unused runtimes".into(),
                    program: "flatpak".into(),
                    args: vec!["uninstall".into(), "--unused".into(), "-y".into()],
                    flatpak: true,
                }],
            });
        } else if kind == "flatpak" && t == "repair" {
            self.enqueue(JobPlan {
                kind: kind.into(),
                title: "Repairing your Flatpak apps".into(),
                done: "Your Flatpak apps are checked and repaired.".into(),
                failed: "Repairing failed.".into(),
                action: String::new(),
                pending_key: String::new(),
                set_up: false,
                steps: vec![Step::Cmd {
                    title: "Checking your own apps".into(),
                    program: "flatpak".into(),
                    args: vec!["repair".into(), "--user".into()],
                    flatpak: true,
                }],
            });
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let out = crate::sysbus::call_maintenance("RepairFlatpak", None);
                match out {
                    Ok(_) => {
                        let _ = tx.send(Ev::Toast {
                            message: "The apps installed for everyone are checked and repaired."
                                .into(),
                            tone: "ok".into(),
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(Ev::Toast {
                            message: format!("Repairing failed: {e}"),
                            tone: "error".into(),
                        });
                    }
                }
            });
            self.toasts.push((
                "Repairing the apps installed for everyone… this can take a few minutes.".into(),
                "info".into(),
            ));
        } else if kind == "appimage" && t == "cleanup" {
            let mut n = 0;
            for it in self.installed_items("appimage") {
                if !it.missing {
                    continue;
                }
                if !it.entry.is_empty() {
                    let _ = std::fs::remove_file(&it.entry);
                }
                let icon = it.icon.strip_prefix("file://").unwrap_or(&it.icon);
                if !icon.is_empty() {
                    let _ = std::fs::remove_file(icon);
                }
                n += 1;
            }
            let msg = if n > 0 {
                format!("{n} menu entries without their AppImage removed.")
            } else {
                "Nothing to clean up.".to_string()
            };
            self.toasts.push((msg, "ok".into()));
            self.refresh_installed();
        } else if kind == "nix" && t == "garbage" {
            self.enqueue(JobPlan {
                kind: kind.into(),
                title: "Freeing up space".into(),
                done: "Old program versions are removed.".into(),
                failed: "Cleaning up failed.".into(),
                action: String::new(),
                pending_key: String::new(),
                set_up: false,
                steps: vec![Step::Cmd {
                    title: "Removing program versions older than 30 days".into(),
                    program: "nix-collect-garbage".into(),
                    args: vec!["--delete-older-than".into(), "30d".into()],
                    flatpak: false,
                }],
            });
        } else if kind == "android" && t == "launch" {
            let _ = Command::new("waydroid").arg("show-full-ui").spawn();
        } else if kind == "android" && t == "stop" {
            let _ = Command::new("waydroid").args(["session", "stop"]).spawn();
            self.toasts.push((
                "Android is stopped. It starts again when you open an Android app.".into(),
                "ok".into(),
            ));
        } else if kind == "android" && t == "fdroid" {
            let it = Item::new("android", "org.fdroid.fdroid", "F-Droid", "", "", "");
            self.install(&it);
        } else if kind == "android" && t == "removeandroid" {
            let _ = Command::new("waydroid").args(["session", "stop"]).status();
            self.enqueue(JobPlan {
                kind: kind.into(),
                title: "Removing Android and its apps".into(),
                done: "Android and its apps are removed.".into(),
                failed: "Android could not be removed.".into(),
                action: String::new(),
                pending_key: String::new(),
                set_up: false,
                steps: vec![Step::Unit {
                    title: "Removing Android and its apps".into(),
                    unit: "asimaos-android-remove.service".into(),
                }],
            });
        } else if kind == "windows" && t == "faugus" {
            let _ = Command::new("flatpak").args(["run", FAUGUS]).spawn();
        }
    }

    pub fn free_up_space(&mut self) {
        if self.demo {
            self.toasts.push((
                "Space freed: unused runtimes, old program versions and leftovers removed.".into(),
                "ok".into(),
            ));
            return;
        }
        let mut steps = Vec::new();
        if crate::engine::ready("flatpak", false) {
            steps.push(Step::Cmd {
                title: "Removing Flatpak runtimes no app needs".into(),
                program: "flatpak".into(),
                args: vec!["uninstall".into(), "--unused".into(), "-y".into()],
                flatpak: true,
            });
        }
        if crate::engine::ready("nix", false) {
            steps.push(Step::Cmd {
                title: "Removing Nix program versions older than 30 days".into(),
                program: "nix-collect-garbage".into(),
                args: vec!["--delete-older-than".into(), "30d".into()],
                flatpak: false,
            });
        }
        let mut leftovers: Vec<String> = Vec::new();
        for it in self.installed_items("appimage") {
            if it.missing {
                leftovers.push(it.entry.clone());
                let icon = it
                    .icon
                    .strip_prefix("file://")
                    .unwrap_or(&it.icon)
                    .to_string();
                if !icon.is_empty() {
                    leftovers.push(icon);
                }
            }
        }
        let cache = devtools::cache();
        if let Ok(rd) = std::fs::read_dir(&cache) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.ends_with(".apk")
                    || name.ends_with(".part")
                    || name == "rustup-init"
                    || name.ends_with(".sh")
                    || (name.contains(".tar."))
                {
                    leftovers.push(e.path().to_string_lossy().into_owned());
                }
            }
        }
        steps.push(Step::Action {
            title: "Removing leftovers of AppImages and downloads".into(),
            action: Action::RemoveFiles { paths: leftovers },
        });
        steps.push(Step::Action {
            title: "Removing kept AppImages".into(),
            action: Action::RemoveDir {
                path: format!("{}/.previous", devtools::apps_dir()),
            },
        });
        self.enqueue(JobPlan {
            kind: "flatpak".into(),
            title: "Freeing up space".into(),
            done: "Space freed: unused runtimes, old program versions and leftovers are gone."
                .into(),
            failed: "Freeing up space didn't finish.".into(),
            action: String::new(),
            pending_key: String::new(),
            set_up: false,
            steps,
        });
    }

    pub fn open_file(&mut self, path: &str) {
        let path = path.strip_prefix("file://").unwrap_or(path);
        let p = Path::new(path);
        let suffix = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let (kind, what, detail) = match suffix.as_str() {
            "flatpakref" => (
                "flatpak",
                "A Flatpak app from its own site",
                "Installs the app this file points to, sandboxed, for everyone on this computer.",
            ),
            "flatpak" => (
                "flatpak",
                "A Flatpak app in one file",
                "Installs the app from this file, sandboxed. It updates from its own site, if it names one.",
            ),
            "snap" => (
                "snap",
                "A snap",
                "Installed from this file, it isn't checked by the Snap Store and doesn't update by itself. Install only snaps you trust.",
            ),
            "appimage" => (
                "appimage",
                "An AppImage",
                "Moves to your Applications folder and appears in the app menu. It runs without a sandbox: only open AppImages you trust.",
            ),
            "apk" => (
                "android",
                "An Android app",
                if crate::engine::ready("android", false) {
                    "Installs it in Android (Waydroid); it then appears in your app menu."
                } else {
                    "Android needs to be set up first (Installed → Android)."
                },
            ),
            "exe" | "msi" => (
                "windows",
                "A Windows program",
                if crate::engine::ready("windows", false) {
                    "Runs it in Faugus Launcher (Proton). Not every Windows program works."
                } else {
                    "Windows programs need Faugus Launcher: set it up in Asima Setup first."
                },
            ),
            _ => ("", "", ""),
        };
        let exists = p.is_file();
        let size = std::fs::metadata(p).map(|m| m.len() as f64).unwrap_or(0.0);
        let problem = if !exists {
            "The file can't be found.".to_string()
        } else if kind.is_empty() {
            "This kind of file isn't an app Asima App Center knows.".into()
        } else {
            String::new()
        };
        self.file = FileInfo {
            path: p
                .canonicalize()
                .map(|c| c.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string()),
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            kind: kind.into(),
            title: what.into(),
            detail: detail.into(),
            size,
            ok: exists && !kind.is_empty(),
            problem,
        };
    }

    pub fn open_dropped(&mut self, url: &str) {
        self.open_file(url.strip_prefix("file://").unwrap_or(url));
    }

    pub fn install_file(&mut self, as_command: bool) {
        let f = self.file.clone();
        if !f.ok {
            return;
        }
        if self.demo {
            self.toasts
                .push((format!("{} is installed.", f.name), "ok".into()));
            return;
        }
        let suffix = Path::new(&f.path)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let title = format!("Installing {}", f.name);
        let run = |program: &str, args: &[&str]| Step::Cmd {
            title: title.clone(),
            program: program.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
            flatpak: program == "flatpak",
        };
        let steps: Vec<Step> = match suffix.as_str() {
            "flatpakref" => vec![run(
                "flatpak",
                &["install", "--system", "-y", "--from", &f.path],
            )],
            "flatpak" => vec![run(
                "flatpak",
                &["install", "--system", "-y", "--bundle", &f.path],
            )],
            "snap" => vec![run("pkexec", &["snap", "install", "--dangerous", &f.path])],
            "apk" => vec![run("waydroid", &["app", "install", &f.path])],
            _ if f.kind == "windows" => vec![run(
                "flatpak",
                &["run", "--file-forwarding", FAUGUS, "@@", &f.path, "@@"],
            )],
            _ if f.kind == "appimage" => {
                let base = Path::new(&f.path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let s = slug(&base);
                let dest = format!("{}/{s}.AppImage", devtools::apps_dir());
                let name = Path::new(&f.name)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| f.name.clone());
                vec![Step::Action {
                    title: format!("Adding {} to your apps", f.name),
                    action: Action::PlaceAppImage {
                        src: f.path.clone(),
                        dest,
                        slug: s,
                        title: name,
                        as_command,
                    },
                }]
            }
            _ => Vec::new(),
        };
        if (f.kind == "android" || f.kind == "windows") && !crate::engine::ready(&f.kind, false) {
            self.open_setup(&f.kind);
            return;
        }
        self.enqueue(JobPlan {
            kind: f.kind.clone(),
            title,
            done: format!("{} is installed.", f.name),
            failed: format!("{} could not be installed.", f.name),
            action: String::new(),
            pending_key: String::new(),
            set_up: false,
            steps,
        });
    }

    pub fn open_url(&mut self, url: &str) {
        let _ = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .spawn();
    }

    pub fn open_updater(&mut self) {
        if self.demo
            || !Command::new("asimaos-updater")
                .stdin(Stdio::null())
                .spawn()
                .is_ok()
        {
            self.toasts
                .push(("Opens Asima Updater.".into(), "info".into()));
        }
    }

    pub fn caches_in_memory(&self) -> bool {
        self.caches_in_memory_flag()
    }

    pub fn set_caches_in_memory(&mut self, on: bool) {
        if self.demo {
            self.demo_caches = on;
            return;
        }
        self.config.insert(
            "caches_in_memory".into(),
            if on { "true" } else { "false" }.into(),
        );
        save_config(&self.config);
        self.caches_memory = on;
        self.apply_caches(on);
        self.toasts.push((
            if on {
                "Apps keep their caches in memory from their next start.".into()
            } else {
                "Apps keep their caches on the disk again from their next start.".into()
            },
            "ok".into(),
        ));
    }

    pub(crate) fn apply_caches(&self, on: bool) {
        if self.demo {
            return;
        }
        let uid = unsafe { libc::getuid() };
        if on && !Path::new(&format!("/run/asimaos/appcache/{uid}")).is_dir() {
            return;
        }
        let keep_on_disk = [
            "com.valvesoftware.Steam",
            "com.heroicgameslauncher.hgl",
            "net.lutris.Lutris",
            FAUGUS,
            "org.prismlauncher.PrismLauncher",
        ];
        for it in self.installed_items("flatpak") {
            if keep_on_disk.contains(&it.id.as_str()) || !valid_name(&it.id) {
                continue;
            }
            let cache = format!("/run/asimaos/appcache/{uid}/{}", it.id);
            let override_file = format!("{}/flatpak/overrides/{}", devtools::share(), it.id);
            if on {
                if let Ok(text) = std::fs::read_to_string(&override_file) {
                    if text.contains(&format!("XDG_CACHE_HOME={cache}")) {
                        continue;
                    }
                }
            }
            let args: Vec<String> = if on {
                vec![
                    "override".into(),
                    "--user".into(),
                    format!("--env=XDG_CACHE_HOME={cache}"),
                    format!("--filesystem={cache}:create"),
                    it.id.clone(),
                ]
            } else {
                vec![
                    "override".into(),
                    "--user".into(),
                    "--unset-env=XDG_CACHE_HOME".into(),
                    format!("--nofilesystem={cache}"),
                    it.id.clone(),
                ]
            };
            let _ = Command::new("flatpak")
                .args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }

    pub fn keep_previous_app_images(&self) -> bool {
        self.keep_previous
    }

    pub fn set_keep_previous_app_images(&mut self, on: bool) {
        self.keep_previous = on;
        self.config.insert(
            "appimage_keep_previous".into(),
            if on { "true" } else { "false" }.into(),
        );
        save_config(&self.config);
    }

    pub fn show_details(&mut self, item: &Item) {
        self.details = Details {
            id: item.id.clone(),
            kind: item.kind.clone(),
            item: item.clone(),
            name: item.name.clone(),
            icon: item.icon.clone(),
            summary: item.summary.clone(),
            version: item.version.clone(),
            loading: item.kind == "flatpak",
            ..Default::default()
        };
        if item.kind != "flatpak" || item.id.is_empty() {
            return;
        }
        if self.demo {
            self.details.developer = "KDE".into();
            self.details.description = vec![
                "A sample app's description, as Flathub has it: what it does, in a few paragraphs."
                    .into(),
                "Each paragraph stands on its own, and lists become lines.".into(),
            ];
            self.details.license = "GPL-3.0-or-later".into();
            self.details.homepage = "https://kde.org".into();
            self.details.download_size = 98.0e6;
            self.details.installed_size = 312.0e6;
            self.details.rating = Some(Rating {
                average: 4.4,
                total: 812,
            });
            let perms = json!({
                "shared": ["network", "ipc"],
                "sockets": ["wayland", "fallback-x11", "pulseaudio"],
                "devices": ["dri"],
                "filesystems": ["xdg-documents", "xdg-pictures"]
            });
            self.details.permissions = apply_permissions(&perms);
            self.details.loading = false;
            return;
        }
        let id = item.id.clone();
        let base = self.url_for("flathub");
        let tx = self.tx.clone();
        let cats = self.cats();
        std::thread::spawn(move || {
            let (d, _) = fetch_json_alt(
                &format!("{}/appstream/{id}", shipped("flathub")),
                24,
                None,
                &cats,
            );
            let paragraphs: Vec<String> = strip_html2(d["description"].as_str().unwrap_or(""))
                .split('\n')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
            let mut shots = Vec::new();
            for s in d["screenshots"].as_array().into_iter().flatten() {
                if let Some(url) = pick_screenshot(s) {
                    shots.push(url);
                }
                if shots.len() >= 8 {
                    break;
                }
            }
            let license = d["project_license"].as_str().unwrap_or("").to_string();
            let developer = d["developer_name"]
                .as_str()
                .or_else(|| d["developer"]["name"].as_str())
                .unwrap_or("")
                .to_string();
            let homepage = d["urls"]["homepage"].as_str().unwrap_or("").to_string();
            let summary = d["summary"].as_str().unwrap_or("").to_string();
            let version = d["releases"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|r| r["version"].as_str())
                .unwrap_or("")
                .to_string();
            let _ = tx.send(Ev::DetailsAppstream {
                id: id.clone(),
                description: paragraphs,
                screenshots: shots,
                license,
                developer,
                homepage,
                summary,
                version,
            });
            let _ = base;
        });
        let tx = self.tx.clone();
        let cats = self.cats();
        let id2 = item.id.clone();
        std::thread::spawn(move || {
            let (s, _) = fetch_json_alt(
                &format!("{}/summary/{id2}", shipped("flathub")),
                24,
                None,
                &cats,
            );
            let download = s["download_size"].as_f64().unwrap_or(-1.0);
            let installed = s["installed_size"].as_f64().unwrap_or(-1.0);
            let perms = apply_permissions(&s["metadata"]["permissions"]);
            let _ = tx.send(Ev::DetailsSummary {
                id: id2,
                download,
                installed,
                permissions: perms,
            });
        });
        let tx = self.tx.clone();
        let cats = self.cats();
        let id3 = item.id.clone();
        std::thread::spawn(move || {
            let (r, _) = fetch_json_alt(
                &format!("{}/1.0/reviews/api/ratings/{id3}", shipped("ratings")),
                24,
                None,
                &cats,
            );
            let mut sum = 0.0;
            let mut count = 0.0;
            for star in 1..=5 {
                let n = r[format!("star{star}")].as_f64().unwrap_or(0.0);
                sum += star as f64 * n;
                count += n;
            }
            let _ = tx.send(Ev::DetailsRatings {
                id: id3,
                average: if count > 0.0 { sum / count } else { 0.0 },
                total: count as i32,
            });
        });
    }

    pub fn close_details(&mut self) {
        self.details = Details::default();
    }

    pub fn open_flatpak_settings(&mut self) {
        let cosmic = desktop_kind() == "cosmic";
        if self.demo {
            self.toasts.push((
                if cosmic {
                    "Opens Flatseal, where the apps' permissions are set.".into()
                } else {
                    "Opens System Settings → Flatpak Permission Settings.".into()
                },
                "info".into(),
            ));
            return;
        }
        let ok = if cosmic {
            Command::new("flatpak")
                .args(["run", "com.github.tchx84.Flatseal"])
                .stdin(Stdio::null())
                .spawn()
                .is_ok()
        } else {
            Command::new("systemsettings")
                .arg("kcm_flatpak")
                .spawn()
                .is_ok()
        };
        if !ok {
            self.toasts.push((
                if cosmic {
                    "Flatseal sets what Flatpak apps may reach. Install it first: search for it here."
                        .into()
                } else {
                    "System Settings couldn't be opened.".into()
                },
                "warn".into(),
            ));
        }
    }

    pub fn clear_history(&mut self) {
        let _ = std::fs::remove_file(history_file());
        self.history.clear();
        self.history_loaded = true;
    }

    pub(crate) fn add_history(&mut self, title: &str, message: &str, ok: bool) {
        if self.demo {
            return;
        }
        let path = history_file();
        if let Some(parent) = Path::new(&path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = json!({"at": now, "title": title, "message": message, "ok": ok}).to_string();
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            use std::io::Write;
            let _ = writeln!(f, "{line}");
        }
        self.history_loaded = false;
    }

    pub fn history_entries(&mut self) -> Vec<HistoryEntry> {
        if self.demo {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let row = |ago: i64, title: &str, message: &str, ok: bool| HistoryEntry {
                when: format_time(now - ago),
                title: title.into(),
                message: message.into(),
                ok,
            };
            return vec![
                row(3600, "Install Krita", "Krita is installed.", true),
                row(
                    86400,
                    "Update 4 Flatpak apps",
                    "Everything is up to date.",
                    true,
                ),
                row(
                    3 * 86400,
                    "Install Faugus Launcher",
                    "Installing Faugus Launcher failed. The download was interrupted.",
                    false,
                ),
                row(9 * 86400, "Remove GIMP", "GIMP is removed.", true),
            ];
        }
        if !self.history_loaded {
            self.history.clear();
            if let Ok(text) = std::fs::read_to_string(history_file()) {
                for line in text.lines() {
                    if let Ok(v) = serde_json::from_str::<Value>(line) {
                        let at = v["at"].as_i64().unwrap_or(0);
                        self.history.push(HistoryEntry {
                            when: format_time(at),
                            title: v["title"].as_str().unwrap_or("").to_string(),
                            message: v["message"].as_str().unwrap_or("").to_string(),
                            ok: v["ok"].as_bool().unwrap_or(false),
                        });
                    }
                }
            }
            self.history.reverse();
            self.history.truncate(200);
            self.history_loaded = true;
        }
        self.history.clone()
    }

    // ─────────────────────────────────────────────────────────────── sources

    pub fn set_source_enabled(&mut self, kind: &str, on: bool) {
        let mut hidden = self.hidden_sources();
        hidden.retain(|k| k != kind);
        if !on {
            hidden.push(kind.to_string());
        }
        self.config
            .insert("hidden_sources".into(), hidden.join(","));
        save_config(&self.config);
        self.load_rows();
    }

    pub fn refresh_sources(&mut self) {
        self.remotes.clear();
        if self.demo {
            self.remotes = vec![
                Remote {
                    name: "flathub".into(),
                    title: "Flathub".into(),
                    url: "https://dl.flathub.org/repo/".into(),
                    installation: "system".into(),
                    enabled: true,
                },
                Remote {
                    name: "flathub-beta".into(),
                    title: "Flathub beta".into(),
                    url: "https://dl.flathub.org/beta-repo/".into(),
                    installation: "user".into(),
                    enabled: false,
                },
            ];
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut remotes = Vec::new();
            if !devtools::find_in_path("flatpak").is_empty() {
                let out = run_capture(
                    "flatpak",
                    &[
                        "remotes",
                        "--show-disabled",
                        "--columns=name,title,url,options",
                    ],
                );
                for line in out.lines().filter(|l| !l.is_empty()) {
                    let f: Vec<&str> = line.split('\t').collect();
                    if f.len() < 4 {
                        continue;
                    }
                    let name = f[0].trim().to_string();
                    let title = if f[1].trim().is_empty() {
                        name.clone()
                    } else {
                        f[1].trim().to_string()
                    };
                    remotes.push(Remote {
                        name,
                        title,
                        url: f[2].trim().to_string(),
                        installation: if f[3].contains("user") {
                            "user".into()
                        } else {
                            "system".into()
                        },
                        enabled: !f[3].contains("disabled"),
                    });
                }
            }
            let _ = tx.send(Ev::Sources { remotes });
        });
    }

    pub fn add_remote(&mut self, name: &str, url: &str) {
        let clean = url.trim();
        let ok_url = clean.starts_with("https://")
            && clean
                .strip_prefix("https://")
                .map(|r| !r.is_empty() && !r.starts_with('/'))
                .unwrap_or(false);
        if !valid_remote(name) || !ok_url {
            self.toasts.push((
                "A source needs a short name (letters, digits, - and .) and an https:// address."
                    .into(),
                "warn".into(),
            ));
            return;
        }
        if self.demo {
            self.toasts.push((format!("{name} is added."), "ok".into()));
            return;
        }
        let mut args: Vec<String> = vec![
            "remote-add".into(),
            "--if-not-exists".into(),
            "--system".into(),
        ];
        if clean.ends_with(".flatpakrepo") {
            args.push("--from".into());
        }
        args.push(name.to_string());
        args.push(clean.to_string());
        let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
        self.enqueue(JobPlan {
            kind: "flatpak".into(),
            title: format!("Adding the source {name}"),
            done: format!("{name} is added: its apps appear in Flatpak's rows."),
            failed: format!("{name} could not be added."),
            action: String::new(),
            pending_key: String::new(),
            set_up: false,
            steps: vec![Step::Cmd {
                title: format!("Adding {name}"),
                program: "flatpak".into(),
                args: args_ref.into_iter().map(String::from).collect(),
                flatpak: true,
            }],
        });
    }

    pub fn remove_remote(&mut self, name: &str, installation: &str) {
        if !valid_remote(name) || (name == "flathub" && installation == "system") {
            return;
        }
        if self.demo {
            self.toasts
                .push((format!("{name} is removed."), "ok".into()));
            return;
        }
        let inst = if installation == "user" {
            "--user"
        } else {
            "--system"
        };
        self.enqueue(JobPlan {
            kind: "flatpak".into(),
            title: format!("Removing the source {name}"),
            done: format!("{name} is removed."),
            failed: format!(
                "{name} could not be removed (apps installed from it must be removed first)."
            ),
            action: String::new(),
            pending_key: String::new(),
            set_up: false,
            steps: vec![Step::Cmd {
                title: format!("Removing {name}"),
                program: "flatpak".into(),
                args: vec!["remote-delete".into(), inst.into(), name.into()],
                flatpak: true,
            }],
        });
    }

    pub fn set_remote_enabled(&mut self, name: &str, installation: &str, on: bool) {
        if !valid_remote(name) || (name == "flathub" && installation == "system") {
            return;
        }
        if self.demo {
            return;
        }
        let inst = if installation == "user" {
            "--user"
        } else {
            "--system"
        };
        self.enqueue(JobPlan {
            kind: "flatpak".into(),
            title: if on {
                format!("Switching {name} on")
            } else {
                format!("Switching {name} off")
            },
            done: if on {
                format!("{name} is on.")
            } else {
                format!("{name} is off: no apps or updates come from it.")
            },
            failed: format!("{name} could not be changed."),
            action: String::new(),
            pending_key: String::new(),
            set_up: false,
            steps: vec![Step::Cmd {
                title: if on {
                    format!("Switching {name} on")
                } else {
                    format!("Switching {name} off")
                },
                program: "flatpak".into(),
                args: vec![
                    "remote-modify".into(),
                    inst.into(),
                    if on { "--enable" } else { "--disable" }.into(),
                    name.into(),
                ],
                flatpak: true,
            }],
        });
    }

    pub fn set_catalogue(&mut self, id: &str, url: &str) {
        let clean = url.trim();
        if clean.is_empty() {
            self.config.remove(&format!("catalogue_{id}"));
            self.config.remove(&format!("catalogue_first_{id}"));
            save_config(&self.config);
            self.toasts.push((
                "Your address is removed; this version's stays.".into(),
                "ok".into(),
            ));
            return;
        }
        if !clean.starts_with("https://") || clean.contains(' ') {
            self.toasts
                .push(("An address must start with https://.".into(), "warn".into()));
            return;
        }
        let trimmed = clean.trim_end_matches('/').to_string();
        self.config.insert(format!("catalogue_{id}"), trimmed);
        save_config(&self.config);
        self.toasts.push((
            "Saved: App Center tries it when this version's address doesn't answer.".into(),
            "ok".into(),
        ));
    }

    pub fn set_catalogue_first(&mut self, id: &str, first: bool) {
        if self
            .config
            .get(&format!("catalogue_{id}"))
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return;
        }
        self.config.insert(
            format!("catalogue_first_{id}"),
            if first { "true" } else { "false" }.into(),
        );
        save_config(&self.config);
        self.toasts.push((
            if first {
                "Your address is tried first; this version's when yours doesn't answer.".into()
            } else {
                "This version's address is tried first again; yours when it doesn't answer.".into()
            },
            "ok".into(),
        ));
    }

    // ─────────────────────────────────────────────────────────────── demo

    pub(crate) fn load_demo(&mut self) {
        let demo = |kind: &str, id: &str, name: &str, summary: &str, icon: &str| {
            Item::new(kind, id, name, summary, icon, "")
        };
        let mut sample: HashMap<&str, Vec<Item>> = HashMap::new();
        sample.insert(
            "flatpak",
            vec![
                demo(
                    "flatpak",
                    "org.mozilla.firefox",
                    "Firefox",
                    "Fast, private and safe web browser",
                    "internet-web-browser",
                ),
                demo(
                    "flatpak",
                    "com.valvesoftware.Steam",
                    "Steam",
                    "Launcher for the Steam software distribution service",
                    "applications-games",
                ),
                demo(
                    "flatpak",
                    "org.gimp.GIMP",
                    "GIMP",
                    "Create images and edit photographs",
                    "applications-graphics",
                ),
                demo(
                    "flatpak",
                    "org.libreoffice.LibreOffice",
                    "LibreOffice",
                    "The LibreOffice productivity suite",
                    "applications-office",
                ),
                demo(
                    "flatpak",
                    "org.kde.kdenlive",
                    "Kdenlive",
                    "Video editing for everyone",
                    "kdenlive",
                ),
                demo(
                    "flatpak",
                    "org.kde.digikam",
                    "digiKam",
                    "Manage, edit and share your photos",
                    "digikam",
                ),
            ],
        );
        sample.insert(
            "snap",
            vec![
                demo(
                    "snap",
                    "spotify",
                    "Spotify",
                    "Music for everyone",
                    "applications-multimedia",
                ),
                demo(
                    "snap",
                    "code",
                    "Visual Studio Code",
                    "Code editing. Redefined.",
                    "applications-development",
                ),
                demo(
                    "snap",
                    "postman",
                    "Postman",
                    "API development environment",
                    "applications-internet",
                ),
            ],
        );
        sample.insert(
            "appimage",
            vec![
                demo(
                    "appimage",
                    "Krita",
                    "Krita",
                    "Digital painting",
                    "applications-graphics",
                ),
                demo(
                    "appimage",
                    "Kdenlive",
                    "Kdenlive",
                    "Video editor",
                    "kdenlive",
                ),
                demo(
                    "appimage",
                    "Joplin",
                    "Joplin",
                    "Notes and to-dos",
                    "accessories-text-editor",
                ),
            ],
        );
        sample.insert(
            "android",
            vec![
                demo(
                    "android",
                    "org.fdroid.fdroid",
                    "F-Droid",
                    "The free Android app store",
                    "smartphone",
                ),
                demo(
                    "android",
                    "org.mozilla.fennec_fdroid",
                    "Fennec",
                    "Browse the web",
                    "internet-web-browser",
                ),
            ],
        );
        sample.insert(
            "windows",
            vec![demo(
                "windows",
                "Battle.net",
                "Battle.net",
                "Blizzard's games, in Faugus Launcher",
                "applications-games",
            )],
        );
        sample.insert(
            "containers",
            vec![demo(
                "containers",
                "ubuntu-dev",
                "ubuntu-dev",
                "Distrobox · Ubuntu 24.04",
                "virtual-desktops",
            )],
        );
        sample.insert(
            "nix",
            vec![
                demo(
                    "nix",
                    "neovim",
                    "neovim",
                    "Vim-fork focused on extensibility",
                    "utilities-terminal",
                ),
                demo(
                    "nix",
                    "ripgrep",
                    "ripgrep",
                    "Fast line-oriented search",
                    "utilities-terminal",
                ),
            ],
        );
        sample.insert(
            "python",
            vec![demo(
                "python",
                "httpie",
                "httpie",
                "Command-line HTTP client",
                "utilities-terminal",
            )],
        );
        sample.insert(
            "node",
            vec![demo(
                "node",
                "typescript",
                "typescript",
                "TypeScript language",
                "utilities-terminal",
            )],
        );
        sample.insert(
            "rust",
            vec![demo(
                "rust",
                "bat",
                "bat",
                "A cat clone with wings",
                "utilities-terminal",
            )],
        );
        sample.insert(
            "go",
            vec![demo(
                "go",
                "gopls",
                "gopls",
                "The Go language server",
                "utilities-terminal",
            )],
        );
        if self.installed_ids.is_empty() {
            for (k, ids) in [
                (
                    "flatpak",
                    vec!["org.mozilla.firefox", "com.valvesoftware.Steam"],
                ),
                ("android", vec!["org.fdroid.fdroid"]),
                ("containers", vec!["ubuntu-dev"]),
                ("nix", vec!["neovim", "ripgrep"]),
                ("python", vec!["httpie"]),
                ("windows", vec!["Battle.net"]),
            ] {
                self.installed_ids
                    .insert(k.into(), ids.into_iter().map(String::from).collect());
            }
            self.installed.clear();
            for k in KALL {
                let list = sample.get(k).cloned().unwrap_or_default();
                let mut items: Vec<Item> = list
                    .into_iter()
                    .filter(|it| {
                        self.installed_ids
                            .get(k)
                            .map(|s| s.contains(&it.id))
                            .unwrap_or(false)
                    })
                    .collect();
                mark_installed(&self.installed_ids, self.demo, &mut items);
                let tools = if k == "flatpak" {
                    vec![
                        Tool {
                            id: "unused".into(),
                            title: "Remove unused runtimes".into(),
                        },
                        Tool {
                            id: "repair".into(),
                            title: "Repair".into(),
                        },
                    ]
                } else {
                    Vec::new()
                };
                self.installed.push(InstalledRow {
                    kind: k.into(),
                    title: row_for(k).title,
                    icon: row_for(k).icon,
                    ready: crate::engine::ready(k, true),
                    items,
                    tools,
                });
            }
            self.updates = Updates {
                checking: false,
                total: 5,
                kinds: vec![
                    UpdateKind {
                        kind: "flatpak".into(),
                        title: "Flatpak".into(),
                        count: 4,
                        names: vec![
                            "Firefox".into(),
                            "Steam".into(),
                            "Mesa".into(),
                            "KDE Frameworks".into(),
                        ],
                    },
                    UpdateKind {
                        kind: "snap".into(),
                        title: "Snap".into(),
                        count: 1,
                        names: vec!["Spotify".into()],
                    },
                ],
            };
        }
        let query = self.query.to_lowercase();
        for i in 0..self.rows.len() {
            let k = self.rows[i].kind.clone();
            let mut items: Vec<Item> = sample
                .get(k.as_str())
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|a| query.is_empty() || a.name.to_lowercase().contains(&query))
                .collect();
            mark_installed(&self.installed_ids, self.demo, &mut items);
            self.rows[i].state = if !crate::engine::ready(&k, true) {
                "setup".into()
            } else if items.is_empty() {
                "empty".into()
            } else {
                "ready".into()
            };
            self.rows[i].items = items;
        }
    }

    pub fn set_demo_state(&mut self, state: &str) {
        self.demo = true;
        if state == "file" {
            self.open_file("/home/asha/Downloads/Obsidian-1.9.12.AppImage");
            self.file.size = 128.4e6;
            self.file.ok = true;
            self.file.problem.clear();
        }
        if state == "search" {
            self.search("o");
        }
        if state == "details" {
            let item = Item::new(
                "flatpak",
                "org.kde.krita",
                "Krita",
                "Digital painting, creative freedom",
                "krita",
                "5.3.1",
            );
            self.show_details(&item);
        }
        if state == "busy" {
            self.jobs.push(crate::engine::JobState {
                plan: JobPlan {
                    kind: "flatpak".into(),
                    title: "Installing GIMP".into(),
                    steps: vec![Step::Action {
                        title: "Installing 2/2…".into(),
                        action: Action::RemoveFiles { paths: Vec::new() },
                    }],
                    ..Default::default()
                },
                cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            });
            self.detail = "Installing 2/2…".into();
            self.percent = 42;
        }
    }
}

fn desktop_kind() -> &'static str {
    let d = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    if d.contains("cosmic") {
        "cosmic"
    } else if d.contains("kde") || d.contains("plasma") {
        "kde"
    } else {
        "other"
    }
}

fn open_terminal(args: &[String], keep_open: bool) -> bool {
    let cosmic = desktop_kind() == "cosmic";
    let mut order: Vec<&str> = if cosmic {
        vec!["cosmic-term", "konsole"]
    } else {
        vec!["konsole", "cosmic-term"]
    };
    order.push("xterm");
    for term in order {
        if devtools::find_in_path(term).is_empty() {
            continue;
        }
        let mut cmd = Command::new(term);
        if keep_open && term == "konsole" {
            cmd.arg("--noclose");
        }
        if keep_open && term != "konsole" {
            cmd.args([
                "-e",
                "sh",
                "-c",
                "\"$@\"; echo; read -r -p 'Press Enter to close. ' _",
                "sh",
            ]);
            cmd.args(args);
        } else {
            cmd.arg("-e");
            cmd.args(args);
        }
        if cmd.stdin(Stdio::null()).spawn().is_ok() {
            return true;
        }
    }
    false
}

fn history_file() -> String {
    format!("{}/asimaos-appcenter/history.jsonl", devtools::share())
}

fn format_time(secs: i64) -> String {
    unsafe {
        let t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return String::new();
        }
        let mut buf = [0i8; 64];
        let fmt = b"%Y-%m-%d %H:%M\0";
        let n = libc::strftime(buf.as_mut_ptr(), buf.len(), fmt.as_ptr() as *const i8, &tm);
        if n == 0 {
            return String::new();
        }
        let bytes: Vec<u8> = buf[..n].iter().map(|&c| c as u8).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

fn strip_html2(html: &str) -> String {
    // Turn block tags into newlines, then strip the remaining tags and decode entities.
    let mut s = html.to_string();
    for tag in [
        "</p>", "<p>", "<br>", "<br/>", "<br />", "</li>", "<li>", "</ul>", "</ol>", "</div>",
    ] {
        s = s.replace(tag, "\n");
    }
    let mut out = String::new();
    let mut in_tag = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            in_tag = true;
            continue;
        }
        if in_tag {
            if c == '>' {
                in_tag = false;
            }
            continue;
        }
        if c == '&' {
            let mut ent = String::new();
            while let Some(&n) = chars.peek() {
                if n == ';' {
                    chars.next();
                    break;
                }
                if ent.len() > 10 {
                    break;
                }
                ent.push(n);
                chars.next();
            }
            out.push_str(match ent.as_str() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" | "#39" => "'",
                "nbsp" => " ",
                _ => "",
            });
            continue;
        }
        out.push(c);
    }
    out
}

fn pick_screenshot(s: &Value) -> Option<String> {
    let sizes = &s["sizes"];
    let mut best = String::new();
    let mut best_gap = i32::MAX;
    let mut consider = |w: i32, url: &str| {
        if !url.is_empty() && (w - 1248).abs() < best_gap {
            best_gap = (w - 1248).abs();
            best = url.to_string();
        }
    };
    if let Some(o) = sizes.as_object() {
        for (k, v) in o {
            let w = k
                .split('x')
                .next()
                .and_then(|x| x.parse::<i32>().ok())
                .unwrap_or(0);
            consider(w, v.as_str().unwrap_or(""));
        }
    } else if let Some(a) = sizes.as_array() {
        for v in a {
            consider(
                v["width"].as_i64().unwrap_or(0) as i32,
                v["src"].as_str().unwrap_or(""),
            );
        }
    }
    if best.is_empty() {
        let src = s["src"].as_str().unwrap_or("");
        if src.is_empty() {
            None
        } else {
            Some(src.to_string())
        }
    } else {
        Some(best)
    }
}

pub(crate) fn apply_permissions(p: &Value) -> Vec<Permission> {
    let list = |key: &str| -> Vec<String> {
        p[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    };
    let shared = list("shared");
    let sockets = list("sockets");
    let devices = list("devices");
    let files = list("filesystems");
    let mut talks = list("session-bus-talk");
    talks.extend(list("system-bus-talk"));
    talks.extend(list("session-bus"));
    talks.extend(list("system-bus"));
    let mut rows = Vec::new();
    let mut add = |title: String, risky: bool| {
        rows.push(Permission {
            icon: String::new(),
            title,
            risky,
        });
    };
    if files
        .iter()
        .any(|f| f == "host" || f == "host-os" || f == "host-etc")
    {
        add(
            "All files on this computer, the system's included".into(),
            true,
        );
    } else if files.iter().any(|f| f == "home" || f == "~") {
        add("Your whole home folder".into(), true);
    }
    for f in &files {
        let base = f
            .split(':')
            .next()
            .unwrap_or("")
            .split('/')
            .next()
            .unwrap_or("");
        let label = match base {
            "xdg-documents" => Some("Your Documents folder"),
            "xdg-download" => Some("Your Downloads folder"),
            "xdg-pictures" => Some("Your Pictures folder"),
            "xdg-music" => Some("Your Music folder"),
            "xdg-videos" => Some("Your Videos folder"),
            "xdg-desktop" => Some("Your Desktop folder"),
            _ => None,
        };
        if let Some(l) = label {
            let ro = if f.ends_with(":ro") {
                " (read only)"
            } else {
                ""
            };
            add(format!("{l}{ro}"), false);
        }
    }
    if talks.contains(&"org.freedesktop.Flatpak".to_string()) {
        add("Can start programs outside its sandbox".into(), true);
    }
    if devices.contains(&"all".to_string()) {
        add("Every device: cameras, controllers, USB".into(), true);
    }
    if sockets.contains(&"x11".to_string()) && !sockets.contains(&"wayland".to_string()) {
        add(
            "The older X11 display: it can see other X11 apps' windows".into(),
            true,
        );
    }
    if shared.contains(&"network".to_string()) {
        add("The internet and your network".into(), false);
    }
    if sockets.contains(&"pulseaudio".to_string()) {
        add("Sound, and the microphone".into(), false);
    }
    if sockets.contains(&"ssh-auth".to_string()) {
        add("Your SSH keys".into(), true);
    }
    if list("allow").contains(&"bluetooth".to_string()) {
        add("Bluetooth".into(), false);
    }
    drop(add);
    if rows.is_empty() && p.as_object().is_some_and(|o| !o.is_empty()) {
        rows.push(Permission {
            icon: String::new(),
            title: "Nothing beyond its own window: fully sandboxed".into(),
            risky: false,
        });
    }
    rows
}

pub(crate) fn appimage_update_url(file: &str, info: &str, cats: &[CatCfg]) -> Option<String> {
    let f: Vec<&str> = info.split('|').collect();
    let zsync = |zsync_url: &str| -> Option<String> {
        let (text, ok) = net::curl_text(zsync_url, None);
        if !ok {
            return None;
        }
        let mut sha = String::new();
        let mut url = String::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                break;
            }
            if let Some(v) = line.strip_prefix("SHA-1: ") {
                sha = v.trim().to_lowercase();
            } else if let Some(v) = line.strip_prefix("URL: ") {
                url = v.trim().to_string();
            }
        }
        if sha.is_empty() || url.is_empty() {
            return None;
        }
        let resolved = if url.starts_with("https://") {
            url.clone()
        } else {
            let base = zsync_url.rsplit_once('/').map(|(b, _)| b).unwrap_or("");
            format!("{base}/{}", url.trim_start_matches('/'))
        };
        if !resolved.starts_with("https://") {
            return None;
        }
        let now = net::file_sha1(file)?;
        if now == sha {
            None
        } else {
            Some(resolved)
        }
    };
    if f.first() == Some(&"zsync") && f.len() >= 2 {
        let url = f[1..].join("|");
        if url.starts_with("https://") {
            return zsync(&url);
        }
    }
    if f.first() == Some(&"gh-releases-zsync") && f.len() >= 5 {
        let release = if f[3] == "latest" {
            "latest".to_string()
        } else {
            format!("tags/{}", f[3])
        };
        let (d, _) = fetch_json_alt(
            &format!(
                "{}/repos/{}/{}/releases/{release}",
                shipped("github"),
                f[1],
                f[2]
            ),
            6,
            None,
            cats,
        );
        let pattern = f[4];
        let matches = |name: &str| -> bool {
            // Simple wildcard match: '*' any run of characters, '?' one character.
            fn wildcard(p: &[char], s: &[char]) -> bool {
                if p.is_empty() {
                    return s.is_empty();
                }
                if p[0] == '*' {
                    wildcard(&p[1..], s) || (!s.is_empty() && wildcard(p, &s[1..]))
                } else if s.is_empty() {
                    false
                } else if p[0] == '?' || p[0] == s[0] {
                    wildcard(&p[1..], &s[1..])
                } else {
                    false
                }
            }
            let pc: Vec<char> = pattern.chars().collect();
            let sc: Vec<char> = name.chars().collect();
            wildcard(&pc, &sc)
        };
        for a in d["assets"].as_array().into_iter().flatten() {
            let name = a["name"].as_str().unwrap_or("");
            if matches(name) {
                let url = a["browser_download_url"].as_str().unwrap_or("");
                if !url.is_empty() {
                    return zsync(url);
                }
            }
        }
    }
    None
}

fn desktop_keys(file: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Ok(text) = std::fs::read_to_string(file) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                out.entry(k.to_string()).or_insert_with(|| v.to_string());
            }
        }
    }
    out
}

fn tools_for(kind: &str, ready: bool) -> Vec<Tool> {
    let tool = |id: &str, title: &str| Tool {
        id: id.into(),
        title: title.into(),
    };
    match kind {
        "flatpak" => vec![
            tool("unused", "Remove unused runtimes"),
            tool("repair", "Repair"),
        ],
        "appimage" => vec![tool("cleanup", "Clean up the menu")],
        "nix" => vec![tool("garbage", "Free up space")],
        "android" if ready => vec![
            tool("launch", "Open Android"),
            tool("stop", "Stop Android"),
            tool("fdroid", "Get the F-Droid app"),
            tool("removeandroid", "Remove Android"),
        ],
        "windows" if ready => vec![tool("faugus", "Open Faugus Launcher")],
        _ => Vec::new(),
    }
}

fn collect_installed(kind: &str, ready: bool) -> (Vec<Item>, Vec<Tool>) {
    let tools = tools_for(kind, ready);
    let home = devtools::home();
    let items: Vec<Item> = match kind {
        "flatpak" => {
            if !ready {
                Vec::new()
            } else {
                run_capture(
                    "flatpak",
                    &[
                        "list",
                        "--app",
                        "--columns=application,name,version,installation",
                    ],
                )
                .lines()
                .filter(|l| !l.is_empty())
                .map(|l| {
                    let f: Vec<&str> = l.split('\t').collect();
                    let mut it = Item::new(
                        "flatpak",
                        f.first().copied().unwrap_or(""),
                        f.get(1).copied().unwrap_or(""),
                        "",
                        "",
                        f.get(2).copied().unwrap_or(""),
                    );
                    it.installation = f.get(3).copied().unwrap_or("").to_string();
                    it.installed = true;
                    it
                })
                .collect()
            }
        }
        "snap" => {
            if !ready {
                Vec::new()
            } else {
                let r = snapd::request("GET", "/v2/snaps", None);
                r["result"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|o| o["type"].as_str() == Some("app"))
                    .map(|o| {
                        let mut it = Item::new(
                            "snap",
                            o["name"].as_str().unwrap_or(""),
                            o["title"].as_str().unwrap_or(""),
                            o["summary"].as_str().unwrap_or(""),
                            "",
                            o["version"].as_str().unwrap_or(""),
                        );
                        it.installed = true;
                        it
                    })
                    .collect()
            }
        }
        "appimage" => {
            let mut items = Vec::new();
            let mut known = HashSet::new();
            if let Ok(rd) = std::fs::read_dir(devtools::menu_dir()) {
                let mut files: Vec<String> = rd
                    .flatten()
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().into_owned();
                        if n.starts_with("asimaos-appimage-") && n.ends_with(".desktop") {
                            Some(e.path().to_string_lossy().into_owned())
                        } else {
                            None
                        }
                    })
                    .collect();
                files.sort();
                for f in files {
                    let k = desktop_keys(&f);
                    let name = k.get("Name").cloned().unwrap_or_default();
                    let file = k.get("X-AsimaOS-AppImage").cloned().unwrap_or_default();
                    let mut it = Item::new(
                        "appimage",
                        k.get("X-AsimaOS-Name")
                            .unwrap_or(k.get("Name").unwrap_or(&String::new())),
                        &name,
                        k.get("Comment").map(String::as_str).unwrap_or(""),
                        k.get("Icon").map(String::as_str).unwrap_or(""),
                        k.get("X-AsimaOS-Version").map(String::as_str).unwrap_or(""),
                    );
                    it.file = file.clone();
                    it.entry = f;
                    it.repo = k.get("X-AsimaOS-Source").cloned().unwrap_or_default();
                    it.update_info = k.get("X-AsimaOS-UpdateInfo").cloned().unwrap_or_default();
                    it.command = k.get("X-AsimaOS-Command").cloned().unwrap_or_default();
                    it.missing = !file.is_empty() && !Path::new(&file).exists();
                    it.installed = true;
                    known.insert(file);
                    items.push(it);
                }
            }
            if let Ok(rd) = std::fs::read_dir(devtools::apps_dir()) {
                let mut files: Vec<String> = rd
                    .flatten()
                    .filter_map(|e| {
                        let p = e.path();
                        let n = p.file_name()?.to_string_lossy().into_owned();
                        if n.ends_with(".AppImage") || n.ends_with(".appimage") {
                            Some(p.to_string_lossy().into_owned())
                        } else {
                            None
                        }
                    })
                    .collect();
                files.sort();
                for f in files {
                    if known.contains(&f) {
                        continue;
                    }
                    let base = Path::new(&f)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let mut it =
                        Item::new("appimage", &base, &base, "Not in the app menu yet", "", "");
                    it.file = f;
                    it.installed = true;
                    items.push(it);
                }
            }
            items
        }
        "android" => {
            if !ready {
                Vec::new()
            } else {
                let out = run_capture("waydroid", &["app", "list"]);
                let mut items = Vec::new();
                let mut name = String::new();
                for line in out.lines() {
                    if let Some(v) = line.strip_prefix("Name:") {
                        name = v.trim().to_string();
                    } else if let Some(v) = line.strip_prefix("packageName:") {
                        let mut it = Item::new("android", v.trim(), &name, "", "", "");
                        it.installed = true;
                        items.push(it);
                    }
                }
                items
            }
        }
        "windows" => {
            if !ready {
                Vec::new()
            } else {
                let path = format!("{home}/.var/app/{FAUGUS}/config/faugus-launcher/games.json");
                let mut items = Vec::new();
                if let Ok(text) = std::fs::read_to_string(path) {
                    if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&text) {
                        for g in arr {
                            let title = g["title"].as_str().unwrap_or("");
                            if title.is_empty() {
                                continue;
                            }
                            let id = g["gameid"].as_str().unwrap_or(title);
                            let mut it = Item::new(
                                "windows",
                                id,
                                title,
                                g["path"].as_str().unwrap_or(""),
                                "",
                                "",
                            );
                            it.installed = true;
                            items.push(it);
                        }
                    }
                }
                items
            }
        }
        "containers" => {
            if !ready {
                Vec::new()
            } else {
                let out = run_capture(&devtools::program("containers"), &["list", "--no-color"]);
                let mut items: Vec<Item> = out
                    .lines()
                    .skip(1)
                    .filter(|l| !l.is_empty())
                    .filter_map(|l| {
                        let f: Vec<&str> = l.split('|').collect();
                        if f.len() < 4 {
                            return None;
                        }
                        let id = f[1].trim();
                        let mut it = Item::new(
                            "containers",
                            id,
                            id,
                            &format!("Distrobox · {}", f[3].trim()),
                            "virtual-desktops",
                            f[2].trim(),
                        );
                        it.installed = true;
                        it.container = true;
                        Some(it)
                    })
                    .collect();
                if Path::new(&format!("{home}/.junest")).exists() {
                    let mut it = Item::new(
                        "containers",
                        "junest",
                        "JuNest",
                        "Arch Linux in your home folder, without root",
                        "virtual-desktops",
                        "",
                    );
                    it.installed = true;
                    it.container = true;
                    items.push(it);
                }
                items
            }
        }
        "nix" => {
            if !ready {
                Vec::new()
            } else {
                let out = run_capture(&devtools::program("nix"), &["profile", "list", "--json"]);
                let mut items = Vec::new();
                if let Ok(v) = serde_json::from_str::<Value>(&out) {
                    if let Some(obj) = v["elements"].as_object() {
                        for (k, e) in obj {
                            let mut it = Item::new(
                                "nix",
                                k,
                                k,
                                e["attrPath"].as_str().unwrap_or(""),
                                "",
                                "",
                            );
                            it.installed = true;
                            items.push(it);
                        }
                    }
                }
                items
            }
        }
        _ => {
            if !ready {
                Vec::new()
            } else {
                match kind {
                    "homebrew" => run_capture(
                        &devtools::program("homebrew"),
                        &["list", "--formula", "--versions"],
                    )
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        let mut parts = l.split_whitespace();
                        let id = parts.next().unwrap_or("");
                        let ver = parts.next().unwrap_or("");
                        let mut it = Item::new("homebrew", id, id, "", "", ver);
                        it.installed = true;
                        it
                    })
                    .collect(),
                    "rust" => run_capture(&devtools::program("rust"), &["install", "--list"])
                        .lines()
                        .filter(|l| !l.is_empty() && !l.starts_with(' '))
                        .map(|l| {
                            let mut parts = l.split_whitespace();
                            let id = parts.next().unwrap_or("");
                            let ver = parts
                                .next()
                                .unwrap_or("")
                                .trim_start_matches('v')
                                .trim_end_matches(':');
                            let mut it = Item::new("rust", id, id, "", "", ver);
                            it.installed = true;
                            it
                        })
                        .collect(),
                    "python" => {
                        let out = run_capture(&devtools::program("python"), &["list", "--json"]);
                        let mut items = Vec::new();
                        if let Ok(v) = serde_json::from_str::<Value>(&out) {
                            if let Some(venvs) = v["venvs"].as_object() {
                                for (k, val) in venvs {
                                    let ver = val["metadata"]["main_package"]["package_version"]
                                        .as_str()
                                        .unwrap_or("");
                                    let mut it = Item::new("python", k, k, "", "", ver);
                                    it.installed = true;
                                    items.push(it);
                                }
                            }
                        }
                        items
                    }
                    "node" => {
                        let out = run_capture(
                            &devtools::program("node"),
                            &["ls", "-g", "--depth=0", "--json"],
                        );
                        let mut items = Vec::new();
                        if let Ok(v) = serde_json::from_str::<Value>(&out) {
                            if let Some(deps) = v["dependencies"].as_object() {
                                for (k, dep) in deps {
                                    if k == "npm" || k == "corepack" {
                                        continue;
                                    }
                                    let ver = dep["version"].as_str().unwrap_or("");
                                    let mut it = Item::new("node", k, k, "", "", ver);
                                    it.installed = true;
                                    items.push(it);
                                }
                            }
                        }
                        items
                    }
                    "go" => {
                        let mut items = Vec::new();
                        if let Ok(rd) = std::fs::read_dir(format!("{home}/go/bin")) {
                            let mut names: Vec<String> = rd
                                .flatten()
                                .filter_map(|e| {
                                    let p = e.path();
                                    use std::os::unix::fs::PermissionsExt;
                                    let exec = std::fs::metadata(&p)
                                        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                                        .unwrap_or(false);
                                    if exec {
                                        Some(e.file_name().to_string_lossy().into_owned())
                                    } else {
                                        None
                                    }
                                })
                                .collect();
                            names.sort();
                            for n in names {
                                let mut it = Item::new("go", &n, &n, "", "", "");
                                it.installed = true;
                                items.push(it);
                            }
                        }
                        items
                    }
                    "conda" => {
                        let out =
                            run_capture(&devtools::program("conda"), &["env", "list", "--json"]);
                        let mut items = Vec::new();
                        if let Ok(v) = serde_json::from_str::<Value>(&out) {
                            for e in v["envs"].as_array().into_iter().flatten() {
                                let path = e.as_str().unwrap_or("");
                                let name = Path::new(path)
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                if name == "miniforge3" {
                                    continue;
                                }
                                let mut it = Item::new("conda", &name, &name, path, "", "");
                                it.installed = true;
                                items.push(it);
                            }
                        }
                        items
                    }
                    _ => Vec::new(),
                }
            }
        }
    };
    (items, tools)
}

#[allow(dead_code)]
fn _unused2(_: &Engine) {}
