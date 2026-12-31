//! The job queue and the steps of each change (install, remove, update, set-up).

use crate::devtools;
use crate::engine::{
    fetch_json_alt, mark_installed, row_for, shipped, slug, valid_name, Engine, JobState, FAUGUS,
    KALL,
};
use crate::types::*;
use serde_json::Value;
use std::collections::HashSet;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn cmd(title: &str, program: &str, args: &[&str], flatpak: bool) -> Step {
    Step::Cmd {
        title: title.to_string(),
        program: program.to_string(),
        args: args.iter().map(|s| s.to_string()).collect(),
        flatpak,
    }
}

fn flatpak(title: &str, args: &[&str]) -> Step {
    cmd(title, "flatpak", args, true)
}

fn conda_prog() -> String {
    devtools::program("conda")
}

impl Engine {
    pub fn job(&self) -> JobView {
        self.jobs_view()
    }

    pub(crate) fn enqueue(&mut self, plan: JobPlan) {
        self.jobs.push(JobState {
            plan,
            cancel: Arc::new(AtomicBool::new(false)),
        });
        if self.jobs.len() == 1 {
            self.start_next();
        }
    }

    pub(crate) fn start_next(&mut self) {
        if self.jobs.is_empty() {
            return;
        }
        self.cancelling = false;
        self.percent = -1;
        self.detail = self.jobs[0]
            .plan
            .steps
            .first()
            .map(|s| s.title().to_string())
            .unwrap_or_else(|| self.jobs[0].plan.title.clone());
        let plan = self.jobs[0].plan.clone();
        let flag = Arc::new(AtomicBool::new(false));
        self.jobs[0].cancel = flag.clone();
        let tx = self.tx.clone();
        let cats = self.cats();
        std::thread::spawn(move || crate::worker::run_job(plan, tx, flag, cats));
    }

    pub(crate) fn on_job_done(&mut self, ok: bool, detail: String, cancelled: bool) {
        if self.jobs.is_empty() {
            return;
        }
        let job = self.jobs.remove(0);
        if !job.plan.pending_key.is_empty() {
            self.pending.remove(&job.plan.pending_key);
        }
        let cancelled = cancelled || self.cancelling;
        self.cancelling = false;
        let message = if cancelled {
            format!("Cancelled: {}", job.plan.title)
        } else if ok {
            job.plan.done.clone()
        } else if detail.is_empty() {
            job.plan.failed.clone()
        } else {
            format!("{} {}", job.plan.failed, detail)
        };
        let tone = if cancelled {
            "info"
        } else if ok {
            "ok"
        } else {
            "error"
        };
        self.toasts.push((message.clone(), tone.into()));
        self.finished
            .push((job.plan.title.clone(), message.clone(), ok && !cancelled));
        self.add_history(&job.plan.title, &message, ok && !cancelled);
        self.detail.clear();
        self.percent = -1;
        if job.plan.set_up && ok {
            self.load_rows();
            if self.window && !self.demo {
                self.refresh_installed();
            }
        }
        if job.plan.kind == "flatpak" {
            self.refresh_sources();
        }
        self.refresh_installed();
        if ok && job.plan.title.starts_with("Updating") {
            self.check_updates();
        }
        if !self.jobs.is_empty() {
            self.start_next();
        }
    }

    pub fn cancel(&mut self, index: usize) {
        if index >= self.jobs.len() {
            return;
        }
        if index > 0 {
            let job = self.jobs.remove(index);
            if !job.plan.pending_key.is_empty() {
                self.pending.remove(&job.plan.pending_key);
            }
            let message = format!("Cancelled: {}", job.plan.title);
            self.add_history(&job.plan.title, &message, false);
            self.toasts.push((message, "info".into()));
            return;
        }
        if self.cancelling {
            return;
        }
        self.cancelling = true;
        self.jobs[0]
            .cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn cancel_pending(&mut self, key: &str) {
        if key.is_empty() {
            return;
        }
        if let Some(i) = self.jobs.iter().position(|j| j.plan.pending_key == key) {
            self.cancel(i);
        }
    }

    pub fn install(&mut self, item: &Item) {
        if !valid_name(&item.id) && item.kind != "appimage" {
            self.toasts
                .push(("That name can't be installed.".into(), "warn".into()));
            return;
        }
        let key = format!("{}:{}", item.kind, item.id);
        if self.pending.contains_key(&key) {
            self.toasts.push((
                format!("{} is already in the queue.", item.name),
                "info".into(),
            ));
            return;
        }
        if !self.demo && !crate::engine::ready(&item.kind, false) {
            if item.kind != "snap" {
                self.open_setup(&item.kind);
                return;
            }
            self.toasts.push((
                "The Snap service starts by itself when it's first used; try again in a moment."
                    .into(),
                "info".into(),
            ));
            return;
        }
        if !self.demo {
            self.pending.insert(key.clone(), "install".into());
        }
        self.enqueue_install(item.clone());
    }

    pub(crate) fn enqueue_install(&mut self, item: Item) {
        let kind = item.kind.clone();
        let id = item.id.clone();
        let name = item.name.clone();
        if self.demo {
            self.installed_ids
                .entry(kind.clone())
                .or_default()
                .insert(id);
            for r in &mut self.rows {
                if r.kind == kind {
                    mark_installed(&self.installed_ids, self.demo, &mut r.items);
                }
            }
            self.toasts
                .push((format!("{name} is installed."), "ok".into()));
            return;
        }
        let key = format!("{kind}:{id}");
        let done = format!("{name} is installed.");
        let failed = format!("{name} could not be installed.");
        if kind == "appimage" {
            let Some(repo) = (!item.repo.is_empty()).then(|| item.repo.clone()) else {
                self.pending.remove(&key);
                self.toasts.push((
                    format!("{name} can't be installed from here."),
                    "warn".into(),
                ));
                return;
            };
            let tx = self.tx.clone();
            let cats = self.cats();
            let item_clone = item.clone();
            std::thread::spawn(move || {
                let url = format!("{}/repos/{repo}/releases/latest", shipped("github"));
                let (d, ok) = fetch_json_alt(&url, 1, None, &cats);
                let mut asset = String::new();
                let mut link = String::new();
                let tag = d["tag_name"].as_str().unwrap_or("").to_string();
                for a in d["assets"].as_array().into_iter().flatten() {
                    let n = a["name"].as_str().unwrap_or("");
                    let image = n.to_ascii_lowercase().ends_with(".appimage");
                    let other_arch = ["arm", "aarch64", "i386", "i686"]
                        .iter()
                        .any(|x| n.to_ascii_lowercase().contains(x));
                    if image
                        && !other_arch
                        && (link.is_empty() || n.contains("x86_64") || n.contains("amd64"))
                    {
                        link = a["browser_download_url"].as_str().unwrap_or("").to_string();
                        asset = n.to_string();
                    }
                }
                if !ok || link.is_empty() {
                    link.clear();
                    asset.clear();
                }
                let icon_url = item_clone.icon.clone();
                let _ = tx.send(Ev::AppImageResolved {
                    item: item_clone,
                    url: link,
                    asset,
                    tag,
                    icon_url,
                });
            });
            return;
        }
        if kind == "android" {
            let tx = self.tx.clone();
            let cats = self.cats();
            let id2 = id.clone();
            let name2 = name.clone();
            let apk = format!("{}/{id}.apk", devtools::cache());
            std::thread::spawn(move || {
                let url = format!("{}/api/v1/packages/{id2}", shipped("fdroid"));
                let (d, ok) = fetch_json_alt(&url, 1, None, &cats);
                let code = d["suggestedVersionCode"].as_i64().unwrap_or(0);
                let link = if ok && code > 0 {
                    format!("{}/repo/{id2}_{code}.apk", shipped("fdroid"))
                } else {
                    String::new()
                };
                let _ = tx.send(Ev::AndroidResolved {
                    id: id2,
                    name: name2,
                    url: link,
                    apk,
                });
            });
            return;
        }
        let steps = self.install_steps(&item);
        if steps.is_empty() {
            self.pending.remove(&key);
            self.toasts.push((
                format!("{name} can't be installed from here."),
                "warn".into(),
            ));
            return;
        }
        self.enqueue(JobPlan {
            kind,
            title: format!("Installing {name}"),
            done,
            failed,
            action: "install".into(),
            pending_key: key,
            set_up: false,
            steps,
        });
    }

    pub(crate) fn on_appimage_resolved(
        &mut self,
        item: Item,
        url: String,
        asset: String,
        tag: String,
        icon_url: String,
    ) {
        let key = format!("{}:{}", item.kind, item.id);
        if url.is_empty() {
            self.pending.remove(&key);
            self.toasts.push((
                format!(
                    "{}'s release on GitHub has no AppImage for this computer.",
                    item.name
                ),
                "warn".into(),
            ));
            return;
        }
        let s = slug(&item.name);
        let file = format!("{}/{s}.AppImage", devtools::apps_dir());
        let icon = format!(
            "{}/icons/hicolor/128x128/apps/asimaos-appimage-{s}.png",
            devtools::share()
        );
        let mut steps = vec![Step::Download {
            title: format!("Downloading {asset}"),
            url,
            path: file.clone(),
            sha256: String::new(),
            sha256_url: String::new(),
        }];
        if !icon_url.is_empty() {
            steps.push(Step::Download {
                title: "Its icon".into(),
                url: icon_url,
                path: icon.clone(),
                sha256: String::new(),
                sha256_url: String::new(),
            });
        }
        steps.push(Step::Action {
            title: format!("Adding {} to the app menu", item.name),
            action: Action::WriteAppImageMenu {
                file,
                icon,
                name: item.name.clone(),
                slug: s,
                repo: item.repo.clone(),
                tag,
                comment: item.summary.clone(),
                categories: item.categories.clone(),
            },
        });
        self.enqueue(JobPlan {
            kind: "appimage".into(),
            title: format!("Installing {}", item.name),
            done: format!("{} is installed.", item.name),
            failed: format!("{} could not be installed.", item.name),
            action: "install".into(),
            pending_key: key,
            set_up: false,
            steps,
        });
    }

    pub(crate) fn on_android_resolved(
        &mut self,
        id: String,
        name: String,
        url: String,
        apk: String,
    ) {
        let key = format!("android:{id}");
        if url.is_empty() {
            self.pending.remove(&key);
            self.toasts
                .push((format!("F-Droid doesn't know {name}."), "warn".into()));
            return;
        }
        let steps = vec![
            Step::Download {
                title: format!("Downloading {name} from F-Droid"),
                url,
                path: apk.clone(),
                sha256: String::new(),
                sha256_url: String::new(),
            },
            cmd(
                &format!("Installing {name} in Android"),
                "waydroid",
                &["app", "install", &apk],
                false,
            ),
        ];
        self.enqueue(JobPlan {
            kind: "android".into(),
            title: format!("Installing {name}"),
            done: format!("{name} is installed."),
            failed: format!("{name} could not be installed."),
            action: "install".into(),
            pending_key: key,
            set_up: false,
            steps,
        });
    }

    fn install_steps(&self, it: &Item) -> Vec<Step> {
        let kind = it.kind.as_str();
        let id = it.id.as_str();
        let title = format!("Installing {}", it.name);
        match kind {
            "flatpak" => vec![flatpak(
                &title,
                &["install", "--system", "-y", "flathub", id],
            )],
            "snap" => {
                let body = if it.classic {
                    r#"{"action":"install","classic":true}"#
                } else {
                    r#"{"action":"install"}"#
                };
                vec![Step::Snap {
                    title,
                    method: "POST".into(),
                    path: format!("/v2/snaps/{id}"),
                    body: body.into(),
                }]
            }
            "nix" => vec![cmd(
                &title,
                &devtools::program("nix"),
                &["profile", "install", &format!("nixpkgs#{id}")],
                false,
            )],
            "homebrew" | "python" | "rust" | "conda" => {
                if kind == "conda" {
                    vec![cmd(
                        &title,
                        &conda_prog(),
                        &["create", "-y", "-n", id, "-c", "conda-forge", id],
                        false,
                    )]
                } else {
                    vec![cmd(
                        &title,
                        &devtools::program(kind),
                        &["install", id],
                        false,
                    )]
                }
            }
            "node" => vec![cmd(
                &title,
                &devtools::program("node"),
                &["install", "-g", id],
                false,
            )],
            "go" => vec![cmd(
                &title,
                &devtools::program("go"),
                &["install", &format!("{id}@latest")],
                false,
            )],
            "containers" => {
                let mut steps = Vec::new();
                let mut box_name = String::new();
                for r in &self.installed {
                    if r.kind == "containers" {
                        if let Some(first) = r.items.iter().find(|b| b.id != "junest") {
                            box_name = first.id.clone();
                            break;
                        }
                    }
                }
                if box_name.is_empty() {
                    box_name = "arch".into();
                    steps.push(cmd(
                        "Making a container from Arch Linux",
                        &devtools::program("containers"),
                        &[
                            "create",
                            "--yes",
                            "--name",
                            "arch",
                            "--image",
                            "docker.io/library/archlinux:latest",
                        ],
                        false,
                    ));
                }
                let pm = "sudo pacman -S --noconfirm \"$1\" || sudo apt-get install -y \"$1\" || sudo dnf install -y \"$1\" || sudo zypper -n install \"$1\" || sudo apk add \"$1\"";
                steps.push(cmd(
                    &title,
                    &devtools::program("containers"),
                    &["enter", &box_name, "--", "sh", "-c", pm, "sh", id],
                    false,
                ));
                let exp = "distrobox-export --app \"$1\" || distrobox-export --bin \"$(command -v \"$1\")\" --export-path \"$HOME/.local/bin\"";
                steps.push(cmd(
                    &format!("Adding {id} to your menu"),
                    &devtools::program("containers"),
                    &["enter", &box_name, "--", "sh", "-c", exp, "sh", id],
                    false,
                ));
                steps
            }
            _ => Vec::new(),
        }
    }

    pub fn remove(&mut self, it: &Item) {
        let kind = it.kind.clone();
        let name = it.name.clone();
        if self.demo {
            if let Some(s) = self.installed_ids.get_mut(&kind) {
                s.remove(&it.id);
            }
            self.toasts
                .push((format!("{name} is removed."), "ok".into()));
            return;
        }
        if kind == "windows" {
            self.tool(&kind, "faugus");
            return;
        }
        let key = format!("{kind}:{}", it.id);
        if self.pending.contains_key(&key) {
            self.toasts
                .push((format!("{name} is already in the queue."), "info".into()));
            return;
        }
        let steps = self.remove_steps(it);
        if steps.is_empty() {
            self.toasts
                .push((format!("{name} can't be removed from here."), "warn".into()));
            return;
        }
        self.pending.insert(key.clone(), "remove".into());
        self.enqueue(JobPlan {
            kind,
            title: format!("Removing {name}"),
            done: format!("{name} is removed."),
            failed: format!("{name} could not be removed."),
            action: "remove".into(),
            pending_key: key,
            set_up: false,
            steps,
        });
    }

    fn remove_steps(&self, it: &Item) -> Vec<Step> {
        let kind = it.kind.as_str();
        let id = it.id.as_str();
        let title = format!("Removing {}", it.name);
        match kind {
            "flatpak" => {
                let user = it.installation == "user";
                vec![flatpak(
                    &title,
                    &[
                        "uninstall",
                        if user { "--user" } else { "--system" },
                        "-y",
                        id,
                    ],
                )]
            }
            "snap" => vec![Step::Snap {
                title,
                method: "POST".into(),
                path: format!("/v2/snaps/{id}"),
                body: r#"{"action":"remove"}"#.into(),
            }],
            "appimage" => vec![Step::Action {
                title,
                action: Action::RemoveAppImage {
                    file: it.file.clone(),
                    entry: it.entry.clone(),
                    icon: it.icon.clone(),
                    command: it.command.clone(),
                },
            }],
            "android" => vec![cmd(&title, "waydroid", &["app", "remove", id], false)],
            "containers" => {
                if id == "junest" {
                    vec![Step::Action {
                        title,
                        action: Action::RemoveDir {
                            path: format!("{}/.junest", devtools::home()),
                        },
                    }]
                } else {
                    vec![cmd(
                        &title,
                        &devtools::program("containers"),
                        &["rm", "--force", id],
                        false,
                    )]
                }
            }
            "nix" => vec![cmd(
                &title,
                &devtools::program("nix"),
                &["profile", "remove", id],
                false,
            )],
            "homebrew" => vec![cmd(
                &title,
                &devtools::program("homebrew"),
                &["uninstall", id],
                false,
            )],
            "python" => vec![cmd(
                &title,
                &devtools::program("python"),
                &["uninstall", id],
                false,
            )],
            "node" => vec![cmd(
                &title,
                &devtools::program("node"),
                &["uninstall", "-g", id],
                false,
            )],
            "rust" => vec![cmd(
                &title,
                &devtools::program("rust"),
                &["uninstall", id],
                false,
            )],
            "go" => vec![Step::Action {
                title,
                action: Action::RemoveFiles {
                    paths: vec![format!("{}/go/bin/{id}", devtools::home())],
                },
            }],
            "conda" => vec![cmd(
                &title,
                &conda_prog(),
                &["env", "remove", "-y", "-n", id],
                false,
            )],
            _ => Vec::new(),
        }
    }

    fn update_steps(&self, kind: &str) -> Vec<Step> {
        let title = format!("Updating {}", row_for(kind).title);
        if !crate::engine::ready(kind, self.demo) {
            return Vec::new();
        }
        match kind {
            "flatpak" => vec![flatpak(&title, &["update", "-y"])],
            "snap" => vec![Step::Snap {
                title,
                method: "POST".into(),
                path: "/v2/snaps".into(),
                body: r#"{"action":"refresh"}"#.into(),
            }],
            "containers" => vec![cmd(
                &title,
                &devtools::program("containers"),
                &["upgrade", "--all"],
                false,
            )],
            "nix" => vec![cmd(
                &title,
                &devtools::program("nix"),
                &["profile", "upgrade", "--all"],
                false,
            )],
            "homebrew" => vec![
                cmd(&title, &devtools::program("homebrew"), &["update"], false),
                cmd(&title, &devtools::program("homebrew"), &["upgrade"], false),
            ],
            "python" => vec![cmd(
                &title,
                &devtools::program("python"),
                &["upgrade-all"],
                false,
            )],
            "node" => vec![cmd(
                &title,
                &devtools::program("node"),
                &["update", "-g"],
                false,
            )],
            "rust" => {
                let mut steps = Vec::new();
                for r in &self.installed {
                    if r.kind == "rust" {
                        for it in &r.items {
                            steps.push(cmd(
                                &title,
                                &devtools::program("rust"),
                                &["install", &it.id],
                                false,
                            ));
                        }
                    }
                }
                steps
            }
            "go" => {
                let mut steps = Vec::new();
                for r in &self.installed {
                    if r.kind == "go" {
                        for it in &r.items {
                            let bin = format!("{}/go/bin/{}", devtools::home(), it.id);
                            steps.push(cmd(
                                &title,
                                "sh",
                                &[
                                    "-c",
                                    "p=$(\"$0\" version -m \"$1\" | awk '$1 == \"path\" { print $2 }') && [ -n \"$p\" ] && \"$0\" install \"$p@latest\"",
                                    &devtools::program("go"),
                                    &bin,
                                ],
                                false,
                            ));
                        }
                    }
                }
                steps
            }
            "conda" => {
                let mut steps = Vec::new();
                for r in &self.installed {
                    if r.kind == "conda" {
                        for it in &r.items {
                            steps.push(cmd(
                                &title,
                                &conda_prog(),
                                &["update", "-y", "--all", "-n", &it.id],
                                false,
                            ));
                        }
                    }
                }
                steps
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn set_up_flow(&mut self, kind: &str) {
        if kind == "asimahub" {
            self.get_asima_hub();
            return;
        }
        if !self.set_up_here {
            self.open_setup(kind);
            return;
        }
        self.setup_then(kind);
    }

    fn setup_then(&mut self, kind: &str) {
        let title = row_for(kind).title;
        if self.demo {
            self.toasts
                .push((format!("Setting up {title}…"), "info".into()));
            return;
        }
        let done = format!("{title} is set up.");
        let failed = format!("{title} could not be set up.");
        if kind == "node" || kind == "go" {
            let node = kind == "node";
            let tx = self.tx.clone();
            let cats = self.cats();
            let kind_s = kind.to_string();
            std::thread::spawn(move || {
                let (d, ok) = if node {
                    fetch_json_alt(
                        &format!("{}/dist/index.json", shipped("nodejs")),
                        1,
                        None,
                        &cats,
                    )
                } else {
                    fetch_json_alt(&format!("{}/dl/?mode=json", shipped("go")), 1, None, &cats)
                };
                let mut url = String::new();
                let mut sum = String::new();
                let mut sum_url = String::new();
                if node {
                    for v in d.as_array().into_iter().flatten() {
                        if v["lts"].is_string() {
                            let ver = v["version"].as_str().unwrap_or("");
                            url = format!(
                                "{}/dist/{ver}/node-{ver}-linux-x64.tar.xz",
                                shipped("nodejs")
                            );
                            sum_url = format!("{}/dist/{ver}/SHASUMS256.txt", shipped("nodejs"));
                            break;
                        }
                    }
                } else {
                    let releases = d.as_array().cloned().unwrap_or_default();
                    if let Some(first) = releases.first() {
                        for f in first["files"].as_array().into_iter().flatten() {
                            if f["os"].as_str() == Some("linux")
                                && f["arch"].as_str() == Some("amd64")
                                && f["kind"].as_str() == Some("archive")
                            {
                                url = format!(
                                    "{}/dl/{}",
                                    shipped("go"),
                                    f["filename"].as_str().unwrap_or("")
                                );
                                sum = f["sha256"].as_str().unwrap_or("").to_string();
                            }
                        }
                    }
                }
                if !ok || url.is_empty() {
                    let _ = tx.send(Ev::SetupPlan {
                        plan: None,
                        error: format!("{title}'s download can't be found right now."),
                    });
                    return;
                }
                let archive = format!(
                    "{}/{}",
                    devtools::cache(),
                    url.rsplit('/').next().unwrap_or("download")
                );
                let dest = format!(
                    "{}/{}",
                    devtools::tools_dir(),
                    if node { "node" } else { "go" }
                );
                let steps = vec![
                    Step::Download {
                        title: format!("Downloading {}", url.rsplit('/').next().unwrap_or("")),
                        url,
                        path: archive.clone(),
                        sha256: sum,
                        sha256_url: sum_url,
                    },
                    cmd(
                        &format!("Unpacking {title}"),
                        "sh",
                        &[
                            "-c",
                            "rm -rf \"$1\" && mkdir -p \"$1\" && tar -xf \"$0\" -C \"$1\" --strip-components=1 && rm -f \"$0\"",
                            &archive,
                            &dest,
                        ],
                        false,
                    ),
                ];
                let _ = tx.send(Ev::SetupPlan {
                    plan: Some(JobPlan {
                        kind: kind_s,
                        title: format!("Setting up {title}"),
                        done,
                        failed,
                        action: String::new(),
                        pending_key: String::new(),
                        set_up: true,
                        steps,
                    }),
                    error: String::new(),
                });
            });
            return;
        }
        if kind == "conda" {
            let repo = shipped("miniforge");
            let Some(rest) = repo.strip_prefix("https://github.com/") else {
                self.toasts.push((
                    format!("{title}'s download can't be found right now."),
                    "warn".into(),
                ));
                return;
            };
            let slug_repo = rest.trim_end_matches('/').to_string();
            let tx = self.tx.clone();
            let cats = self.cats();
            let kind_s = kind.to_string();
            std::thread::spawn(move || {
                let url = format!("https://api.github.com/repos/{slug_repo}/releases/latest");
                let (d, ok) = fetch_json_alt(&url, 1, None, &cats);
                let tag = d["tag_name"].as_str().unwrap_or("");
                let mut link = String::new();
                let mut sum = String::new();
                let mut sum_url = String::new();
                for a in d["assets"].as_array().into_iter().flatten() {
                    let n = a["name"].as_str().unwrap_or("");
                    let is_installer = n.starts_with("Miniforge3-")
                        && n.ends_with("Linux-x86_64.sh")
                        && (n == format!("Miniforge3-{tag}-Linux-x86_64.sh")
                            || n == "Miniforge3-Linux-x86_64.sh"
                            || tag.is_empty());
                    let is_sum =
                        n.starts_with("Miniforge3-") && n.ends_with("Linux-x86_64.sh.sha256");
                    if link.is_empty() && is_installer {
                        link = a["browser_download_url"].as_str().unwrap_or("").to_string();
                        let digest = a["digest"].as_str().unwrap_or("");
                        if let Some(h) = digest.strip_prefix("sha256:") {
                            sum = h.to_string();
                        }
                    } else if sum_url.is_empty() && is_sum {
                        sum_url = a["browser_download_url"].as_str().unwrap_or("").to_string();
                    }
                }
                if !sum.is_empty() {
                    sum_url.clear();
                }
                if !ok || link.is_empty() || (sum.is_empty() && sum_url.is_empty()) {
                    let _ = tx.send(Ev::SetupPlan {
                        plan: None,
                        error: format!("{title}'s download can't be found right now."),
                    });
                    return;
                }
                let cache = devtools::cache();
                let script = format!("{cache}/Miniforge3.sh");
                let steps = vec![
                    Step::Download {
                        title: "Downloading Miniforge".into(),
                        url: link,
                        path: script.clone(),
                        sha256: sum,
                        sha256_url: sum_url,
                    },
                    cmd(
                        "Installing Conda (Miniforge)",
                        "bash",
                        &[
                            &script,
                            "-b",
                            "-u",
                            "-p",
                            &format!("{}/miniforge3", devtools::home()),
                        ],
                        false,
                    ),
                ];
                let _ = tx.send(Ev::SetupPlan {
                    plan: Some(JobPlan {
                        kind: kind_s,
                        title: format!("Setting up {title}"),
                        done,
                        failed,
                        action: String::new(),
                        pending_key: String::new(),
                        set_up: true,
                        steps,
                    }),
                    error: String::new(),
                });
            });
            return;
        }
        if kind == "containers" {
            let junest = format!("{}/.local/share/junest", devtools::home());
            let steps = vec![
                cmd(
                    "Getting JuNest",
                    "git",
                    &["clone", "--depth=1", &shipped("junest"), &junest],
                    false,
                ),
                cmd(
                    "Setting JuNest up (downloads Arch Linux)",
                    &format!("{junest}/bin/junest"),
                    &["setup"],
                    false,
                ),
            ];
            self.enqueue(JobPlan {
                kind: kind.into(),
                title: "Setting up JuNest".into(),
                done: "JuNest is set up.".into(),
                failed: "JuNest could not be set up.".into(),
                action: String::new(),
                pending_key: String::new(),
                set_up: true,
                steps,
            });
            return;
        }
        let steps = self.set_up_steps(kind);
        if steps.is_empty() {
            self.toasts
                .push((format!("{title} can't be set up here."), "warn".into()));
            return;
        }
        self.enqueue(JobPlan {
            kind: kind.into(),
            title: format!("Setting up {title}"),
            done,
            failed,
            action: String::new(),
            pending_key: String::new(),
            set_up: true,
            steps,
        });
    }

    fn set_up_steps(&self, kind: &str) -> Vec<Step> {
        let cache = devtools::cache();
        let home = devtools::home();
        match kind {
            "android" => vec![Step::Unit {
                title: "Downloading Android (about 1 GB)".into(),
                unit: "asimaos-android-setup.service".into(),
            }],
            "homebrew" => {
                let user = std::env::var("USER").unwrap_or_default();
                vec![
                    Step::Unit {
                        title: "Making Homebrew's folder (/home/linuxbrew)".into(),
                        unit: format!("asimaos-homebrew-setup@{user}.service"),
                    },
                    cmd(
                        "Getting Homebrew",
                        "sh",
                        &[
                            "-c",
                            "test -x \"$1/bin/brew\" || { rm -rf \"$1/Homebrew\" && git clone --depth=1 -q \"$0\" \"$1/Homebrew\" && ln -sf ../Homebrew/bin/brew \"$1/bin/brew\"; }",
                            &shipped("homebrew-git"),
                            "/home/linuxbrew/.linuxbrew",
                        ],
                        false,
                    ),
                    cmd(
                        "Bringing Homebrew up to date",
                        "/home/linuxbrew/.linuxbrew/bin/brew",
                        &["update", "--force", "--quiet"],
                        false,
                    ),
                ]
            }
            "windows" => vec![flatpak(
                "Installing Faugus Launcher from Flathub",
                &["install", "--system", "-y", "flathub", FAUGUS],
            )],
            "python" => vec![
                cmd(
                    "Making pipx's own Python environment",
                    "python3",
                    &[
                        "-m",
                        "venv",
                        &format!("{}/pipx-venv", devtools::tools_dir()),
                    ],
                    false,
                ),
                cmd(
                    "Installing pipx",
                    &format!("{}/pipx-venv/bin/pip", devtools::tools_dir()),
                    &["install", "--quiet", "pipx"],
                    false,
                ),
                Step::Action {
                    title: "Adding pipx to your programs".into(),
                    action: Action::Symlink {
                        target: format!("{}/pipx-venv/bin/pipx", devtools::tools_dir()),
                        link: format!("{home}/.local/bin/pipx"),
                    },
                },
            ],
            "rust" => vec![
                Step::Download {
                    title: "Downloading rustup".into(),
                    url: format!(
                        "{}/rustup/dist/x86_64-unknown-linux-gnu/rustup-init",
                        shipped("rust")
                    ),
                    path: format!("{cache}/rustup-init"),
                    sha256: String::new(),
                    sha256_url: format!(
                        "{}/rustup/dist/x86_64-unknown-linux-gnu/rustup-init.sha256",
                        shipped("rust")
                    ),
                },
                cmd(
                    "Installing Rust (rustup, cargo)",
                    "sh",
                    &[
                        "-c",
                        "chmod +x \"$0\" && \"$0\" -y --no-modify-path",
                        &format!("{cache}/rustup-init"),
                    ],
                    false,
                ),
            ],
            _ => Vec::new(),
        }
    }

    pub(crate) fn on_setup_plan(&mut self, plan: Option<JobPlan>, error: String) {
        match plan {
            Some(p) => self.enqueue(p),
            None => {
                if !error.is_empty() {
                    self.toasts.push((error, "warn".into()));
                }
            }
        }
    }

    pub fn get_asima_hub(&mut self) {
        if self.demo {
            self.toasts
                .push(("Installing Asima Hub…".into(), "info".into()));
            return;
        }
        let bundle = format!("{}/AsimaHub-x86_64.flatpak", devtools::cache());
        let steps = vec![
            Step::Download {
                title: "Downloading Asima Hub".into(),
                url: self.url_for("asimahub"),
                path: bundle.clone(),
                sha256: String::new(),
                sha256_url: String::new(),
            },
            flatpak(
                "Installing Asima Hub",
                &["install", "--system", "-y", "--bundle", &bundle],
            ),
            Step::Action {
                title: "Installing Asima Hub".into(),
                action: Action::RemoveFiles {
                    paths: vec![bundle],
                },
            },
        ];
        self.enqueue(JobPlan {
            kind: "flatpak".into(),
            title: "Getting Asima Hub".into(),
            done: "Asima Hub is installed.".into(),
            failed: "Asima Hub could not be installed.".into(),
            action: String::new(),
            pending_key: String::new(),
            set_up: false,
            steps,
        });
    }

    pub fn update_kind(&mut self, kind: &str) {
        if self.demo {
            self.toasts.push(("Up to date.".into(), "ok".into()));
            return;
        }
        let title = row_for(kind).title;
        if kind == "appimage" {
            let items: Vec<Item> = self
                .installed
                .iter()
                .find(|r| r.kind == "appimage")
                .map(|r| r.items.clone())
                .unwrap_or_default();
            for m in items {
                if !m.repo.is_empty() {
                    self.install(&m);
                    continue;
                }
                if m.update_info.is_empty() {
                    continue;
                }
                self.appimage_update_job(&m);
            }
            return;
        }
        let steps = self.update_steps(kind);
        if !steps.is_empty() {
            self.enqueue(JobPlan {
                kind: kind.into(),
                title: format!("Updating {title}"),
                done: format!("{title} is up to date."),
                failed: format!("Updating {title} failed."),
                action: "update".into(),
                pending_key: String::new(),
                set_up: false,
                steps,
            });
        }
    }

    pub fn update_all(&mut self) {
        for k in KALL {
            if crate::engine::ready(k, self.demo) && k != "android" && k != "windows" {
                self.update_kind(k);
            }
        }
    }

    pub fn check_updates(&mut self) {
        if self.demo {
            return;
        }
        self.updates.checking = true;
        self.updates.total = 0;
        self.updates.kinds.clear();
        self.updates_pending.clear();
        let kinds = ["flatpak", "snap", "appimage", "homebrew", "node"];
        for k in kinds {
            self.updates_pending.insert(k.to_string());
        }
        for k in kinds {
            self.spawn_count_updates(k);
        }
        if self.updates_pending.is_empty() {
            self.updates.checking = false;
        }
    }

    fn spawn_count_updates(&mut self, kind: &str) {
        let tx = self.tx.clone();
        let cats = self.cats();
        let kind_s = kind.to_string();
        let installed: Vec<Item> = self
            .installed
            .iter()
            .find(|r| r.kind == kind)
            .map(|r| r.items.clone())
            .unwrap_or_default();
        std::thread::spawn(move || {
            let names: Vec<String> = match kind_s.as_str() {
                "flatpak" => {
                    if devtools::find_in_path("flatpak").is_empty() {
                        Vec::new()
                    } else {
                        Command::new("flatpak")
                            .args(["remote-ls", "--updates", "--app", "--columns=name"])
                            .output()
                            .ok()
                            .map(|o| {
                                String::from_utf8_lossy(&o.stdout)
                                    .lines()
                                    .filter(|l| !l.trim().is_empty())
                                    .map(|l| l.trim().to_string())
                                    .collect()
                            })
                            .unwrap_or_default()
                    }
                }
                "snap" => {
                    let r = crate::snapd::request("GET", "/v2/find?select=refresh", None);
                    r["result"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| {
                            v["title"]
                                .as_str()
                                .or_else(|| v["name"].as_str())
                                .map(String::from)
                        })
                        .collect()
                }
                "homebrew" => {
                    let p = devtools::program("homebrew");
                    if p.is_empty() {
                        Vec::new()
                    } else {
                        Command::new(p)
                            .args(["outdated", "--quiet"])
                            .output()
                            .ok()
                            .map(|o| {
                                String::from_utf8_lossy(&o.stdout)
                                    .lines()
                                    .filter(|l| !l.trim().is_empty())
                                    .map(|l| l.trim().to_string())
                                    .collect()
                            })
                            .unwrap_or_default()
                    }
                }
                "node" => {
                    let p = devtools::program("node");
                    if p.is_empty() {
                        Vec::new()
                    } else {
                        Command::new(p)
                            .args(["outdated", "-g", "--json"])
                            .output()
                            .ok()
                            .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok())
                            .and_then(|v| v.as_object().map(|m| m.keys().cloned().collect()))
                            .unwrap_or_default()
                    }
                }
                "appimage" => {
                    let mut n = Vec::new();
                    for m in &installed {
                        if !m.repo.is_empty() {
                            let url =
                                format!("{}/repos/{}/releases/latest", shipped("github"), m.repo);
                            let (d, ok) = fetch_json_alt(&url, 6, None, &cats);
                            let tag = d["tag_name"].as_str().unwrap_or("");
                            if ok && !tag.is_empty() && tag != m.version {
                                n.push(m.name.clone());
                            }
                        } else if !m.update_info.is_empty()
                            && crate::actions::appimage_update_url(&m.file, &m.update_info, &cats)
                                .is_some()
                        {
                            n.push(m.name.clone());
                        }
                    }
                    n
                }
                _ => Vec::new(),
            };
            let _ = tx.send(Ev::Updates {
                kind: kind_s,
                names,
            });
        });
    }

    fn appimage_update_job(&mut self, m: &Item) {
        let Some(url) = crate::actions::appimage_update_url(&m.file, &m.update_info, &self.cats())
        else {
            return;
        };
        let file = m.file.clone();
        let name = m.name.clone();
        let mut steps = Vec::new();
        if self.keep_previous {
            steps.push(Step::Action {
                title: format!("Keeping the previous {name}"),
                action: Action::KeepPrevious { file: file.clone() },
            });
        }
        steps.push(Step::Download {
            title: format!("Downloading {name}"),
            url,
            path: file.clone(),
            sha256: String::new(),
            sha256_url: String::new(),
        });
        steps.push(Step::Action {
            title: format!("Making {name} runnable"),
            action: Action::ChmodExec { file },
        });
        self.enqueue(JobPlan {
            kind: "appimage".into(),
            title: format!("Updating {name}"),
            done: format!("{name} is up to date."),
            failed: format!("Updating {name} failed."),
            action: "update".into(),
            pending_key: String::new(),
            set_up: false,
            steps,
        });
    }

    pub fn check_updates_quietly(&mut self) -> i32 {
        self.check_updates();
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while self.updates.checking && std::time::Instant::now() < deadline {
            self.poll();
            std::thread::sleep(Duration::from_millis(100));
        }
        self.updates.total
    }
}

#[allow(dead_code)]
fn _time_marker() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[allow(dead_code)]
fn _unused(_: &HashSet<String>) {}
