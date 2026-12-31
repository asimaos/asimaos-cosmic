//! The shared software engine behind Asima App Center and Asima Setup (port of
//! apps/asimaos-appcenter/src/appcenterengine.cpp): catalogues, installed items, the job queue,
//! set-ups, updates, details and the history. Network and long work run on threads; `poll()`
//! applies what they send.

use crate::devtools;
use crate::net;
use crate::snapd;
use crate::types::*;
use crate::worker;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub(crate) const KALL: [&str; 13] = [
    "flatpak",
    "snap",
    "appimage",
    "android",
    "windows",
    "containers",
    "nix",
    "homebrew",
    "python",
    "node",
    "rust",
    "go",
    "conda",
];

pub(crate) const CATALOGUES: [(&str, &str, &str); 17] = [
    (
        "flathub",
        "Flathub's catalogue",
        "https://flathub.org/api/v2",
    ),
    (
        "appimage",
        "AppImage catalogue (AppImageHub)",
        "https://appimage.github.io",
    ),
    (
        "github",
        "GitHub (AppImage releases and their updates)",
        "https://api.github.com",
    ),
    ("fdroid", "F-Droid (Android apps)", "https://f-droid.org"),
    (
        "fdroid-search",
        "F-Droid's search",
        "https://search.f-droid.org",
    ),
    ("ratings", "App ratings (ODRS)", "https://odrs.gnome.org"),
    ("pypi", "Python packages (PyPI)", "https://pypi.org"),
    ("npm", "Node packages (npm)", "https://registry.npmjs.org"),
    ("crates", "Rust packages (crates.io)", "https://crates.io"),
    (
        "anaconda",
        "Conda packages (Anaconda)",
        "https://api.anaconda.org",
    ),
    ("homebrew", "Homebrew formulae", "https://formulae.brew.sh"),
    (
        "homebrew-git",
        "Homebrew itself (its Git repository)",
        "https://github.com/Homebrew/brew",
    ),
    (
        "rust",
        "Rust's installer (rustup)",
        "https://static.rust-lang.org",
    ),
    ("nodejs", "Node.js downloads", "https://nodejs.org"),
    ("go", "Go downloads", "https://go.dev"),
    (
        "miniforge",
        "Miniforge (Conda)",
        "https://github.com/conda-forge/miniforge",
    ),
    (
        "junest",
        "JuNest",
        "https://github.com/fsquillace/junest.git",
    ),
    // The Asima Hub entry is separate so the index stays 17; see hub_url()
];

pub const FAUGUS: &str = "io.github.Faugus.faugus-launcher";

pub fn hub_url() -> &'static str {
    "https://github.com/asimaos/asimaos-hub/releases/latest/download/AsimaHub-x86_64.flatpak"
}

pub(crate) fn shipped(id: &str) -> String {
    if id == "asimahub" {
        return hub_url().to_string();
    }
    CATALOGUES
        .iter()
        .find(|c| c.0 == id)
        .map(|c| c.2.to_string())
        .unwrap_or_default()
}

pub(crate) fn config_file() -> String {
    format!("{}/asimaos/appcenter.conf", devtools::config())
}

pub(crate) fn load_config() -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Ok(text) = std::fs::read_to_string(config_file()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                out.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    out
}

pub(crate) fn save_config(cfg: &HashMap<String, String>) {
    let _ = std::fs::create_dir_all(format!("{}/asimaos", devtools::config()));
    let mut out = String::new();
    let mut keys: Vec<&String> = cfg.keys().collect();
    keys.sort();
    for k in keys {
        out.push_str(&format!("{k}={}\n", cfg[k]));
    }
    let _ = std::fs::write(config_file(), out);
}

pub(crate) fn cats_from_cfg(cfg: &HashMap<String, String>) -> Vec<CatCfg> {
    let mut out = Vec::new();
    for (id, _, url) in CATALOGUES {
        let added = cfg
            .get(&format!("catalogue_{id}"))
            .cloned()
            .unwrap_or_default();
        let first = cfg
            .get(&format!("catalogue_first_{id}"))
            .map(|v| v == "true")
            .unwrap_or(false);
        out.push(CatCfg {
            shipped: url.to_string(),
            added,
            first,
        });
    }
    if let Some(added) = cfg.get("catalogue_asimahub") {
        out.push(CatCfg {
            shipped: hub_url().to_string(),
            added: added.clone(),
            first: cfg
                .get("catalogue_first_asimahub")
                .map(|v| v == "true")
                .unwrap_or(false),
        });
    }
    out
}

pub(crate) fn fetch_json_alt(
    url: &str,
    max_age_hours: u32,
    post: Option<&str>,
    cats: &[CatCfg],
) -> (Value, bool) {
    let (v, ok) = net::fetch_json(url, max_age_hours, post);
    if ok {
        return (v, true);
    }
    if let Some(alt) = worker::alternative(url, cats) {
        return net::fetch_json(&alt, max_age_hours, post);
    }
    (v, false)
}

pub(crate) fn slug(name: &str) -> String {
    let mut s = String::new();
    let mut dash = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
            dash = false;
        } else if !dash && !s.is_empty() {
            s.push('-');
            dash = true;
        }
    }
    while s.ends_with('-') {
        s.pop();
    }
    s.chars().take(60).collect()
}

pub(crate) fn valid_name(n: &str) -> bool {
    if n.is_empty() || n.len() > 200 || n.contains("..") {
        return false;
    }
    let mut chars = n.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric() || first == '@') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || "._+/@-".contains(c))
}

pub(crate) fn valid_remote(name: &str) -> bool {
    if name.is_empty() || name.len() > 64 {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

pub(crate) fn row_for(kind: &str) -> Row {
    let (title, subtitle, icon) = match kind {
        "flatpak" => (
            "Flatpak",
            "Sandboxed apps from Flathub, for everyone on this computer",
            "application-vnd.flatpak.ref",
        ),
        "snap" => ("Snap", "Apps from the Snap Store", "application-vnd.snap"),
        "appimage" => (
            "AppImage",
            "One file per app, kept in your Applications folder",
            "application-x-iso9660-appimage",
        ),
        "android" => (
            "Android",
            "Free Android apps from F-Droid, in Waydroid",
            "smartphone",
        ),
        "windows" => (
            "Windows",
            "Windows programs and games in Faugus Launcher (Proton)",
            "wine-symbolic",
        ),
        "containers" => (
            "Containers",
            "Other Linux systems' programs, in Distrobox, Toolbx or JuNest",
            "virtual-desktops",
        ),
        "nix" => (
            "Nix",
            "Programs from Nixpkgs, in your own Nix profile",
            "package",
        ),
        "homebrew" => (
            "Homebrew",
            "Command-line programs from Homebrew",
            "package-x-generic",
        ),
        "python" => (
            "Python",
            "Python tools from PyPI, each in its own environment (pipx)",
            "text-x-python",
        ),
        "node" => (
            "Node.js",
            "Command-line tools from npm",
            "application-javascript",
        ),
        "rust" => (
            "Rust",
            "Programs from crates.io, built with cargo",
            "text-x-rust",
        ),
        "go" => ("Go", "Go programs, installed with go install", "text-x-go"),
        "conda" => (
            "Conda",
            "Environments from conda-forge, for data science",
            "office-chart-line",
        ),
        _ => ("", "", "package"),
    };
    Row {
        kind: kind.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        icon: icon.into(),
        state: "loading".into(),
        message: String::new(),
        items: Vec::new(),
    }
}

pub(crate) fn available(kind: &str) -> bool {
    kind != "android" || devtools::exists(&devtools::find_in_path("waydroid"))
}

pub(crate) fn ready(kind: &str, demo: bool) -> bool {
    if demo {
        return kind != "conda" && kind != "homebrew";
    }
    match kind {
        "flatpak" => !devtools::find_in_path("flatpak").is_empty(),
        "snap" => snapd::available(),
        "appimage" => true,
        "android" => devtools::exists("/var/lib/waydroid/waydroid.cfg"),
        "windows" => {
            devtools::exists(&format!("/var/lib/flatpak/app/{FAUGUS}"))
                || devtools::exists(&format!("{}/flatpak/app/{FAUGUS}", devtools::share()))
        }
        _ => !devtools::program(kind).is_empty(),
    }
}

pub(crate) fn mark_installed(
    installed_ids: &HashMap<String, HashSet<String>>,
    demo: bool,
    items: &mut [Item],
) {
    for it in items {
        let installed = installed_ids
            .get(&it.kind)
            .map(|s| s.contains(&it.id))
            .unwrap_or(false);
        it.installed = installed;
        it.needs_setup = !demo && it.kind != "snap" && !ready(&it.kind, demo);
    }
}

pub struct JobState {
    pub(crate) plan: JobPlan,
    pub(crate) cancel: Arc<AtomicBool>,
}

pub struct Engine {
    pub demo: bool,
    pub(crate) window: bool,
    pub(crate) set_up_here: bool,
    pub purpose: String,
    pub query: String,
    pub rows: Vec<Row>,
    pub installed: Vec<InstalledRow>,
    pub updates: Updates,
    pub file: FileInfo,
    pub pending: HashMap<String, String>,
    pub details: Details,
    pub history: Vec<HistoryEntry>,
    pub remotes: Vec<Remote>,
    pub keep_previous: bool,
    pub caches_memory: bool,
    pub demo_caches: bool,
    pub demo_show: bool,
    pub toasts: Vec<(String, String)>,
    pub finished: Vec<(String, String, bool)>,
    pub(crate) installed_ids: HashMap<String, HashSet<String>>,
    pub(crate) config: HashMap<String, String>,
    pub(crate) jobs: Vec<JobState>,
    pub(crate) detail: String,
    pub(crate) percent: i32,
    pub(crate) cancelling: bool,
    pub(crate) generation: u64,
    pub(crate) tx: Sender<Ev>,
    pub(crate) rx: Receiver<Ev>,
    pub(crate) updates_pending: HashSet<String>,
    pub(crate) history_loaded: bool,
}

impl Engine {
    pub fn new(demo: bool, window: bool) -> Self {
        let config = load_config();
        let (tx, rx) = channel();
        let keep_previous = config.get("appimage_keep_previous") == Some(&"true".to_string());
        let caches_memory = config.get("caches_in_memory") == Some(&"true".to_string());
        let mut e = Self {
            demo,
            window,
            set_up_here: false,
            purpose: "all".into(),
            query: String::new(),
            rows: Vec::new(),
            installed: Vec::new(),
            updates: Updates {
                checking: false,
                total: 0,
                kinds: Vec::new(),
            },
            file: FileInfo::default(),
            pending: HashMap::new(),
            details: Details::default(),
            history: Vec::new(),
            remotes: Vec::new(),
            keep_previous,
            caches_memory,
            demo_caches: false,
            demo_show: true,
            toasts: Vec::new(),
            finished: Vec::new(),
            installed_ids: HashMap::new(),
            config,
            jobs: Vec::new(),
            detail: String::new(),
            percent: -1,
            cancelling: false,
            generation: 0,
            tx,
            rx,
            updates_pending: HashSet::new(),
            history_loaded: false,
        };
        if demo {
            e.load_rows();
            e.refresh_sources();
            e.load_demo();
        } else {
            e.refresh_installed();
            if window {
                e.load_rows();
                e.refresh_sources();
                e.check_updates();
            }
        }
        e
    }

    pub fn set_set_up_here(&mut self, on: bool) {
        self.set_up_here = on;
    }

    pub fn cats(&self) -> Vec<CatCfg> {
        cats_from_cfg(&self.config)
    }

    pub fn shipped_url(&self, id: &str) -> String {
        self.url_for(id)
    }

    pub fn url_for(&self, id: &str) -> String {
        if let Some(added) = self.config.get(&format!("catalogue_{id}")) {
            let first = self
                .config
                .get(&format!("catalogue_first_{id}"))
                .map(|v| v == "true")
                .unwrap_or(false);
            if !added.is_empty() && first {
                return added.clone();
            }
        }
        shipped(id)
    }

    pub fn kinds(&self) -> Vec<KindInfo> {
        KALL.iter()
            .map(|k| {
                let r = row_for(k);
                let here = self.demo || available(k);
                let ready = ready(k, self.demo);
                KindInfo {
                    id: k.to_string(),
                    title: r.title,
                    icon: r.icon,
                    ready,
                    available: here,
                    needs_setup: here && *k != "snap" && !ready,
                }
            })
            .collect()
    }

    pub fn purposes(&self) -> Vec<(&'static str, &'static str, &'static str)> {
        vec![
            ("all", "Explore", "starred"),
            ("games", "Games", "applications-games-symbolic"),
            (
                "graphics",
                "Graphics & photos",
                "applications-graphics-symbolic",
            ),
            ("media", "Audio & video", "applications-multimedia-symbolic"),
            ("office", "Office", "applications-office-symbolic"),
            (
                "internet",
                "Internet & chat",
                "applications-internet-symbolic",
            ),
            (
                "development",
                "Development",
                "applications-development-symbolic",
            ),
            (
                "education",
                "Education & science",
                "applications-education-symbolic",
            ),
            (
                "system",
                "System & tools",
                "applications-utilities-symbolic",
            ),
        ]
    }

    pub(crate) fn kinds_for(&self, purpose: &str) -> Vec<String> {
        let stores = ["flatpak", "snap", "appimage"];
        let list: Vec<&str> = match purpose {
            "all" => KALL.to_vec(),
            "games" => stores
                .iter()
                .copied()
                .chain(["windows", "android"])
                .collect(),
            "development" => stores
                .iter()
                .copied()
                .chain([
                    "containers",
                    "nix",
                    "homebrew",
                    "python",
                    "node",
                    "rust",
                    "go",
                    "conda",
                ])
                .collect(),
            "system" => stores.iter().copied().chain(["containers"]).collect(),
            _ => stores.to_vec(),
        };
        list.into_iter().map(String::from).collect()
    }

    pub(crate) fn hidden_sources(&self) -> Vec<String> {
        self.config
            .get("hidden_sources")
            .map(|s| {
                s.split(',')
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn shown(&self, kinds: &[String]) -> Vec<String> {
        let hidden = self.hidden_sources();
        kinds
            .iter()
            .filter(|k| !hidden.contains(k) && (self.demo || available(k)))
            .cloned()
            .collect()
    }

    pub fn sources(&self) -> Vec<Source> {
        let catalogue = |k: &str| -> (&str, &str) {
            match k {
                "flatpak" => ("Flathub", "Flathub"),
                "snap" => ("Snap Store", "Snap Store"),
                "appimage" => ("AppImageHub", "AppImageHub"),
                "android" => ("F-Droid", "F-Droid"),
                "windows" => (
                    "Your own Windows programs, in Faugus Launcher",
                    "Faugus Launcher",
                ),
                "containers" => ("Distrobox, Toolbx and JuNest", "Distrobox and JuNest"),
                "nix" => ("Nixpkgs", "Nixpkgs"),
                "homebrew" => ("Homebrew's formulae", "Homebrew"),
                "python" => ("PyPI", "PyPI"),
                "node" => ("npm", "npm"),
                "rust" => ("crates.io", "crates.io"),
                "go" => ("Go modules", "Go modules"),
                "conda" => ("conda-forge", "conda-forge"),
                _ => ("", ""),
            }
        };
        let hidden = self.hidden_sources();
        let mut out = Vec::new();
        for k in KALL {
            if !self.demo && !available(k) {
                continue;
            }
            let r = row_for(k);
            out.push(Source {
                kind: k.into(),
                title: r.title.clone(),
                icon: r.icon,
                source: catalogue(k).0.into(),
                detail: r.subtitle,
                enabled: !hidden.contains(&k.to_string()),
                ready: ready(k, self.demo),
                needs_setup: k != "snap" && !ready(k, self.demo),
            });
        }
        out
    }

    pub fn catalogues(&self) -> Vec<Catalogue> {
        let mut out = Vec::new();
        for (id, title, url) in CATALOGUES {
            out.push(Catalogue {
                id: id.into(),
                title: title.into(),
                url: url.into(),
                added: self
                    .config
                    .get(&format!("catalogue_{id}"))
                    .cloned()
                    .unwrap_or_default(),
                first: self
                    .config
                    .get(&format!("catalogue_first_{id}"))
                    .map(|v| v == "true")
                    .unwrap_or(false),
            });
        }
        out.push(Catalogue {
            id: "asimahub".into(),
            title: "Asima Hub's download".into(),
            url: hub_url().into(),
            added: self
                .config
                .get("catalogue_asimahub")
                .cloned()
                .unwrap_or_default(),
            first: self
                .config
                .get("catalogue_first_asimahub")
                .map(|v| v == "true")
                .unwrap_or(false),
        });
        out
    }

    pub fn set_purpose(&mut self, purpose: &str) {
        self.purpose = purpose.to_string();
        self.query.clear();
        self.load_rows();
    }

    pub fn search(&mut self, text: &str) {
        self.query = text.trim().to_string();
        self.load_rows();
    }

    pub fn load_rows(&mut self) {
        self.generation += 1;
        self.rows.clear();
        let kinds: Vec<String> = if self.query.is_empty() {
            self.shown(&self.kinds_for(&self.purpose.clone()))
        } else {
            self.shown(&KALL.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        };
        for k in &kinds {
            self.rows.push(row_for(k));
        }
        if self.demo {
            self.load_demo();
            return;
        }
        let gen = self.generation;
        for k in kinds {
            if !ready(&k, false) && !devtools::dev_kinds().contains(&k.as_str()) {
                self.set_row(&k, Vec::new(), "setup", "");
                continue;
            }
            if self.query.is_empty() {
                self.spawn_browse(&k, gen);
            } else {
                self.spawn_search(&k, gen);
            }
        }
    }

    pub(crate) fn set_row(&mut self, kind: &str, mut items: Vec<Item>, state: &str, message: &str) {
        mark_installed(&self.installed_ids, self.demo, &mut items);
        let final_state = if state == "ready" && items.is_empty() {
            "empty"
        } else {
            state
        };
        for r in &mut self.rows {
            if r.kind == kind {
                r.items = items.clone();
                r.state = final_state.to_string();
                r.message = message.to_string();
                break;
            }
        }
    }

    pub fn poll(&mut self) {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        for ev in events {
            self.handle_event(ev);
        }
    }

    fn handle_event(&mut self, ev: Ev) {
        match ev {
            Ev::Rows {
                generation,
                kind,
                items,
                state,
                message,
            } => {
                if generation == self.generation {
                    self.set_row(&kind, items, &state, &message);
                }
            }
            Ev::Installed { kind, items, tools } => {
                self.apply_installed(&kind, items, tools);
            }
            Ev::Sources { remotes } => {
                self.remotes = remotes;
            }
            Ev::Updates { kind, names } => {
                if !names.is_empty() {
                    if let Some(k) = self.updates.kinds.iter_mut().find(|k| k.kind == kind) {
                        k.count += names.len() as i32;
                        k.names.extend(names.clone());
                    } else {
                        let title = row_for(&kind).title;
                        self.updates.kinds.push(UpdateKind {
                            kind: kind.clone(),
                            title,
                            count: names.len() as i32,
                            names: names.clone(),
                        });
                    }
                    self.updates.total += names.len() as i32;
                }
                self.updates_pending.remove(&kind);
                if self.updates_pending.is_empty() {
                    self.updates.checking = false;
                }
            }
            Ev::DetailsAppstream {
                id,
                description,
                screenshots,
                license,
                developer,
                homepage,
                summary,
                version,
            } => {
                if self.details.id == id {
                    self.details.description = description;
                    self.details.screenshots = screenshots;
                    self.details.license = license;
                    self.details.developer = developer;
                    self.details.homepage = homepage;
                    if !summary.is_empty() {
                        self.details.summary = summary;
                    }
                    if !version.is_empty() && self.details.version.is_empty() {
                        self.details.version = version;
                    }
                    self.details.loading = false;
                }
            }
            Ev::DetailsSummary {
                id,
                download,
                installed,
                permissions,
            } => {
                if self.details.id == id {
                    self.details.download_size = download;
                    self.details.installed_size = installed;
                    self.details.permissions = permissions;
                }
            }
            Ev::DetailsRatings { id, average, total } => {
                if self.details.id == id {
                    self.details.rating = Some(Rating { average, total });
                }
            }
            Ev::JobProgress { detail, percent } => {
                self.detail = detail;
                self.percent = percent;
            }
            Ev::JobDone {
                ok,
                detail,
                cancelled,
            } => {
                self.on_job_done(ok, detail, cancelled);
            }
            Ev::Toast { message, tone } => {
                self.toasts.push((message, tone));
            }
            Ev::AppImageResolved {
                item,
                url,
                asset,
                tag,
                icon_url,
            } => self.on_appimage_resolved(item, url, asset, tag, icon_url),
            Ev::AndroidResolved { id, name, url, apk } => {
                self.on_android_resolved(id, name, url, apk)
            }
            Ev::SetupPlan { plan, error } => self.on_setup_plan(plan, error),
        }
    }

    pub(crate) fn apply_installed(&mut self, kind: &str, items: Vec<Item>, tools: Vec<Tool>) {
        let ids: HashSet<String> = items.iter().map(|i| i.id.clone()).collect();
        self.installed_ids.insert(kind.to_string(), ids);
        let row = InstalledRow {
            kind: kind.to_string(),
            title: row_for(kind).title,
            icon: row_for(kind).icon,
            ready: ready(kind, self.demo),
            items,
            tools,
        };
        if let Some(existing) = self.installed.iter_mut().find(|r| r.kind == kind) {
            *existing = row;
        } else {
            self.installed.push(row);
        }
        self.installed
            .sort_by_key(|r| KALL.iter().position(|k| *k == r.kind).unwrap_or(usize::MAX));
        for r in &mut self.rows {
            if r.kind == kind {
                mark_installed(&self.installed_ids, self.demo, &mut r.items);
            }
        }
        if kind == "flatpak" && self.caches_in_memory_flag() {
            self.apply_caches(true);
        }
    }

    pub(crate) fn caches_in_memory_flag(&self) -> bool {
        if self.demo {
            self.demo_caches
        } else {
            self.config.get("caches_in_memory") == Some(&"true".to_string())
        }
    }

    pub(crate) fn jobs_view(&self) -> JobView {
        let busy = !self.jobs.is_empty();
        let queue = self
            .jobs
            .iter()
            .enumerate()
            .map(|(i, j)| QueueEntry {
                index: i,
                key: j.plan.pending_key.clone(),
                kind: j.plan.kind.clone(),
                set_up: j.plan.set_up,
                title: j.plan.title.clone(),
                action: if j.plan.action.is_empty() {
                    "other".into()
                } else {
                    j.plan.action.clone()
                },
                running: i == 0,
            })
            .collect();
        JobView {
            busy,
            title: if busy {
                self.jobs[0].plan.title.clone()
            } else {
                String::new()
            },
            detail: self.detail.clone(),
            percent: self.percent,
            waiting: if busy { self.jobs.len() - 1 } else { 0 },
            cancelling: busy && self.cancelling,
            queue,
        }
    }

    pub fn take_toasts(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.toasts)
    }

    pub fn take_finished(&mut self) -> Vec<(String, String, bool)> {
        std::mem::take(&mut self.finished)
    }
}

// Keep the JSON helper used by demo data and tests.
#[allow(dead_code)]
pub(crate) fn _sample_json() -> Value {
    json!({})
}
