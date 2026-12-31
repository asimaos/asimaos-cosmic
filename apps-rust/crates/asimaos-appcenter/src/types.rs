//! App Center's data shapes and engine events (the same fields the Qt app exposed as maps).

use std::sync::mpsc::Sender;

#[derive(Debug, Clone, Default)]
pub struct Item {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub summary: String,
    pub icon: String,
    pub version: String,
    pub installed: bool,
    pub needs_setup: bool,
    pub missing: bool,
    pub repo: String,
    pub categories: Vec<String>,
    pub classic: bool,
    pub container: bool,
    pub file: String,
    pub entry: String,
    pub update_info: String,
    pub command: String,
    pub installation: String,
}

impl Item {
    pub fn new(kind: &str, id: &str, name: &str, summary: &str, icon: &str, version: &str) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
            name: if name.is_empty() {
                id.to_string()
            } else {
                name.to_string()
            },
            summary: summary.into(),
            icon: icon.into(),
            version: version.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub icon: String,
    pub state: String,
    pub message: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Default)]
pub struct Tool {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Default)]
pub struct InstalledRow {
    pub kind: String,
    pub title: String,
    pub icon: String,
    pub ready: bool,
    pub items: Vec<Item>,
    pub tools: Vec<Tool>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateKind {
    pub kind: String,
    pub title: String,
    pub count: i32,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Updates {
    pub checking: bool,
    pub total: i32,
    pub kinds: Vec<UpdateKind>,
}

#[derive(Debug, Clone, Default)]
pub struct KindInfo {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub ready: bool,
    pub available: bool,
    pub needs_setup: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Source {
    pub kind: String,
    pub title: String,
    pub icon: String,
    pub source: String,
    pub detail: String,
    pub enabled: bool,
    pub ready: bool,
    pub needs_setup: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Remote {
    pub name: String,
    pub title: String,
    pub url: String,
    pub installation: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    pub id: String,
    pub title: String,
    pub url: String,
    pub added: String,
    pub first: bool,
}

#[derive(Debug, Clone, Default)]
pub struct QueueEntry {
    pub index: usize,
    pub key: String,
    pub kind: String,
    pub set_up: bool,
    pub title: String,
    pub action: String,
    pub running: bool,
}

#[derive(Debug, Clone, Default)]
pub struct JobView {
    pub busy: bool,
    pub title: String,
    pub detail: String,
    pub percent: i32,
    pub waiting: usize,
    pub cancelling: bool,
    pub queue: Vec<QueueEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct FileInfo {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub size: f64,
    pub ok: bool,
    pub problem: String,
}

#[derive(Debug, Clone, Default)]
pub struct Permission {
    pub icon: String,
    pub title: String,
    pub risky: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Rating {
    pub average: f64,
    pub total: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Details {
    pub id: String,
    pub kind: String,
    pub item: Item,
    pub name: String,
    pub icon: String,
    pub summary: String,
    pub version: String,
    pub loading: bool,
    pub developer: String,
    pub description: Vec<String>,
    pub screenshots: Vec<String>,
    pub license: String,
    pub homepage: String,
    pub download_size: f64,
    pub installed_size: f64,
    pub permissions: Vec<Permission>,
    pub rating: Option<Rating>,
}

#[derive(Debug, Clone, Default)]
pub struct HistoryEntry {
    pub when: String,
    pub title: String,
    pub message: String,
    pub ok: bool,
}

#[derive(Debug, Clone)]
pub enum Action {
    WriteFile {
        path: String,
        content: String,
    },
    WriteAppImageMenu {
        file: String,
        icon: String,
        name: String,
        slug: String,
        repo: String,
        tag: String,
        comment: String,
        categories: Vec<String>,
    },
    RemoveFiles {
        paths: Vec<String>,
    },
    RemoveAppImage {
        file: String,
        entry: String,
        icon: String,
        command: String,
    },
    KeepPrevious {
        file: String,
    },
    ChmodExec {
        file: String,
    },
    PlaceAppImage {
        src: String,
        dest: String,
        slug: String,
        title: String,
        as_command: bool,
    },
    RemoveDir {
        path: String,
    },
    Symlink {
        target: String,
        link: String,
    },
}

#[derive(Debug, Clone)]
pub enum Step {
    Cmd {
        title: String,
        program: String,
        args: Vec<String>,
        flatpak: bool,
    },
    Download {
        title: String,
        url: String,
        path: String,
        sha256: String,
        sha256_url: String,
    },
    Snap {
        title: String,
        method: String,
        path: String,
        body: String,
    },
    Unit {
        title: String,
        unit: String,
    },
    Action {
        title: String,
        action: Action,
    },
}

impl Step {
    pub fn title(&self) -> &str {
        match self {
            Step::Cmd { title, .. }
            | Step::Download { title, .. }
            | Step::Snap { title, .. }
            | Step::Unit { title, .. }
            | Step::Action { title, .. } => title,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct JobPlan {
    pub kind: String,
    pub title: String,
    pub done: String,
    pub failed: String,
    pub action: String,
    pub pending_key: String,
    pub set_up: bool,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Ev {
    Rows {
        generation: u64,
        kind: String,
        items: Vec<Item>,
        state: String,
        message: String,
    },
    Installed {
        kind: String,
        items: Vec<Item>,
        tools: Vec<Tool>,
    },
    Sources {
        remotes: Vec<Remote>,
    },
    Updates {
        kind: String,
        names: Vec<String>,
    },
    DetailsAppstream {
        id: String,
        description: Vec<String>,
        screenshots: Vec<String>,
        license: String,
        developer: String,
        homepage: String,
        summary: String,
        version: String,
    },
    DetailsSummary {
        id: String,
        download: f64,
        installed: f64,
        permissions: Vec<Permission>,
    },
    DetailsRatings {
        id: String,
        average: f64,
        total: i32,
    },
    JobProgress {
        detail: String,
        percent: i32,
    },
    JobDone {
        ok: bool,
        detail: String,
        cancelled: bool,
    },
    Toast {
        message: String,
        tone: String,
    },
    AppImageResolved {
        item: Item,
        url: String,
        asset: String,
        tag: String,
        icon_url: String,
    },
    AndroidResolved {
        id: String,
        name: String,
        url: String,
        apk: String,
    },
    SetupPlan {
        plan: Option<JobPlan>,
        error: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct CatCfg {
    pub shipped: String,
    pub added: String,
    pub first: bool,
}

#[allow(dead_code)]
pub fn _sender_marker(_: &Sender<Ev>) {}
