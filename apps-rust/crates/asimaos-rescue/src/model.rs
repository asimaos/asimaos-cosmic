//! Asima Rescue's state (D70, D87): the engine's status, the jobs it runs, and the pages' data.
//! System mode drives `asimaos-rescue-engine` (`status --json`, then one action with JSON event
//! lines on stdout), and sbatches; demo mode is the sample computer (screenshots).

use serde_json::Value;
use std::process::Stdio;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Home,
    Unlock,
    Disk,
    Restore,
    Settings,
    Reinstall,
    Keys,
    Reset,
    Wipe,
    Job,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub size: f64,
}

#[derive(Debug, Clone)]
pub struct UpdateFile {
    pub path: String,
    pub version: String,
    pub size: f64,
    pub older: bool,
    pub device: String,
    pub foreign: String,
    pub unsigned: bool,
    pub flavour_change: bool,
    pub product: String,
    pub signer: String,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub id: String,
    pub title: String,
    pub state: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct Job {
    pub action: String,
    pub title: String,
    /// idle | running | done | error
    pub state: String,
    pub progress: f64,
    pub detail: String,
    pub steps: Vec<Step>,
    pub message: String,
    pub code: String,
    pub recovery_key: String,
    pub details: String,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub version: String,
    pub previous_version: String,
    pub reason: String,
    pub disk_model: String,
    pub disk_size: f64,
    pub disk_serial: String,
    pub encrypted: bool,
    pub unlocked: bool,
    pub secure_boot: String,

    pub tpm_enrolled: bool,
    pub free_bytes: f64,
    pub total_bytes: f64,
    pub reserve_bytes: f64,
    pub startup_keyboard: String,
}

impl Status {
    pub fn locked(&self) -> bool {
        self.encrypted && !self.unlocked
    }
    pub fn serial_tail(&self) -> String {
        if self.disk_serial.len() >= 4 {
            self.disk_serial[self.disk_serial.len() - 4..].to_string()
        } else {
            "ERASE".into()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub tone: String,
    pub confirm_text: String,
    pub other_text: String,
    pub required_word: String,
    pub action: String,
}

pub struct App {
    pub demo: bool,
    pub dark: bool,
    pub page: Page,
    pub after_unlock: Option<Page>,
    pub status: Status,
    pub snapshots: Vec<Snapshot>,
    pub settings_snapshots: Vec<Snapshot>,
    pub update_files: Vec<UpdateFile>,
    pub job: Job,
    pub chosen_snapshot: String,
    pub chosen_settings: String,
    pub chosen_file: String,
    pub unlock_secret: String,
    pub unlock_problem: String,
    pub unlock_busy: bool,
    pub admin_name: String,
    pub admin_password: String,
    pub trust_checked: bool,
    pub reset_pass: String,
    pub reset_repeat: String,
    pub confirm: Option<Confirm>,
    pub confirm_word: String,
    pub toast: Option<(String, String)>,
    pub quit: bool,
}

impl App {
    pub fn new(demo: bool, dark: bool, page: &str, state: &str, _width: u32, _height: u32) -> Self {
        let mut app = Self {
            demo,
            dark,
            page: parse_page(page),
            after_unlock: None,
            status: Status::default(),
            snapshots: Vec::new(),
            settings_snapshots: Vec::new(),
            update_files: Vec::new(),
            job: Job::default(),
            chosen_snapshot: String::new(),
            chosen_settings: String::new(),
            chosen_file: String::new(),
            unlock_secret: String::new(),
            unlock_problem: String::new(),
            unlock_busy: false,
            admin_name: String::new(),
            admin_password: String::new(),
            trust_checked: false,
            reset_pass: String::new(),
            reset_repeat: String::new(),
            confirm: None,
            confirm_word: String::new(),
            toast: None,
            quit: false,
        };
        if demo {
            app.load_demo();
        } else {
            app.reload_status();
        }
        if !state.is_empty() {
            app.set_demo_state(state);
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

    fn load_demo(&mut self) {
        self.status = Status {
            version: "2026.11.15.1".into(),
            previous_version: "2026.11.01.2".into(),
            reason: "Asima OS 2026.11.15.1 didn't finish starting three times in a row.".into(),
            disk_model: "Samsung SSD 990 PRO 1TB".into(),
            disk_size: 1_000_204_886_016.0,
            disk_serial: "S6Z2NJ0W817K2Q".into(),
            encrypted: true,
            unlocked: false,
            secure_boot: "on".into(),
            tpm_enrolled: true,
            free_bytes: 1.4e9,
            total_bytes: 1_000_204_886_016.0,
            reserve_bytes: 2e9,
            startup_keyboard: "us".into(),
        };
        self.snapshots = vec![
            Snapshot {
                id: "@snapshots/home/2026-11-16-0300".into(),
                title: "Today, 03:00".into(),
                kind: "daily".into(),
                size: 212e6,
            },
            Snapshot {
                id: "@snapshots/home/2026-11-15-0300".into(),
                title: "Yesterday, 03:00".into(),
                kind: "daily".into(),
                size: 1.1e9,
            },
            Snapshot {
                id: "@snapshots/home/2026-11-14-0300".into(),
                title: "14 November, 03:00".into(),
                kind: "daily".into(),
                size: 0.9e9,
            },
            Snapshot {
                id: "@snapshots/update/2026.11.15.1/home".into(),
                title: "Before the update to 2026.11.15.1".into(),
                kind: "update".into(),
                size: 3.4e9,
            },
        ];
        self.settings_snapshots = vec![
            Snapshot {
                id: "@snapshots/data/2026-11-16-0300".into(),
                title: "Today, 03:00".into(),
                kind: "daily".into(),
                size: -1.0,
            },
            Snapshot {
                id: "@snapshots/data/2026-11-15-0300".into(),
                title: "Yesterday, 03:00".into(),
                kind: "daily".into(),
                size: -1.0,
            },
            Snapshot {
                id: "@snapshots/update/2026.11.15.1/data".into(),
                title: "Before the update to 2026.11.15.1".into(),
                kind: "update".into(),
                size: -1.0,
            },
        ];
        self.update_files = vec![
            UpdateFile {
                path: "/run/rescue/usb/asimaos-2026.11.15.1.aosupd".into(),
                version: "2026.11.15.1".into(),
                size: 3.9e9,
                older: false,
                device: "SanDisk Ultra Fit".into(),
                foreign: String::new(),
                unsigned: false,
                flavour_change: false,
                product: "Asima OS".into(),
                signer: String::new(),
            },
            UpdateFile {
                path: "/run/rescue/usb/asimaos-2026.11.01.2.aosupd".into(),
                version: "2026.11.01.2".into(),
                size: 3.8e9,
                older: true,
                device: "SanDisk Ultra Fit".into(),
                foreign: String::new(),
                unsigned: false,
                flavour_change: false,
                product: "Asima OS".into(),
                signer: String::new(),
            },
        ];
        self.chosen_snapshot = self
            .snapshots
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        self.chosen_settings = self
            .settings_snapshots
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        self.chosen_file = self
            .update_files
            .first()
            .map(|f| f.path.clone())
            .unwrap_or_default();
        self.job = Job {
            state: "idle".into(),
            ..Job::default()
        };
    }

    pub fn engine() -> String {
        if let Ok(e) = std::env::var("ASIMAOS_RESCUE_ENGINE") {
            if !e.is_empty() {
                return e;
            }
        }
        "/usr/lib/asimaos/asimaos-rescue-engine".into()
    }

    /// Reads `status --json` from the engine (system mode only).
    pub fn reload_status(&mut self) {
        if self.demo {
            return;
        }
        let out = std::process::Command::new(Self::engine())
            .args(["status", "--json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output();
        let Ok(out) = out else {
            self.status.reason = "The rescue engine did not answer.".into();
            return;
        };
        let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) else {
            return;
        };
        let s = &v["disk"];
        self.status = Status {
            version: strv(&v["version"]),
            previous_version: strv(&v["previousVersion"]),
            reason: strv(&v["reason"]),
            disk_model: strv(&s["model"]),
            disk_size: s["size"].as_f64().unwrap_or(0.0),
            disk_serial: strv(&s["serial"]),
            encrypted: v["encrypted"].as_bool().unwrap_or(false),
            unlocked: v["unlocked"].as_bool().unwrap_or(false),
            secure_boot: strv(&v["secureBoot"]),
            tpm_enrolled: v["tpmEnrolled"].as_bool().unwrap_or(false),
            free_bytes: v["freeBytes"].as_f64().unwrap_or(0.0),
            total_bytes: v["totalBytes"].as_f64().unwrap_or(0.0),
            reserve_bytes: v["reserveBytes"].as_f64().unwrap_or(0.0),
            startup_keyboard: strv(&v["startupKeyboard"]),
        };
        self.snapshots = parse_snapshots(&v["snapshots"]);
        self.settings_snapshots = parse_snapshots(&v["settingsSnapshots"]);
        self.update_files = v["updateFiles"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|f| UpdateFile {
                        path: strv(&f["path"]),
                        version: strv(&f["version"]),
                        size: f["size"].as_f64().unwrap_or(0.0),
                        older: f["older"].as_bool().unwrap_or(false),
                        device: strv(&f["device"]),
                        foreign: strv(&f["foreign"]),
                        unsigned: f["unsigned"].as_bool().unwrap_or(false),
                        flavour_change: f["flavourChange"].as_bool().unwrap_or(false),
                        product: strv(&f["product"]),
                        signer: strv(&f["signer"]),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if self.chosen_snapshot.is_empty() {
            self.chosen_snapshot = self
                .snapshots
                .first()
                .map(|s| s.id.clone())
                .unwrap_or_default();
        }
        if self.chosen_settings.is_empty() {
            self.chosen_settings = self
                .settings_snapshots
                .first()
                .map(|s| s.id.clone())
                .unwrap_or_default();
        }
        if self.chosen_file.is_empty() {
            self.chosen_file = self
                .update_files
                .first()
                .map(|f| f.path.clone())
                .unwrap_or_default();
        }
    }

    pub fn confirm_word_ok(&self) -> bool {
        match &self.confirm {
            Some(c) if !c.required_word.is_empty() => self.confirm_word == c.required_word,
            _ => true,
        }
    }

    pub fn keyboard_label(&self) -> String {
        let k = if self.status.startup_keyboard.is_empty() {
            "us"
        } else {
            self.status.startup_keyboard.as_str()
        };
        k.to_uppercase()
    }

    pub fn open(&mut self, key: &str) {
        let page = parse_page(key);
        let needs_pool = matches!(
            page,
            Page::Disk
                | Page::Restore
                | Page::Settings
                | Page::Reinstall
                | Page::Reset
                | Page::Wipe
        );
        if self.status.locked() && needs_pool {
            self.after_unlock = Some(page);
            self.page = Page::Unlock;
        } else {
            self.page = page;
        }
    }

    pub fn back(&mut self) {
        if self.page == Page::Job && self.job.state == "running" {
            return;
        }
        if self.page == Page::Job {
            self.job = Job {
                state: "idle".into(),
                ..Job::default()
            };
        }
        self.page = Page::Home;
    }

    pub fn set_demo_state(&mut self, state: &str) {
        if state != "locked" {
            self.status.unlocked = true;
        }
        let (action, phase) = match state.rsplit_once('-') {
            Some((a, p)) if p == "running" || p == "done" => (a, p),
            _ => return,
        };
        if !self.demo {
            return;
        }
        self.begin_job(action);
        let tick = if phase == "done" { 0.999 } else { 0.55 };
        self.demo_tick(tick);
        if phase == "done" {
            self.demo_finish();
        }
    }

    pub fn begin_job(&mut self, action: &str) {
        let title = action_title(action);
        let steps = steps_for(action)
            .into_iter()
            .map(|(id, title)| Step {
                id: id.to_string(),
                title: title.to_string(),
                state: "pending".into(),
                detail: String::new(),
            })
            .collect();
        self.job = Job {
            action: action.into(),
            title: title.into(),
            state: "running".into(),
            steps,
            message: String::new(),
            ..Job::default()
        };
        self.page = Page::Job;
    }

    pub fn demo_tick(&mut self, progress: f64) {
        let n = self.job.steps.len().max(1);
        for (i, step) in self.job.steps.iter_mut().enumerate() {
            let from = i as f64 / n as f64;
            let to = (i + 1) as f64 / n as f64;
            step.state = if progress >= to {
                "done".into()
            } else if progress >= from {
                "active".into()
            } else {
                "pending".into()
            };
        }
        self.job.progress = progress;
        match self.job.action.as_str() {
            "wipe" => self.job.detail = format!("Erased {:.2} of 1.0 TB", progress),
            "reinstall" => self.job.detail = format!("Writing · {:.1} of 3.9 GB", progress * 3.9),
            _ => {}
        }
    }

    pub fn demo_finish(&mut self) {
        let action = self.job.action.clone();
        let message = match action.as_str() {
            "check" => "The file system and both Asima OS versions are fine. The disk was nearly full: freeing the emergency space lets Asima OS start again.".to_string(),
            "free-space" => {
                self.status.free_bytes += 2e9;
                self.status.reserve_bytes = 0.0;
                "2 GB were freed. Asima OS has room to start; delete some files soon.".into()
            }
            "approve-key" => {
                self.job.code = "4821 9137".into();
                "At the next start, type this code on the blue screen to approve the Asima OS key.".into()
            }
            "factory-reset" => {
                self.job.recovery_key = "cbdefghi-jklnrtuv-cbdefghi-jklnrtuv-cbdefghi-jklnrtuv-cbdefghi-jklnrtuv".into();
                "Asima OS is fresh. Restart: its set-up asks for your language and account.".into()
            }
            "wipe" => "Nothing is left on this disk. To use the computer again, install an operating system from a USB stick.".into(),
            _ => "Done.".into(),
        };
        self.job.state = "done".into();
        self.job.message = message;
        self.job.progress = 1.0;
    }

    /// Turns an engine event line into state changes. Returns true when the job ended.
    pub fn handle_event(&mut self, line: &str) -> bool {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        match v["event"].as_str().unwrap_or("") {
            "step" => {
                let id = strv(&v["id"]);
                let state = strv(&v["state"]);
                if let Some(s) = self.job.steps.iter_mut().find(|s| s.id == id) {
                    s.state = state;
                }
                false
            }
            "progress" => {
                self.job.progress = v["value"].as_f64().unwrap_or(self.job.progress);
                self.job.detail = strv(&v["detail"]);
                false
            }
            "code" => {
                self.job.code = strv(&v["code"]);
                false
            }
            "recovery-key" => {
                self.job.recovery_key = strv(&v["key"]);
                false
            }
            "log" => false,
            "error" => {
                self.job.state = "error".into();
                self.job.message = strv(&v["message"]);
                true
            }
            "done" => {
                self.job.state = "done".into();
                self.job.message = strv(&v["message"]);
                self.job.progress = 1.0;
                true
            }
            _ => false,
        }
    }

    /// Builds the engine's command line and stdin for a job (same arguments as the Qt app).
    pub fn job_command(&self, action: &str) -> (Vec<String>, String) {
        let mut cli: Vec<String> = vec![action.into(), "--json".into()];
        let mut input = String::new();
        let admin = self.admin_name.clone();
        match action {
            "restore" => cli.push(self.chosen_snapshot.clone()),
            "restore-settings" => cli.push(self.chosen_settings.clone()),
            "reinstall" => {
                cli.push(self.chosen_file.clone());
                if let Some(f) = self
                    .update_files
                    .iter()
                    .find(|f| f.path == self.chosen_file)
                {
                    if !f.foreign.is_empty() {
                        cli.push("--foreign".into());
                        cli.push(f.foreign.clone());
                    }
                }
            }
            _ => {}
        }
        if !admin.is_empty() && matches!(action, "wipe" | "factory-reset" | "reinstall") {
            cli.push("--admin".into());
            cli.push(admin.clone());
            input = format!("{}\n", self.admin_password);
        }
        if action == "wipe" {
            cli.push("--serial-tail".into());
            cli.push(self.status.serial_tail());
            if !admin.is_empty() {
                cli.push("--secrets-stdin".into());
            }
        } else if action == "factory-reset" {
            cli.push("--secrets-stdin".into());
            let kb = self.status.startup_keyboard.clone();
            if !kb.is_empty() {
                cli.push("--keymap".into());
                cli.push(kb);
            }
            input.push_str(&format!("{}\n", self.reset_pass));
        }
        (cli, input)
    }
}

pub fn parse_page(key: &str) -> Page {
    match key {
        "unlock" => Page::Unlock,
        "disk" => Page::Disk,
        "restore" => Page::Restore,
        "settings" => Page::Settings,
        "reinstall" => Page::Reinstall,
        "keys" => Page::Keys,
        "reset" => Page::Reset,
        "wipe" => Page::Wipe,
        "job" => Page::Job,
        _ => Page::Home,
    }
}

pub fn strv(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn parse_snapshots(v: &Value) -> Vec<Snapshot> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| Snapshot {
                    id: strv(&s["id"]),
                    title: strv(&s["title"]),
                    kind: strv(&s["kind"]),
                    size: s["size"].as_f64().unwrap_or(-1.0),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn action_title(action: &str) -> &'static str {
    match action {
        "check" => "Checking the disk",
        "repair" => "Repairing the file system",
        "free-space" => "Freeing emergency space",
        "restore" => "Restoring your files",
        "restore-settings" => "Bringing back the settings and accounts",
        "reinstall" => "Reinstalling Asima OS",
        "start-previous" => "Starting the previous version",
        "use-previous" => "Using the previous version",
        "approve-key" => "Approving the Asima OS key",
        "remove-tpm" => "Turning off automatic unlock",
        "factory-reset" => "Factory reset",
        "wipe" => "Erasing the disk",
        _ => "",
    }
}

pub fn steps_for(action: &str) -> Vec<(&'static str, &'static str)> {
    match action {
        "check" => vec![
            ("fs", "Check the file system"),
            ("images", "Check both Asima OS versions"),
            ("boot", "Check the boot files"),
            ("space", "Check the free space"),
        ],
        "repair" => vec![
            ("repair", "Repair the file system"),
            ("verify", "Check it again"),
        ],
        "free-space" => vec![("reserve", "Release the emergency reserve")],
        "restore" => vec![
            ("save", "Keep today's files as a snapshot"),
            ("restore", "Put the snapshot's files back"),
        ],
        "restore-settings" => vec![
            ("save", "Keep today's files and settings as a snapshot"),
            ("restore", "Put the snapshot's settings and accounts back"),
        ],
        "reinstall" => vec![
            ("verify", "Check the update file's signature"),
            ("write", "Write Asima OS to the disk"),
            ("boot", "Make it the version that starts"),
        ],
        "start-previous" => vec![("boot", "Start the previous version once")],
        "use-previous" => vec![("boot", "Make it the version that starts")],
        "approve-key" => vec![("key", "Prepare the Asima OS key for approval")],
        "remove-tpm" => vec![("tpm", "Remove automatic unlock")],
        "factory-reset" => vec![
            ("account", "Prepare the fresh system"),
            ("wipe", "Delete everything except Asima OS"),
            ("keys", "Replace the passphrase and keys"),
            ("trim", "Discard the freed space"),
        ],
        "wipe" => vec![
            ("keys", "Destroy the encryption keys"),
            ("discard", "Erase every block of the disk"),
        ],
        _ => vec![],
    }
}

/// Runs `unlock` with the secret on stdin (never on the command line). Returns (ok, message).
pub async fn run_unlock(secret: String, keyboard: String) -> (bool, String) {
    let mut child = match tokio::process::Command::new(App::engine())
        .args(["unlock", "--json", "--secret-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return (false, "The rescue engine could not be started.".into()),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{secret}\n").as_bytes()).await;
    }
    let ok = child.wait().await.map(|s| s.success()).unwrap_or(false);
    if ok {
        (true, "Your disk is unlocked.".into())
    } else {
        (
            false,
            format!("That didn't unlock the disk. Check the keyboard layout ({keyboard}) and try again."),
        )
    }
}
