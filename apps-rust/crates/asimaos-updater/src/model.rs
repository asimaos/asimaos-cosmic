//! Asima Updater's state: the installed system (from asimaos-updaterd's Status), the chosen
//! update file and its verification checks, the job's progress, and the message a person sees.

use crate::dbus;
use asimaos_ui::Step;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Updates,
    About,
}

#[derive(Debug, Clone, Default)]
pub struct System {
    pub name: String,
    pub release: String,
    pub version: String,
    pub previous_version: String,
    pub pending_version: String,
    pub hostname: String,
}

#[derive(Debug, Clone, Default)]
pub struct Check {
    pub title: String,
    pub detail: String,
    pub tone: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    Idle,
    Ready,
    Installing,
    Done,
    Error,
}

#[derive(Debug, Clone)]
pub struct PendingUpdate {
    pub state: UpdateState,
    pub path: Option<PathBuf>,
    pub file_name: String,
    pub file_size: f64,
    pub version: String,
    pub unpacked_size: f64,
    pub signer: String,
    pub foreign: bool,
    pub unsigned: bool,
    pub downgrade: bool,
    pub flavour_change: bool,
    pub product: String,
    pub reinstall: bool,
    pub blocked: bool,
    pub checks: Vec<Check>,
    pub steps: Vec<Step>,
    pub progress: f64,
    pub error_title: String,
    pub error_text: String,
}

impl Default for PendingUpdate {
    fn default() -> Self {
        Self {
            state: UpdateState::Idle,
            path: None,
            file_name: String::new(),
            file_size: 0.0,
            version: String::new(),
            unpacked_size: 0.0,
            signer: String::new(),
            foreign: false,
            unsigned: false,
            downgrade: false,
            flavour_change: false,
            product: String::new(),
            reinstall: false,
            blocked: false,
            checks: Vec::new(),
            steps: Vec::new(),
            progress: 0.0,
            error_title: String::new(),
            error_text: String::new(),
        }
    }
}

/// A confirm dialog (the same shape the Qt app uses).
#[derive(Debug, Clone)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub tone: String,
    pub confirm_text: String,
}

/// A short feedback message (toast).
#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub tone: String,
}

#[derive(Debug, Clone)]
pub struct App {
    pub demo: bool,
    pub page: Page,
    pub dark: bool,
    pub system: System,
    pub update: PendingUpdate,
    pub job: String,
    pub confirm: Option<Confirm>,
    pub toast: Option<Toast>,
    pub service_available: bool,
    pub demo_tick: f64,
    /// `--autotest-update`: install the file as soon as its verification passes.
    pub autotest: bool,
    /// `--screenshot FILE` and `--delay MS`: render, save a PNG and quit (like the Qt app).
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: std::time::Instant,
}

impl App {
    pub fn new(demo: bool, page: Page, dark: bool) -> Self {
        let mut app = Self {
            demo,
            page,
            dark,
            system: System::default(),
            update: PendingUpdate::default(),
            job: String::new(),
            confirm: None,
            toast: None,
            service_available: false,
            demo_tick: 0.0,
            autotest: false,
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: std::time::Instant::now(),
        };
        if demo {
            app.load_demo();
        } else {
            app.load_local_system();
        }
        app
    }

    pub fn palette(&self) -> asimaos_ui::Palette {
        if self.dark {
            asimaos_ui::Palette::dark()
        } else {
            asimaos_ui::Palette::light()
        }
    }

    pub fn load_local_system(&mut self) {
        let os = dbus::os_release();
        let core = os
            .get("IMAGE_VERSION")
            .or_else(|| os.get("VERSION_ID"))
            .cloned()
            .unwrap_or_else(|| "unknown".into());
        let version = os
            .get("DISPLAY_VERSION")
            .cloned()
            .unwrap_or_else(|| dbus::display_version(&core));
        let previous = dbus::slot_versions()
            .into_iter()
            .find(|v| v != &core)
            .map(|v| dbus::display_version(&v))
            .unwrap_or_default();
        let release = os
            .get("VERSION")
            .map(|v| v.trim_matches(|c| c == '(' || c == ')').to_string())
            .unwrap_or_else(|| version.clone());
        self.system = System {
            name: os.get("NAME").cloned().unwrap_or_else(|| "Asima OS".into()),
            release,
            version,
            previous_version: previous,
            pending_version: String::new(),
            hostname: dbus::run("hostname", &[]),
        };
    }

    pub fn load_demo(&mut self) {
        self.system = System {
            name: "Asima OS".into(),
            release: "2026.11.15.1".into(),
            version: "2026.11.15.1".into(),
            previous_version: "2026.11.01.2".into(),
            pending_version: String::new(),
            hostname: "asimaos".into(),
        };
        self.update = PendingUpdate::default();
    }

    /// Applies asimaos-updaterd's Status JSON (the start menu: the version that starts next after
    /// an update, or the backup to go back to).
    pub fn apply_status(&mut self, s: &serde_json::Value) {
        let running = dbus::display_version(s["version"].as_str().unwrap_or(""));
        let mut previous = String::new();
        let mut pending = String::new();
        if let Some(versions) = s["versions"].as_array() {
            for v in versions {
                let role = v["role"].as_str().unwrap_or("");
                let running_here = v["running"].as_bool().unwrap_or(false);
                let failed_start =
                    !v["blessed"].as_bool().unwrap_or(false) && v["triesLeft"].as_i64() == Some(0);
                if running_here || role == "failed" || failed_start {
                    continue;
                }
                if role == "current" {
                    pending = dbus::display_version(v["version"].as_str().unwrap_or(""));
                } else if role == "backup" {
                    previous = dbus::display_version(v["version"].as_str().unwrap_or(""));
                }
            }
        }
        self.system.version = running;
        self.system.previous_version = previous;
        self.system.pending_version = pending;
        self.service_available = true;
    }

    pub fn needs_service(&mut self, action: &str) {
        self.toast = Some(Toast {
            message: format!(
                "{action} needs the Asima Updater service, which isn't available on this computer."
            ),
            tone: "info".into(),
        });
    }

    /// The verification report from `VerifyUpdate` becomes the check rows the person sees.
    pub fn apply_verify(&mut self, path: PathBuf, name: String, size: f64, v: &serde_json::Value) {
        let problems: Vec<String> = v["problems"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| dbus::sentence(p.as_str().unwrap_or("")))
                    .collect()
            })
            .unwrap_or_default();
        let failed: Vec<String> = v["failed"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| c.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let why = |code: &str| -> String {
            failed
                .iter()
                .position(|c| c == code)
                .and_then(|i| problems.get(i).cloned())
                .unwrap_or_default()
        };
        let check = |title: &str, detail: String, tone: &str, value: &str| Check {
            title: title.to_string(),
            detail,
            tone: tone.to_string(),
            value: value.to_string(),
        };
        let signed_file = v["signed"]
            .as_bool()
            .or(v["signature"].as_bool())
            .unwrap_or(false);
        let trust = v["trust"].as_str().map(String::from).unwrap_or_else(|| {
            if signed_file {
                "release".into()
            } else {
                "unsigned".into()
            }
        });
        let signer = v["signer"].as_str().unwrap_or("").to_string();
        let foreign = v["foreign"].as_bool().unwrap_or(trust == "foreign");
        let unsigned = v["unsigned"].as_bool().unwrap_or(!signed_file);
        let downgrade = v["downgrade"].as_bool().unwrap_or(false);
        let flavour_change = v["flavourChange"].as_bool().unwrap_or(false);
        let product = v["product"].as_str().unwrap_or("").to_string();
        let refused = v["refused"].as_str().unwrap_or("").to_string();
        let ver = dbus::display_version(v["version"].as_str().unwrap_or(""));
        let cur = dbus::display_version(v["current"].as_str().unwrap_or(""));
        let same_version = v["sameVersion"].as_bool().unwrap_or(false)
            && failed.iter().all(|c| c == "same" || c == "space");
        let same_file = same_version && !flavour_change;
        let need_bytes = v["needBytes"].as_f64().unwrap_or(0.0) / if same_file { 2.0 } else { 1.0 };
        let free_bytes = v["freeBytes"].as_f64().unwrap_or(0.0);
        let space = if same_file {
            free_bytes >= need_bytes
        } else {
            !failed.iter().any(|c| c == "space")
        };
        let reinstall = same_file && space;

        let mut checks = Vec::new();
        if trust == "release" || trust == "chain" {
            checks.push(check(
                "Signed by Asima OS",
                "Release key".into(),
                "ok",
                "Valid",
            ));
        } else if trust == "foreign" {
            checks.push(check(
                "Signed by someone else",
                format!("Key {signer}"),
                "warn",
                "Foreign key",
            ));
        } else if trust == "unsigned" {
            checks.push(check(
                "No signature",
                "No key is included; install it only if you trust this file".into(),
                "warn",
                "Unsigned",
            ));
        }
        if refused == "damaged" {
            let detail = if why("damaged").is_empty() {
                problems.first().cloned().unwrap_or_default()
            } else {
                why("damaged")
            };
            checks.push(check("Complete and undamaged", detail, "error", "Damaged"));
        } else if v["partsChecked"].as_bool().unwrap_or(false) {
            checks.push(check(
                "Complete and undamaged",
                "Every part matches its checksum".into(),
                "ok",
                "Intact",
            ));
        }
        if !ver.is_empty() {
            if failed.iter().any(|c| c == "arch") {
                checks.push(check(
                    "Made for this computer",
                    why("arch"),
                    "error",
                    "Wrong type",
                ));
            }
            if flavour_change {
                checks.push(check(
                    "Changes the flavour",
                    "Your settings are reset and the old version is removed; your files stay"
                        .into(),
                    "warn",
                    "Switch",
                ));
            } else if same_version {
                checks.push(check(
                    "The version running now",
                    format!("Writes a fresh copy of {ver}"),
                    "ok",
                    "Same",
                ));
            } else if downgrade {
                checks.push(check(
                    "Older than this system",
                    format!("{cur} → {ver}"),
                    "warn",
                    "Older",
                ));
            } else {
                checks.push(check(
                    "Newer than this system",
                    format!("{cur} → {ver}"),
                    "ok",
                    "Newer",
                ));
            }
            checks.push(check(
                "Enough free space",
                format!(
                    "Needs {} · {} free",
                    asimaos_ui::bytes(need_bytes),
                    asimaos_ui::bytes(free_bytes)
                ),
                if space { "ok" } else { "error" },
                if space { "OK" } else { "Too little" },
            ));
        }
        let mut blocked = false;
        checks.extend(self.before_installing(&mut blocked));
        // The report came from the service, so the service is there (a file opened straight at
        // start never called Status first).
        self.service_available = true;
        let ok = v["ok"].as_bool().unwrap_or(false) || reinstall;
        let mut upd = PendingUpdate {
            state: if ok {
                UpdateState::Ready
            } else {
                UpdateState::Error
            },
            path: Some(path),
            file_name: name,
            file_size: size,
            version: ver,
            unpacked_size: v["unpackedSize"].as_f64().unwrap_or(0.0),
            signer,
            foreign,
            unsigned,
            downgrade,
            flavour_change,
            product,
            reinstall,
            blocked,
            checks,
            steps: Vec::new(),
            progress: 0.0,
            error_title: String::new(),
            error_text: String::new(),
        };
        if !ok {
            upd.error_title = match refused.as_str() {
                "damaged" => "This file is damaged or incomplete".into(),
                "newer-format" => "This update is too new for this version".into(),
                _ => "This update can't be installed".into(),
            };
            upd.error_text = problems.join("\n");
        }
        self.update = upd;
    }

    /// This computer, just before an update (Stable 1.12, after Shani OS): power (a battery that
    /// runs out half-way only costs a restart, but better not) and nothing big running that the
    /// restart would close. Only a nearly empty battery stops the install.
    pub fn before_installing(&self, blocked: &mut bool) -> Vec<Check> {
        let row = |title: &str, detail: String, tone: &str, value: &str| Check {
            title: title.into(),
            detail,
            tone: tone.into(),
            value: value.into(),
        };
        let mut out = Vec::new();
        let mut battery: i32 = -1;
        let mut mains = false;
        let mut charging = false;
        if self.demo {
            battery = 64;
            mains = true;
        } else if let Ok(rd) = std::fs::read_dir("/sys/class/power_supply") {
            for e in rd.flatten() {
                let p = e.path();
                let read = |f: &str| {
                    std::fs::read_to_string(p.join(f))
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                };
                let kind = read("type");
                if kind == "Mains" || kind == "USB" {
                    mains |= read("online") == "1";
                } else if kind == "Battery" && read("scope") != "Device" {
                    battery = read("capacity").parse().unwrap_or(-1);
                    charging |= read("status") == "Charging";
                }
            }
        }
        if battery < 0 || mains || charging {
            out.push(row(
                "Power",
                if battery < 0 {
                    "On mains power".into()
                } else {
                    format!("Charger plugged in · battery {battery} %")
                },
                "ok",
                "OK",
            ));
        } else if battery < 20 {
            *blocked = true;
            out.push(row(
                "Power",
                format!("Battery {battery} %: plug the charger in first"),
                "error",
                "Too low",
            ));
        } else {
            out.push(row(
                "Power",
                format!("On battery, {battery} %: the charger is better plugged in"),
                if battery < 40 { "warn" } else { "ok" },
                if battery < 40 { "Low" } else { "OK" },
            ));
        }
        let mut running: Vec<&str> = Vec::new();
        if !self.demo {
            // A game (GameMode): `gamemoded -s` prints "gamemode is active" / "inactive" (session bus).
            if dbus::run("gamemoded", &["-s"])
                .to_lowercase()
                .contains("active")
            {
                running.push("a game");
            }
            if !dbus::run("virsh", &["-c", "qemu:///session", "list", "--name"]).is_empty() {
                running.push("a virtual machine");
            }
        }
        if running.is_empty() {
            out.push(row(
                "Nothing big running",
                "No game or virtual machine that the restart would close".into(),
                "ok",
                "OK",
            ));
        } else {
            out.push(row(
                "Still running",
                format!(
                    "{}: finish first, the restart afterwards closes it",
                    running.join(" and ")
                ),
                "warn",
                "Running",
            ));
        }
        out
    }

    /// Starts the install of the chosen file (the running version's own file: a fresh copy, D21).
    pub fn begin_installing(&mut self) {
        let switch = self.update.flavour_change;
        self.update.state = UpdateState::Installing;
        self.update.progress = 0.0;
        self.update.steps = vec![
            Step {
                title: "Check update file".into(),
                detail: "Every part matches its checksum".into(),
                state: "done".into(),
            },
            Step {
                title: "Write Asima OS".into(),
                detail: "Starting…".into(),
                state: "active".into(),
            },
            Step {
                title: if switch {
                    "Remove the old version".into()
                } else {
                    "Keep two versions".into()
                },
                detail: if switch {
                    "Settings are reset; your files stay".into()
                } else {
                    "Your current version stays as the fallback".into()
                },
                state: "pending".into(),
            },
        ];
    }

    pub fn on_job_progress(&mut self, job: &str, progress: f64, step: &str, detail: &str) {
        // ApplyUpdate's reply (the job id) can arrive after the first signals: adopt it.
        if self.job.is_empty() && self.update.state == UpdateState::Installing {
            self.job = job.to_string();
        }
        if job != self.job {
            return;
        }
        let switch = self.update.flavour_change;
        let st = |from: f64, to: f64| -> String {
            if progress >= to {
                "done".into()
            } else if progress >= from {
                "active".into()
            } else {
                "pending".into()
            }
        };
        self.update.state = UpdateState::Installing;
        self.update.progress = progress;
        self.update.steps = vec![
            Step {
                title: "Check update file".into(),
                detail: "Every part matches its checksum".into(),
                state: "done".into(),
            },
            Step {
                title: "Write Asima OS".into(),
                detail: if step == "write" {
                    detail.to_string()
                } else {
                    String::new()
                },
                state: st(0.05, 0.9),
            },
            Step {
                title: if switch {
                    "Remove the old version".into()
                } else {
                    "Keep two versions".into()
                },
                detail: if switch {
                    "Settings are reset; your files stay".into()
                } else {
                    "Your current version stays as the fallback".into()
                },
                state: st(0.9, 1.0),
            },
        ];
    }

    pub fn on_job_finished(&mut self, job: &str, ok: bool, message: &str) {
        if self.job.is_empty() && self.update.state == UpdateState::Installing {
            self.job = job.to_string();
        }
        if job != self.job {
            return;
        }
        if ok {
            self.on_job_progress(job, 1.0, "finish", "");
        }
        self.job.clear();
        if ok {
            self.update.state = UpdateState::Done;
            self.toast = Some(Toast {
                message: message.to_string(),
                tone: "ok".into(),
            });
        } else {
            self.update.state = UpdateState::Error;
            self.update.error_title = "The update was not installed".into();
            self.update.error_text = format!("{message} Nothing was changed.");
        }
    }

    /// Demo states for screenshots: update-ready, update-error, update-installing, update-done.
    pub fn set_demo_state(&mut self, state: &str) {
        if state == "update-ready" || state == "update-error" {
            self.set_demo_ready();
            if state == "update-error" {
                self.update.state = UpdateState::Error;
                self.update.error_title = "This update can't be installed".into();
                self.update.error_text =
                    "The file is damaged or its keys are broken, so nothing was changed. Download the update again.".into();
            }
        } else if state == "update-installing" {
            self.set_demo_ready();
            self.demo_tick = 0.62;
            self.apply_demo_progress();
        } else if state == "update-done" {
            self.set_demo_ready();
            self.demo_tick = 1.0;
            self.apply_demo_progress();
            self.update.state = UpdateState::Done;
        }
    }

    fn set_demo_ready(&mut self) {
        let mut blocked = false;
        let mut checks = vec![
            Check {
                title: "Signed by Asima OS".into(),
                detail: "Release key".into(),
                tone: "ok".into(),
                value: "Valid".into(),
            },
            Check {
                title: "Complete and undamaged".into(),
                detail: "Every part matches its signed checksum".into(),
                tone: "ok".into(),
                value: "Intact".into(),
            },
            Check {
                title: "Newer than this system".into(),
                detail: "2026.11.15.1 → 2026.11.29.1".into(),
                tone: "ok".into(),
                value: "Newer".into(),
            },
            Check {
                title: "Enough free space".into(),
                detail: "Needs 10 GB · 687 GB free".into(),
                tone: "ok".into(),
                value: "OK".into(),
            },
        ];
        checks.extend(self.before_installing(&mut blocked));
        self.update = PendingUpdate {
            state: UpdateState::Ready,
            path: None,
            file_name: "asimaos-2026.11.29.1-x86_64.aosupd".into(),
            file_size: 1.93e9,
            version: "2026.11.29.1".into(),
            unpacked_size: 5.1e9,
            checks,
            blocked,
            ..PendingUpdate::default()
        };
    }

    pub fn apply_demo_progress(&mut self) {
        let p = self.demo_tick;
        let st = |from: f64, to: f64| -> String {
            if p >= to {
                "done".into()
            } else if p >= from {
                "active".into()
            } else {
                "pending".into()
            }
        };
        self.update.state = if p >= 1.0 {
            UpdateState::Done
        } else {
            UpdateState::Installing
        };
        self.update.progress = p;
        let mut steps = vec![
            Step {
                title: "Check update file".into(),
                detail: "Every part matches its checksum".into(),
                state: st(0.0, 0.08),
            },
            Step {
                title: "Check free space".into(),
                detail: "687 GB free".into(),
                state: st(0.08, 0.14),
            },
            Step {
                title: "Write system image".into(),
                detail: if st(0.14, 0.82) == "pending" {
                    String::new()
                } else {
                    format!(
                        "{:.1} GB of 5.1 GB",
                        ((p - 0.14) / 0.68).clamp(0.0, 1.0) * 5.1
                    )
                },
                state: st(0.14, 0.82),
            },
            Step {
                title: "Write integrity data".into(),
                detail: String::new(),
                state: st(0.82, 0.95),
            },
            Step {
                title: "Add boot entry".into(),
                detail: "Your current version stays as the fallback".into(),
                state: st(0.95, 1.0),
            },
        ];
        if p >= 1.0 {
            steps.iter_mut().for_each(|s| s.state = "done".into());
        }
        self.update.steps = steps;
    }

    /// The primary action's label for the chosen file (same rules as UpdatesPage.qml).
    pub fn action_label(&self) -> String {
        if self.update.reinstall {
            "Reinstall this version".into()
        } else if self.update.flavour_change {
            "Switch flavour".into()
        } else if self.update.downgrade {
            "Install older version".into()
        } else {
            "Install update".into()
        }
    }

    /// The confirmation before installing (same words as UpdatesPage.qml).
    pub fn confirm_install(&self) -> Confirm {
        let up = &self.update;
        let mut title = format!("Install Asima OS {}?", up.version);
        let mut text = "Your current version stays as the fallback.".to_string();
        let mut tone = "accent".to_string();
        let mut confirm_text = "Install update".to_string();
        if up.flavour_change {
            title = format!(
                "Switch to {}?",
                if up.product.is_empty() {
                    "the other flavour".into()
                } else {
                    up.product.clone()
                }
            );
            text = "This changes the flavour: your settings are reset on the first start and the old version is removed afterwards. Your files stay.".into();
            tone = "warn".into();
            confirm_text = "Switch flavour".into();
        } else if up.reinstall {
            title = format!("Reinstall Asima OS {}?", up.version);
            text = "Writes a fresh copy of this version. Your files and settings stay.".into();
            confirm_text = "Reinstall".into();
        } else if up.downgrade {
            title = format!("Go back to Asima OS {}?", up.version);
            text = "This installs an older version. Settings made by the newer version may not all work; your files stay.".into();
            tone = "warn".into();
            confirm_text = "Install older version".into();
        }
        if up.unsigned {
            text += "\n\nThis file has no signature or key. Only continue if you trust where it came from.";
        } else if up.foreign {
            text += &format!(
                "\n\nThis file was signed by someone else (key {}).",
                up.signer
            );
        }
        Confirm {
            title,
            text,
            tone,
            confirm_text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(true, Page::Updates, true)
    }

    #[test]
    fn demo_ready_update_has_checks() {
        let mut a = app();
        a.set_demo_state("update-ready");
        assert_eq!(a.update.state, UpdateState::Ready);
        assert!(a
            .update
            .checks
            .iter()
            .any(|c| c.title == "Signed by Asima OS"));
        assert!(!a.update.blocked);
        assert_eq!(a.action_label(), "Install update");
    }

    #[test]
    fn demo_error_and_done() {
        let mut a = app();
        a.set_demo_state("update-error");
        assert_eq!(a.update.state, UpdateState::Error);
        assert!(a.update.error_title.contains("can't be installed"));
        let mut b = app();
        b.set_demo_state("update-done");
        assert_eq!(b.update.state, UpdateState::Done);
        assert!(b.update.steps.iter().all(|s| s.state == "done"));
        assert_eq!(b.update.progress, 1.0);
    }

    #[test]
    fn confirm_words_follow_the_file() {
        let mut a = app();
        a.set_demo_state("update-ready");
        assert_eq!(a.confirm_install().confirm_text, "Install update");
        a.update.downgrade = true;
        assert_eq!(a.confirm_install().confirm_text, "Install older version");
        a.update.downgrade = false;
        a.update.flavour_change = true;
        a.update.product = "Asima OS".into();
        assert!(a.confirm_install().title.contains("Switch to Asima OS?"));
        a.update.flavour_change = false;
        a.update.reinstall = true;
        assert_eq!(a.confirm_install().confirm_text, "Reinstall");
        a.update.unsigned = true;
        assert!(a.confirm_install().text.contains("no signature"));
    }

    #[test]
    fn verify_report_becomes_checks() {
        let mut a = app();
        let report = serde_json::json!({
            "ok": true, "signed": true, "trust": "release", "signer": "AB",
            "partsChecked": true, "version": "2027.01.03", "current": "2027.01.02",
            "sameVersion": false, "downgrade": false, "flavourChange": false,
            "unpackedSize": 5.0e9, "freeBytes": 9.0e10, "needBytes": 7.5e9,
            "failed": [], "problems": [],
        });
        a.apply_verify(
            PathBuf::from("/tmp/x.aosupd"),
            "x.aosupd".into(),
            1.0e9,
            &report,
        );
        assert_eq!(a.update.state, UpdateState::Ready);
        assert!(a
            .update
            .checks
            .iter()
            .any(|c| c.title == "Newer than this system"));
        assert!(a.update.checks.iter().any(|c| c.value == "Intact"));
        assert!(a
            .update
            .checks
            .iter()
            .any(|c| c.title == "Enough free space" && c.tone == "ok"));
    }

    #[test]
    fn same_version_becomes_reinstall() {
        let mut a = app();
        let report = serde_json::json!({
            "ok": false, "signed": true, "trust": "release", "partsChecked": false,
            "version": "2027.01.03", "current": "2027.01.03", "sameVersion": true,
            "failed": ["same"], "problems": ["the same version"], "freeBytes": 1.0e10, "needBytes": 1.0e10,
        });
        a.apply_verify(
            PathBuf::from("/tmp/x.aosupd"),
            "x.aosupd".into(),
            1.0e9,
            &report,
        );
        assert!(a.update.reinstall);
        assert_eq!(a.update.state, UpdateState::Ready);
        assert_eq!(a.action_label(), "Reinstall this version");
    }

    #[test]
    fn status_json_fills_the_sidebar() {
        let mut a = App::new(false, Page::Updates, false);
        let s = serde_json::json!({
            "version": "2027.01.03",
            "versions": [
                {"version": "2027.01.03", "running": true, "role": "backup", "blessed": true},
                {"version": "2027.01.02.1", "running": false, "role": "current", "blessed": false, "triesLeft": 5},
            ]
        });
        a.apply_status(&s);
        assert_eq!(a.system.version, "2027.01.03");
        assert_eq!(a.system.pending_version, "2027.01.02");
        assert!(a.service_available);
    }

    #[test]
    fn job_progress_and_finish() {
        let mut a = app();
        a.set_demo_state("update-ready");
        a.begin_installing();
        a.job = "j1".into();
        a.on_job_progress("j1", 0.5, "write", "2.9 of 5.1 GB");
        assert_eq!(a.update.state, UpdateState::Installing);
        assert_eq!(a.update.steps[1].state, "active");
        a.on_job_finished("j1", true, "Asima OS 2027.01.03 is installed.");
        assert_eq!(a.update.state, UpdateState::Done);
        assert!(a.toast.is_some());
        a.job = "j2".into();
        a.on_job_finished("j2", false, "broken");
        assert_eq!(a.update.state, UpdateState::Error);
        assert!(a.update.error_text.contains("Nothing was changed"));
    }

    #[test]
    fn signals_starting_before_the_job_reply_are_adopted() {
        let mut a = app();
        a.set_demo_state("update-ready");
        a.begin_installing();
        a.on_job_progress("update-7", 0.2, "write", "1.0 of 5.1 GB");
        assert_eq!(a.job, "update-7");
        assert_eq!(a.update.steps[1].state, "active");
        a.on_job_finished(
            "update-7",
            true,
            "Asima OS 2027.01.03 is installed. Restart to start it.",
        );
        assert_eq!(a.update.state, UpdateState::Done);
    }

    #[test]
    fn display_version_drops_the_old_compat_part() {
        assert_eq!(dbus::display_version("2027.01.02.1"), "2027.01.02");
        assert_eq!(dbus::display_version("2027.01.03"), "2027.01.03");
        assert_eq!(dbus::display_version("2026.12.20.1"), "2026.12.20.1");
    }
}
