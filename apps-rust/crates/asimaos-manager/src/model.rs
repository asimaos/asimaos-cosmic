//! Asima OS Manager's state (D69, D87): the device pages (power, display, biometrics, Shield),
//! the system pages (health, versions, snapshots, changes, security, reset) and the host pages
//! (disk use, GPU passthrough, ports), driven through Manager1, Maintenance1, fstab/upower and
//! fprintd/Face1.

use crate::engines::{self, Ev, FaceStatus, FingerStatus, PortInfo};
use crate::service::MArgs;
use crate::sys::{self, Battery, Biometrics, Device, DisplayState, PowerState, ShieldState};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Overview,
    Health,
    Versions,
    Snapshots,
    Changes,
    Power,
    Display,
    Hardware,
    Storage,
    Security,
    Biometrics,
    Shield,
    Ports,
    Reset,
    About,
}

impl Page {
    pub fn key(&self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Overview => "overview",
            Page::Health => "health",
            Page::Versions => "versions",
            Page::Snapshots => "snapshots",
            Page::Changes => "changes",
            Page::Power => "power",
            Page::Display => "display",
            Page::Hardware => "hardware",
            Page::Storage => "storage",
            Page::Security => "security",
            Page::Biometrics => "biometrics",
            Page::Shield => "shield",
            Page::Ports => "ports",
            Page::Reset => "reset",
            Page::About => "about",
        }
    }
    pub fn from_key(k: &str) -> Page {
        match k {
            "overview" => Page::Overview,
            "health" => Page::Health,
            "versions" => Page::Versions,
            "snapshots" | "backups" => Page::Snapshots,
            "changes" => Page::Changes,
            "power" => Page::Power,
            "display" => Page::Display,
            "hardware" => Page::Hardware,
            "storage" => Page::Storage,
            "security" => Page::Security,
            "biometrics" => Page::Biometrics,
            "shield" => Page::Shield,
            "ports" => Page::Ports,
            "reset" => Page::Reset,
            "about" => Page::About,
            _ => Page::Home,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SnapRow {
    pub id: String,
    pub keep: bool,
    pub kind: String,
    pub label: String,
    pub when: String,
    pub size: f64,
    pub folder: String,
}

#[derive(Debug, Clone, Default)]
pub struct ChangeRow {
    pub path: String,
    pub kind: String,
    pub new_default: bool,
    pub secret: bool,
    pub diff: String,
}

#[derive(Debug, Clone)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub confirm_text: String,
    pub tone: &'static str,
    pub action: ConfirmAction,
    pub secret: bool,
    pub new_secret: bool,
    pub new_secret_min: usize,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    FingerprintRemoveAll,
    FaceRemoveAll,
    ShieldZone(String),
    DeleteSnapshot(String),
    CleanUpSnapshots,
    ClearCrashes,
    RevertChange(String),
    ResetSettings,
    ResetFactory,
    RemoveTpm,
    EnrollTpm,
    EnrollTpmPin,
    ChangePassphrase,
    NewRecoveryKey,
    KeepGpu(String),
    MakeRescueStick(String),
    RetireKeys(Vec<String>),
    OwnKeysPrepare,
    OwnKeysEnroll(Vec<String>),
    RestartFirmware,
    RestartNow,
    TryVersionAgain(String),
    MakeVersionCurrent(String),
    PrepareReset,
}

pub struct App {
    pub demo: bool,
    pub dark: bool,
    pub page: Page,
    pub device: Device,
    pub battery: Battery,
    pub power: PowerState,
    pub display: DisplayState,
    pub biometrics: Biometrics,
    pub shield: ShieldState,
    pub extended_loaded: bool,
    // maintenance state
    pub maint: Value,
    pub snapshots: Vec<SnapRow>,
    pub crashes: Vec<Value>,
    pub health_checks: Vec<Value>,
    pub changes: Vec<ChangeRow>,
    pub versions: Vec<Value>,
    pub start_menu: Value,
    pub disks: Vec<Value>,
    pub start_time: Value,
    pub timers: Vec<Value>,
    pub maintenance_window: String,
    pub rescue_stick: Value,
    pub network: Value,
    pub reset_prepared: bool,
    pub reset_key: String,
    pub pending_code: String,
    pub retire_code: String,
    pub report: String,
    pub reporting: bool,
    pub checking: bool,
    pub ui_hint: String,
    pub health_valid: bool,
    pub changes_loaded: bool,
    pub maint_available: bool,
    pub flatpak: Value,
    // host state
    pub passthrough: engines::GpuInfoList,
    pub host_storage: Value,
    pub ports: Vec<PortInfo>,
    // biometrics
    pub finger: FingerStatus,
    pub face: FaceStatus,
    // demo-side state
    pub demo_finger_enrolled: Vec<String>,
    pub demo_face_faces: Vec<String>,
    pub demo_face_camera: String,
    pub demo_face_webcam: String,
    pub demo_face_enrolling: bool,
    pub demo_face_progress: f64,
    pub demo_face_hint: String,
    pub demo_finger_enrolling: bool,
    pub demo_finger_stage: i32,
    pub demo_finger_message: String,
    pub demo_finger_finger: String,
    pub demo_pending_keys: Vec<String>,
    pub demo_new_key: String,
    pub demo_battery_history: Vec<(f64, f64, i64)>,
    pub demo_fan_installed: bool,
    pub demo_fan_running: bool,
    pub demo_gpu_ready: bool,
    pub demo_reset_prepared: bool,
    pub demo_reset_key: String,
    pub demo_timers: Vec<Value>,
    pub demo_rescue_last: Option<Value>,
    pub demo_rescue_writing_until: Option<Instant>,
    pub demo_network_sharing: String,
    pub demo_network_found: Vec<Value>,
    pub demo_network_downloading: f64,
    pub demo_network_looking: bool,
    // UI
    pub trouble: String,
    pub confirm: Option<Confirm>,
    pub confirm_word: String,
    pub confirm_secret: String,
    pub confirm_new_secret: String,
    pub confirm_keyboard: String,
    pub toast: Option<(String, String)>,
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: Instant,
    pub quit: bool,
    pub last_live: Instant,
    pub pwd_inputs: HashMap<&'static str, String>,
    pub show_details_for: HashMap<String, String>,
    pub own_dropped: HashMap<String, bool>,
    pub retire_chosen: HashMap<String, bool>,
    pub finger_choice: String,
    pub startup_keyboard: String,
    pub history_refresh: Instant,
    tx: Sender<Ev>,
    rx: Receiver<Ev>,
}

impl App {
    pub fn new(demo: bool, dark: bool, page: &str, state: &str, trouble: Option<String>) -> Self {
        let (tx, rx) = channel();
        let page = if trouble.is_some() {
            Page::Versions
        } else {
            Page::from_key(page)
        };
        let mut app = Self {
            demo,
            dark,
            page,
            device: Device::default(),
            battery: Battery::default(),
            power: PowerState::default(),
            display: DisplayState::default(),
            biometrics: Biometrics::default(),
            shield: ShieldState::default(),
            extended_loaded: false,
            maint: Value::Null,
            snapshots: Vec::new(),
            crashes: Vec::new(),
            health_checks: Vec::new(),
            changes: Vec::new(),
            versions: Vec::new(),
            start_menu: Value::Null,
            disks: Vec::new(),
            start_time: Value::Null,
            timers: Vec::new(),
            maintenance_window: "night".into(),
            rescue_stick: Value::Null,
            network: json!({}),
            reset_prepared: false,
            reset_key: String::new(),
            pending_code: String::new(),
            retire_code: String::new(),
            report: String::new(),
            reporting: false,
            checking: false,
            ui_hint: String::new(),
            health_valid: false,
            changes_loaded: false,
            maint_available: false,
            flatpak: json!({"apps": 0, "size": -1.0}),
            passthrough: engines::GpuInfoList::default(),
            host_storage: json!({}),
            ports: Vec::new(),
            finger: FingerStatus::default(),
            face: FaceStatus::default(),
            demo_finger_enrolled: Vec::new(),
            demo_face_faces: Vec::new(),
            demo_face_camera: String::new(),
            demo_face_webcam: String::new(),
            demo_face_enrolling: false,
            demo_face_progress: 0.0,
            demo_face_hint: String::new(),
            demo_finger_enrolling: false,
            demo_finger_stage: 0,
            demo_finger_message: String::new(),
            demo_finger_finger: String::new(),
            demo_pending_keys: Vec::new(),
            demo_new_key: String::new(),
            demo_battery_history: Vec::new(),
            demo_fan_installed: false,
            demo_fan_running: false,
            demo_gpu_ready: false,
            demo_reset_prepared: false,
            demo_reset_key: String::new(),
            demo_timers: Vec::new(),
            demo_rescue_last: None,
            demo_rescue_writing_until: None,
            demo_network_sharing: String::new(),
            demo_network_found: Vec::new(),
            demo_network_downloading: -1.0,
            demo_network_looking: false,
            trouble: trouble.unwrap_or_default(),
            confirm: None,
            confirm_word: String::new(),
            confirm_secret: String::new(),
            confirm_new_secret: String::new(),
            confirm_keyboard: "us".into(),
            toast: None,
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: Instant::now(),
            quit: false,
            last_live: Instant::now(),
            pwd_inputs: HashMap::new(),
            show_details_for: HashMap::new(),
            own_dropped: HashMap::new(),
            retire_chosen: HashMap::new(),
            finger_choice: String::new(),
            startup_keyboard: "us".into(),
            history_refresh: Instant::now(),
            tx,
            rx,
        };
        if demo {
            app.load_demo(state);
        } else {
            app.load_system();
            let tx = app.tx.clone();
            engines::manager_status(tx.clone());
            engines::request_maint_status(tx.clone());
            engines::request_maint_changes(tx.clone());
            engines::request_host_storage(tx.clone());
            app.request_finger_refresh();
            app.request_face_refresh();
            app.read_flatpak();
            app.read_startup_keyboard();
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

    fn read_flatpak(&mut self) {
        let apps = Command::new("flatpak")
            .args(["list", "--app", "--columns=application"])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|l| !l.is_empty())
                    .count()
            })
            .unwrap_or(0);
        self.flatpak = json!({"apps": apps, "size": -1.0});
    }

    fn read_startup_keyboard(&mut self) {
        if let Ok(text) = std::fs::read_to_string("/etc/asimaos/install.conf") {
            for line in text.lines() {
                if let Some(v) = line.strip_prefix("STARTUP_KEYBOARD=") {
                    self.startup_keyboard = v.trim().to_string();
                }
            }
        }
    }

    fn request_finger_refresh(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let st = engines::fingerprint_refresh();
            let _ = tx.send(Ev::FingerprintChanged(st));
        });
    }

    fn request_face_refresh(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let st = engines::face_refresh();
            let _ = tx.send(Ev::FaceChanged(st));
        });
    }

    fn load_system(&mut self) {
        self.device = sys::device();
        self.device.storage = sys::storage_text();
        self.device.screen = sys::screen_text();
        self.device.wireless = sys::wireless_text();
        self.battery = sys::battery();
        let (kbd_avail, level, max) = sys::kbd_light();
        self.display = DisplayState {
            rgb_lights: sys::rgb_light_count(),
            kbd_available: kbd_avail,
            kbd_level: level,
            kbd_max: max,
            monitors: Vec::new(),
            searching: false,
        };
        self.refresh_monitors_now();
        self.biometrics = Biometrics {
            use_login: true,
            use_unlock: true,
            use_webcam: false,
        };
        self.shield = sys::read_power_from_shield();
        self.shield.available = false;
        self.power = sys::power_read();
        self.passthrough = engines::read_passthrough();
        self.host_storage = json!({"available": false});
        self.rescue_stick = json!({"available": false});
        self.network = json!({"looking": false, "found": [], "sharing": "", "downloading": -1.0});
    }

    fn load_demo(&mut self, state: &str) {
        let parts: Vec<&str> = state.split('-').filter(|s| !s.is_empty()).collect();
        let (device, battery, power, display, biometrics, shield) = engines::demo_handheld();
        self.device = device;
        self.battery = battery;
        self.power = power;
        self.display = display;
        self.biometrics = biometrics;
        self.shield = shield;
        self.extended_loaded = true;
        self.maint = engines::demo_maint_status();
        self.health_checks = self.maint["health"].as_array().cloned().unwrap_or_default();
        let maint = self.maint.clone();
        self.apply_versions(&maint);
        self.maint_available = true;
        self.health_valid = true;
        self.snapshots = vec![
            SnapRow {
                id: "home/2026-11-17-0300".into(),
                keep: false,
                kind: "daily".into(),
                label: "Snapshot of your files".into(),
                when: "Today, 03:00".into(),
                size: 0.212e9,
                folder: String::new(),
            },
            SnapRow {
                id: "home/2026-11-16-0300".into(),
                keep: false,
                kind: "daily".into(),
                label: "Snapshot of your files".into(),
                when: "Yesterday, 03:00".into(),
                size: 0.198e9,
                folder: String::new(),
            },
            SnapRow {
                id: "update/2026.11.15.1".into(),
                keep: true,
                kind: "update".into(),
                label: "Before updating to 2026.11.15.1".into(),
                when: "15 Nov, 08:41".into(),
                size: 0.96e9,
                folder: String::new(),
            },
            SnapRow {
                id: "home/2026-11-14-0300".into(),
                keep: false,
                kind: "daily".into(),
                label: "Snapshot of your files".into(),
                when: "14 Nov, 03:00".into(),
                size: 0.31e9,
                folder: String::new(),
            },
            SnapRow {
                id: "home/2026-11-13-0300".into(),
                keep: false,
                kind: "daily".into(),
                label: "Snapshot of your files".into(),
                when: "13 Nov, 03:00".into(),
                size: 0.27e9,
                folder: String::new(),
            },
            SnapRow {
                id: "update/2026.11.01.2".into(),
                keep: false,
                kind: "update".into(),
                label: "Before updating to 2026.11.01.2".into(),
                when: "1 Nov, 19:20".into(),
                size: 0.88e9,
                folder: String::new(),
            },
        ];
        self.changes = engines::demo_changes()
            .into_iter()
            .map(change_from_json)
            .collect();
        self.changes_loaded = true;
        self.disks = engines::demo_disks();
        self.start_time = engines::demo_start_time();
        self.timers = engines::demo_timers();
        self.demo_timers = self.timers.clone();
        self.maintenance_window = "night".into();
        self.rescue_stick = engines::demo_rescue_sticks();
        self.network = json!({"looking": false, "found": [], "sharing": "", "downloading": -1.0});
        self.report = String::new();
        self.flatpak = json!({"apps": 27, "size": 9.1e9});
        self.finger = FingerStatus {
            available: true,
            reader: "Goodix MOC fingerprint sensor".into(),
            enrolled: vec!["right-index-finger".into(), "left-index-finger".into()],
            ..Default::default()
        };
        self.demo_finger_enrolled = self.finger.enrolled.clone();
        self.face = FaceStatus {
            camera: String::new(),
            camera_kind: String::new(),
            webcam: String::new(),
            service: true,
            faces: Vec::new(),
            ..Default::default()
        };
        self.demo_battery_history = engines::demo_battery_history();
        self.demo_fan_installed = true;
        self.demo_fan_running = false;
        self.host_storage = engines::demo_host_storage();
        self.passthrough = demo_passthrough();
        self.ports = engines::demo_ports();
        self.startup_keyboard = "us".into();
        self.apply_demo_state(state, &parts);
        if parts.contains(&"laptop") {
            let (d, b, p, disp) = engines::demo_laptop();
            self.device = d;
            self.battery = b;
            self.power = p;
            self.display = disp;
        }
        if parts.contains(&"webcam") {
            self.face.webcam = "HD Webcam C615".into();
            self.demo_face_webcam = "HD Webcam C615".into();
            self.face.camera.clear();
            self.face.camera_kind.clear();
        } else if parts.contains(&"laptop") {
            self.face.camera = "Integrated IR camera".into();
            self.face.camera_kind = "infrared".into();
            self.demo_face_camera = "infrared".into();
        }
        if parts.contains(&"enrolling") {
            self.demo_finger_enrolled.clear();
            self.demo_finger_enrolling = true;
            self.demo_finger_stage = 5;
            self.demo_finger_finger = "right-thumb".into();
            self.demo_finger_message = format!(
                "Lift your finger and touch again ({} of 8)",
                self.demo_finger_stage
            );
            self.finger.enrolling = true;
            self.finger.finger = self.demo_finger_finger.clone();
            self.finger.stage = 5;
            self.finger.stages = 8;
            self.finger.message = self.demo_finger_message.clone();
        }
        if parts.contains(&"face") {
            self.demo_face_enrolling = true;
            self.demo_face_progress = 0.58;
            self.demo_face_hint = "nod-up".into();
            self.face.enrolling = true;
            self.face.progress = 0.58;
            self.face.hint = "nod-up".into();
        }
        if parts.contains(&"gpu") {
            self.demo_gpu_ready = true;
            for g in &mut self.passthrough.gpus {
                if !g.screen {
                    g.kept = true;
                    g.ready = true;
                    g.driver = "vfio-pci".into();
                }
            }
            self.passthrough.kept = "0000:01:00".into();
        }
    }

    fn apply_demo_state(&mut self, full: &str, parts: &[&str]) {
        match full {
            "versions-unfinished" => {
                if let Some(arr) = self.maint["versions"].as_array_mut() {
                    *arr = vec![
                        json!({"version": "2026.11.29.1", "running": false, "image": true, "role": "current", "bootable": true, "blessed": false, "triesLeft": 0, "triesDone": 5, "size": 5.0e9, "installed": 1795946400}),
                        json!({"version": "2026.11.15.1", "running": true, "image": true, "role": "backup", "bootable": true, "blessed": true, "size": 4.9e9, "installed": 1794736800}),
                    ];
                }
                self.maint["unfinished"] = json!({"version": "2026.11.29.1", "tries": 5});
            }
            "health-checking" => {
                self.checking = true;
            }
            "health-report" => {
                self.crashes = engines::demo_crashes();
                for h in &mut self.health_checks {
                    if h["icon"] == "task-complete" {
                        h["detail"] =
                            json!("1 failed start (went back by itself), 1 crash since 1 Nov");
                        h["tone"] = json!("warn");
                        h["value"] = json!("2");
                    }
                }
                self.ui_hint = "health-report".into();
                self.make_report();
            }
            "reset-key" => {
                self.demo_reset_prepared = true;
                self.demo_reset_key = demo_recovery_key();
            }
            "security-pending" => {
                self.maint["security"]["secureBoot"] = json!("off");
                self.maint["security"]["keyApproved"] = json!(false);
                self.maint["security"]["tpmEnrolled"] = json!(false);
                self.maint["security"]["keyPending"] = json!(true);
                self.maint["security"]["pendingCode"] = json!("4821 9037");
                self.pending_code = "4821 9037".into();
            }
            "security-plain" => {
                self.maint["security"]["secureBoot"] = json!("off");
                self.maint["security"]["keyApproved"] = json!(false);
                self.maint["security"]["tpmEnrolled"] = json!(false);
                self.maint["security"]["encrypted"] = json!(false);
            }
            "security-pin" => {
                self.maint["security"]["secureBoot"] = json!("on");
                self.maint["security"]["keyApproved"] = json!(true);
                self.maint["security"]["tpmEnrolled"] = json!(true);
                self.maint["security"]["tpmPin"] = json!(true);
            }
            "security-ownkeys" | "security-ownkeys-setup" => {
                let setup = full == "security-ownkeys-setup";
                self.maint["security"]["secureBoot"] = json!(if setup { "off" } else { "on" });
                self.maint["security"]["keyApproved"] = json!(true);
                self.maint["security"]["ownKeys"] = json!({
                    "prepared": true, "setupMode": setup, "own": false,
                    "certificates": [
                        {"id": "k1", "list": "KEK", "name": "Microsoft Corporation KEK CA 2011"},
                        {"id": "k2", "list": "KEK", "name": "Microsoft Corporation KEK 2K CA 2023"},
                        {"id": "k3", "list": "KEK", "name": "Lenovo Ltd. KEK CA 2012"},
                        {"id": "d1", "list": "db", "name": "Microsoft Windows Production PCA 2011"},
                        {"id": "d2", "list": "db", "name": "Microsoft Corporation UEFI CA 2011"},
                        {"id": "d3", "list": "db", "name": "Windows UEFI CA 2023"},
                        {"id": "d4", "list": "db", "name": "Microsoft UEFI CA 2023"},
                        {"id": "d5", "list": "db", "name": "My old Secure Boot key"}
                    ]
                });
            }
            "security-keys" | "security-retiring" => {
                self.maint["security"]["secureBoot"] = json!("on");
                self.maint["security"]["keyApproved"] = json!(true);
                self.maint["security"]["otherKeys"] = json!([
                    {"id": "a1", "name": "Asima OS Secure Boot (2026-11-16)", "since": "Nov 16 10:12:00 2026 GMT", "count": 1, "builtin": false},
                    {"id": "b2", "name": "Asima OS Secure Boot (2026-11-18)", "since": "Nov 18 08:40:00 2026 GMT", "count": 1, "builtin": false},
                    {"id": "c3", "name": "grub", "since": "Feb 24 22:38:00 2019 GMT", "count": 3, "builtin": false},
                    {"id": "d4", "name": "fedora ca", "since": "Jul 13 17:31:16 2020 GMT", "count": 1, "builtin": true}
                ]);
                if full == "security-retiring" {
                    self.maint["security"]["retirePending"] = json!(true);
                    self.maint["security"]["retireCode"] = json!("6140 2289");
                    self.retire_code = "6140 2289".into();
                }
            }
            _ => {
                if !parts.is_empty() && parts.len() == 1 {
                    let s = parts[0];
                    if !["laptop", "webcam", "enrolling", "face", "gpu"].contains(&s)
                        && !s.starts_with("repair-")
                    {
                        self.ui_hint = s.to_string();
                    }
                }
            }
        }
        if let Some(sec) = self.maint.get("security") {
            self.maint_available = true;
            let _ = sec;
        }
    }

    fn refresh_monitors_now(&mut self) {
        if self.demo {
            return;
        }
        let mut monitors = if sys::desktop_kind() == "kde" {
            sys::kde_monitors()
        } else {
            sys::backlights()
        };
        if sys::desktop_kind() != "kde" {
            // DDC monitors are appended once the background scan answers (Ev::Ddc).
        }
        if monitors.is_empty() {
            monitors = Vec::new();
        }
        self.display.monitors = monitors;
    }

    // ─────────────────────────────────────────────────────────────── events & tick

    fn handle_event(&mut self, ev: Ev) {
        match ev {
            Ev::ManagerStatus(v) => {
                self.shield = sys::shield_from_json(&v["shield"]);
                if let Some(b) = v["biometrics"].as_object() {
                    if !b.is_empty() {
                        self.biometrics.use_login =
                            b.get("useLogin").and_then(|x| x.as_bool()).unwrap_or(true);
                        self.biometrics.use_unlock =
                            b.get("useUnlock").and_then(|x| x.as_bool()).unwrap_or(true);
                        self.biometrics.use_webcam = b
                            .get("useWebcam")
                            .and_then(|x| x.as_bool())
                            .unwrap_or(false);
                    }
                }
            }
            Ev::MaintStatus(v) => {
                self.maint_available = true;
                self.apply_maint_status(&v);
            }
            Ev::MaintChanges(list) => {
                let new_defaults: HashSet<String> = self.maint["etcNewDefaults"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                let prev_diffs: HashMap<String, String> = self
                    .changes
                    .iter()
                    .map(|c| (c.path.clone(), c.diff.clone()))
                    .collect();
                self.changes = list
                    .into_iter()
                    .map(|v| {
                        let mut c = change_from_json(v);
                        c.new_default = new_defaults.contains(&c.path);
                        if c.diff.is_empty() {
                            if let Some(old) = prev_diffs.get(&c.path) {
                                if !c.secret {
                                    c.diff = old.clone();
                                }
                            }
                        }
                        c
                    })
                    .collect();
                self.changes_loaded = true;
                self.dispatch_diffs();
            }
            Ev::MaintResult { tag, result } => match tag {
                "demo-health-done" => {
                    self.checking = false;
                    self.toast = Some(("All checks passed.".into(), "ok".into()));
                }
                "run-health-check" => {
                    self.checking = false;
                    match result {
                        Ok(v) => {
                            let val = parse_json_result(v);
                            let checks = val["checks"].as_array().cloned().unwrap_or_default();
                            self.health_checks.clear();
                            let names: HashMap<&str, &str> = [
                                ("system-files", "System files"),
                                ("boot", "Last start"),
                                ("space", "Free space"),
                                ("filesystem", "File system"),
                                ("services", "Background services"),
                                ("secure-boot", "Secure Boot"),
                                ("reserve", "Emergency space"),
                                ("scrub", "Disk check (scrub)"),
                                ("ssd", "SSD wear"),
                                ("disks", "Disk health"),
                            ]
                            .into_iter()
                            .collect();
                            for c in checks {
                                let id = c["id"].as_str().unwrap_or("");
                                let title = names.get(id).copied().unwrap_or(id);
                                let ok = c["ok"].as_bool().unwrap_or(false);
                                let mut detail = c["detail"].as_str().unwrap_or("").to_string();
                                if id == "space" && !detail.is_empty() {
                                    if let Ok(b) = detail.parse::<f64>() {
                                        detail = format!("{} free", asimaos_ui::bytes(b));
                                    }
                                }
                                self.health_checks.push(json!({
                                    "title": title, "detail": detail, "tone": if ok { "ok" } else { "warn" },
                                    "value": if ok { "OK" } else { "Look" },
                                    "icon": "kt-check-data"
                                }));
                            }
                            self.health_valid = true;
                            self.toast = Some((
                                if val["ok"].as_bool().unwrap_or(false) {
                                    "All checks passed."
                                } else {
                                    "Some checks need a look."
                                }
                                .into(),
                                if val["ok"].as_bool().unwrap_or(false) {
                                    "ok"
                                } else {
                                    "warn"
                                }
                                .into(),
                            ));
                        }
                        Err(e) => {
                            self.toast = Some((e, "warn".into()));
                        }
                    }
                }
                "approve-key" => {
                    if let Ok(v) = result {
                        self.pending_code = value_text(&v);
                        self.maint["security"]["keyPending"] = json!(true);
                        self.maint["security"]["pendingCode"] = json!(self.pending_code);
                    }
                }
                "retire-keys" => {
                    if let Ok(v) = result {
                        self.retire_code = value_text(&v);
                        self.maint["security"]["retirePending"] = json!(true);
                        self.maint["security"]["retireCode"] = json!(self.retire_code);
                    }
                }
                "new-recovery-key" => {
                    if let Ok(v) = result {
                        self.demo_new_key = value_text(&v);
                    }
                }
                "prepare-factory-reset" => {
                    if let Ok(v) = result {
                        let o = parse_json_result(v);
                        if o.is_object() {
                            self.reset_prepared = true;
                            self.reset_key = o["recoveryKey"].as_str().unwrap_or("").to_string();
                        }
                    }
                }
                "problem-report" => {
                    self.reporting = false;
                    if let Ok(v) = result {
                        self.report = value_text(&v);
                    }
                }
                "clear-history" => {
                    self.crashes.clear();
                    self.toast = Some((
                        "The record of failed starts and crashes is cleared.".into(),
                        "ok".into(),
                    ));
                }
                "snapshot-now" => {
                    self.toast = Some((
                        "Snapshot taken. Your files are kept as they are now.".into(),
                        "ok".into(),
                    ));
                    engines::request_maint_status(self.tx.clone());
                }
                "delete-snapshot" => {
                    self.toast = Some(("The snapshot is deleted.".into(), "ok".into()));
                    engines::request_maint_status(self.tx.clone());
                }
                "clean-up-snapshots" => {
                    let gone = match result {
                        Ok(v) => value_u32(&v),
                        Err(_) => 0,
                    };
                    self.toast = Some((
                        if gone == 0 {
                            "Nothing to clean up: only the newest snapshots are kept.".into()
                        } else {
                            format!("{gone} old snapshot(s) deleted.")
                        },
                        "ok".into(),
                    ));
                    engines::request_maint_status(self.tx.clone());
                }
                "set-snapshot-schedule" => {
                    if let Ok(_v) = result {
                        let s = self.pwd_inputs.get("schedule").cloned().unwrap_or_default();
                        self.maint["snapshotSchedule"] = json!(s);
                    }
                }
                "set-maintenance-window" => {
                    if let Ok(_v) = result {
                        let w = self.pwd_inputs.get("window").cloned().unwrap_or_default();
                        self.maintenance_window = w.clone();
                        self.maint["window"] = json!({"window": w});
                    }
                }
                "restore-etc" => {
                    let path = self.pwd_inputs.get("revert").cloned().unwrap_or_default();
                    self.toast = Some((
                        format!("{path} goes back to its factory version at the next start."),
                        "ok".into(),
                    ));
                }
                "set-default-version" => {
                    let msg = self
                        .pwd_inputs
                        .get("version-msg")
                        .cloned()
                        .unwrap_or_default();
                    if !msg.is_empty() {
                        self.toast = Some((msg, "ok".into()));
                    }
                    engines::request_maint_status(self.tx.clone());
                }
                "make-rescue-stick" => {
                    self.rescue_stick["last"] = json!({"device": self.pwd_inputs.get("stick-device").cloned().unwrap_or_default(), "state": "writing"});
                    engines::request_maint_status(self.tx.clone());
                }
                "reset-settings" => {
                    if let Err(e) = result {
                        self.toast = Some((e, "warn".into()));
                    }
                }
                "factory-reset" => {
                    if let Err(e) = result {
                        self.toast = Some((e, "warn".into()));
                    }
                }
                "enroll-tpm" => match result {
                    Ok(_) => {
                        self.demo_pending_keys.push("tpm".into());
                        self.toast = Some((
                                "Automatic unlock is set up at the next start. Your passphrase keeps working too.".into(),
                                "ok".into(),
                            ));
                        engines::request_maint_status(self.tx.clone());
                    }
                    Err(e) => {
                        self.toast = Some((e, "warn".into()));
                    }
                },
                "enroll-tpm-pin" => match result {
                    Ok(_) => {
                        self.demo_pending_keys.push("tpm-pin".into());
                        self.toast = Some((
                                "Unlock with a PIN is set up at the next start; from then on, type the PIN at every start. Your passphrase keeps working too.".into(),
                                "ok".into(),
                            ));
                        engines::request_maint_status(self.tx.clone());
                    }
                    Err(e) => {
                        self.toast = Some((e, "warn".into()));
                    }
                },
                "remove-tpm" => match result {
                    Ok(_) => {
                        self.demo_pending_keys.push("remove-tpm".into());
                        self.toast = Some((
                                "Automatic unlock goes at the next start; from then on the disk asks for your passphrase.".into(),
                                "info".into(),
                            ));
                        engines::request_maint_status(self.tx.clone());
                    }
                    Err(e) => {
                        self.toast = Some((e, "warn".into()));
                    }
                },
                "change-passphrase" => match result {
                    Ok(_) => {
                        self.demo_pending_keys.push("passphrase".into());
                        self.toast = Some((
                                "The new passphrase and start-up keyboard are made at the next start: type the old one then, the new one after.".into(),
                                "ok".into(),
                            ));
                        engines::request_maint_status(self.tx.clone());
                    }
                    Err(e) => {
                        self.toast = Some((e, "warn".into()));
                    }
                },
                "cancel-key-changes" => {
                    self.demo_pending_keys.clear();
                    self.maint["security"]["keysPending"] = json!([]);
                    self.toast = Some((
                        "Nothing changes at the next start: the disk's keys stay as they are."
                            .into(),
                        "info".into(),
                    ));
                }
                "prepare-own-keys" => {
                    if self.demo {
                        self.apply_demo_state("security-ownkeys", &[]);
                    } else {
                        engines::request_maint_status(self.tx.clone());
                    }
                }
                "enroll-own-keys" => {
                    self.maint["security"]["ownKeys"]["own"] = json!(true);
                    self.maint["security"]["ownKeys"]["setupMode"] = json!(false);
                    self.toast = Some((
                        "The keys are in the firmware. Restart, and switch Secure Boot on in the firmware settings if it is off.".into(),
                        "ok".into(),
                    ));
                }
                "set-storage-limit" => match result {
                    Ok(_) => {
                        let gb = self
                            .pwd_inputs
                            .get("limit")
                            .and_then(|s| s.parse::<f64>().ok())
                            .unwrap_or(0.0);
                        self.toast = Some((
                            if gb > 0.0 {
                                "The limit is set."
                            } else {
                                "The limit is removed."
                            }
                            .into(),
                            "ok".into(),
                        ));
                        engines::request_host_storage(self.tx.clone());
                    }
                    Err(e) => {
                        self.toast = Some((e, "info".into()));
                    }
                },
                "set-start-menu" if result.is_ok() => {
                    self.start_menu["shown"] = json!(self
                        .pwd_inputs
                        .get("menu-shown")
                        .map(|s| s == "true")
                        .unwrap_or(false));
                }
                _ => {}
            },
            Ev::Toast(msg, tone) => self.toast = Some((msg, tone)),
            Ev::Diff { path, diff } => {
                if let Some(c) = self.changes.iter_mut().find(|c| c.path == path) {
                    if !c.secret {
                        c.diff = diff;
                    }
                }
            }
            Ev::HostStorage(v) => {
                let val = parse_json_result(v);
                let me = std::env::var("USER").unwrap_or_default();
                let mut areas = Vec::new();
                for a in val["areas"].as_array().into_iter().flatten() {
                    let id = a["id"].as_str().unwrap_or("");
                    let kind = id.split(':').next().unwrap_or("");
                    let person = a["person"].as_str().unwrap_or("");
                    if !["containers", "vm", "nix"].contains(&kind)
                        || (!person.is_empty() && person != me)
                    {
                        continue;
                    }
                    areas.push(a.clone());
                }
                areas
                    .sort_by_key(|a| !a["person"].as_str().map(|p| !p.is_empty()).unwrap_or(false));
                self.host_storage = json!({"available": true, "counted": val["counted"].as_bool().unwrap_or(false), "areas": areas});
            }
            Ev::RescueSticks(v) => {
                let list = parse_json_result(v);
                let sticks = list.as_array().cloned().unwrap_or_default();
                self.rescue_stick["sticks"] = json!(sticks);
                self.rescue_stick["looking"] = json!(false);
            }
            Ev::FingerprintChanged(st) => {
                self.finger = st;
            }
            Ev::FingerprintFinished(ok, msg) => {
                self.finger.enrolling = false;
                self.toast = Some((msg, if ok { "ok" } else { "warn" }.into()));
                self.request_finger_refresh();
            }
            Ev::FaceChanged(st) => {
                self.face = st;
            }
            Ev::FaceFinished(ok, msg) => {
                self.face.enrolling = false;
                self.toast = Some((msg, if ok { "ok" } else { "warn" }.into()));
                self.request_face_refresh();
            }
            Ev::Ddc(found) => {
                self.display.searching = false;
                let mut monitors = sys::backlights();
                monitors.extend(found);
                self.display.monitors = monitors;
            }
            Ev::BatteryHistory(h) => {
                self.demo_battery_history = h;
            }
            Ev::Extras(installed, running) => {
                self.demo_fan_installed = installed;
                self.demo_fan_running = running;
            }
            Ev::Network(v) => {
                if let Some(obj) = v.as_object() {
                    for (k, val) in obj {
                        self.network[k] = val.clone();
                    }
                }
            }
            Ev::Ports(p) => {
                self.ports = p;
            }
            Ev::HealthExtras {
                disks,
                start_time,
                timers,
            } => {
                if !disks.is_empty() {
                    self.disks = disks;
                }
                if start_time["total"].as_f64().unwrap_or(0.0) > 0.0 {
                    self.start_time = start_time;
                }
                if !timers.is_empty() {
                    self.timers = timers;
                }
            }
        }
    }

    fn apply_maint_status(&mut self, s: &Value) {
        self.maint = s.clone();
        if self.maint.get("health").is_none() {
            self.maint["health"] = json!([]);
        }
        if let Some(checks) = self.maint["health"].as_array() {
            self.health_checks = checks.clone();
            self.health_valid = true;
        }
        if self.device.os.is_empty() {
            let version = s["version"].as_str().unwrap_or("");
            let name = s["name"].as_str().unwrap_or("Asima OS");
            self.device.os = format!("{name} {version}").trim().to_string();
        }
        let running = s["version"].as_str().unwrap_or("").to_string();
        let display_running = display_version(&running);
        if !display_running.is_empty() {
            self.maint["displayVersion"] = json!(display_running);
        }
        if let Some(k) = s.get("startupKeyboard").and_then(|v| v.as_str()) {
            if !k.is_empty() {
                self.startup_keyboard = k.to_string();
            }
        }
        self.apply_versions(s);
        if let Some(w) = s["window"]["window"].as_str() {
            self.maintenance_window = w.to_string();
        }
        self.rescue_stick = json!({
            "available": s["rescue"].as_bool().unwrap_or(false),
            "sticks": self.rescue_stick["sticks"].clone(),
            "looking": false,
            "last": s["rescueStick"].clone(),
        });
        let mut daily = 0;
        let mut updates = 0;
        self.snapshots.clear();
        for v in s["snapshots"].as_array().into_iter().flatten() {
            let update = v["kind"].as_str() == Some("update");
            if update {
                updates += 1;
            } else {
                daily += 1;
            }
            let label = if update {
                format!(
                    "Before updating to {}",
                    display_version(v["label"].as_str().unwrap_or(""))
                )
            } else {
                "Snapshot of your files".into()
            };
            let when = v["when"].as_str().unwrap_or("");
            let when_text = format_snapshot_when(when);
            self.snapshots.push(SnapRow {
                id: v["id"].as_str().unwrap_or("").into(),
                keep: v["keep"].as_bool().unwrap_or(false),
                kind: if update {
                    "update".into()
                } else {
                    "daily".into()
                },
                label,
                when: if when_text.is_empty() {
                    "Kept for going back".into()
                } else {
                    when_text
                },
                size: v["size"].as_f64().unwrap_or(-1.0),
                folder: if update {
                    String::new()
                } else {
                    let home = std::env::var("HOME").unwrap_or_default();
                    let name = std::path::Path::new(&home)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let folder = format!(
                        "/home/.snapshots/{}/{name}",
                        v["label"].as_str().unwrap_or("")
                    );
                    if std::path::Path::new(&folder).is_dir() {
                        folder
                    } else {
                        String::new()
                    }
                },
            });
        }
        self.maint["snapshotInfo"] = json!({
            "snapshotsDaily": daily, "snapshotsUpdate": updates, "snapshotsSize": -1,
            "snapshotSchedule": s["snapshotSchedule"].as_str().unwrap_or("daily")
        });
        // crashes
        let mut crashes = Vec::new();
        for c in s["crashes"].as_array().into_iter().flatten() {
            let resolved = c["resolved"].as_bool().unwrap_or(false);
            if c["kind"].as_str() == Some("start") {
                crashes.push(json!({
                    "kind": "start", "title": format!("Asima OS {} didn't start properly", display_version(c["version"].as_str().unwrap_or(""))),
                    "detail": sentence(c["detail"].as_str().unwrap_or("")),
                    "when": format_epoch(c["at"].as_f64().unwrap_or(0.0)), "log": "", "resolved": resolved
                }));
            } else {
                crashes.push(json!({
                    "kind": "crash", "title": "The system stopped with an error",
                    "detail": "The kernel's last messages were kept",
                    "when": format_epoch(c["at"].as_f64().unwrap_or(0.0)), "log": c["log"].as_str().unwrap_or(""),
                    "resolved": resolved
                }));
            }
        }
        self.crashes = crashes;
        let prepared = s["reset"]["prepared"].as_bool().unwrap_or(false);
        if prepared {
            self.reset_prepared = true;
        } else if self.reset_prepared && !self.demo {
            self.reset_prepared = false;
            self.reset_key.clear();
        }
        self.maint_available = true;
        if self.page == Page::Snapshots || self.page == Page::Versions {
            let tx = self.tx.clone();
            engines::request_health_extras(tx);
        }
    }

    fn apply_versions(&mut self, s: &Value) {
        let running = s["version"].as_str().unwrap_or("").to_string();
        let list = s["versions"].as_array().cloned().unwrap_or_default();
        let unfinished = s["unfinished"].clone();
        let mut running_role = String::new();
        let mut backup = String::new();
        let mut current_good = false;
        let mut current_on_trial = false;
        let mut current_skipped = false;
        let mut present: HashSet<String> = HashSet::new();
        for o in &list {
            let menu = o["role"].as_str().unwrap_or("").to_string();
            if o["running"].as_bool().unwrap_or(false) {
                running_role = menu.clone();
            }
            if menu == "current" {
                current_good = o["blessed"].as_bool().unwrap_or(false);
                let tries_left = o["triesLeft"].as_i64().unwrap_or(-1);
                current_on_trial = !current_good && tries_left > 0;
                current_skipped = !current_good && tries_left == 0;
                if current_good || current_on_trial {
                    present.insert(menu.clone());
                }
            }
            if menu == "backup" {
                present.insert(menu.clone());
            }
        }
        if s["rescue"].as_bool().unwrap_or(false) {
            present.insert("rescue".into());
        }
        let order: Vec<String> = s["startOrder"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .filter(|v: &Vec<String>| !v.is_empty())
            .unwrap_or_else(|| vec!["current".into(), "backup".into(), "rescue".into()]);
        let mut top = String::new();
        if current_on_trial {
            top = "current".into();
        } else {
            for p in &order {
                if present.contains(p) {
                    top = p.clone();
                    break;
                }
            }
        }
        let started_once = running_role == "backup" && current_good && top == "current";
        self.versions.clear();
        for o in &list {
            let is_running = o["running"].as_bool().unwrap_or(false);
            let blessed = o["blessed"].as_bool().unwrap_or(false);
            let ver = o["version"].as_str().unwrap_or("").to_string();
            let menu = o["role"].as_str().unwrap_or("").to_string();
            let tries_left = o["triesLeft"].as_i64().unwrap_or(-1);
            let tries_done = o["triesDone"].as_i64().unwrap_or(0);
            let didnt_finish = menu == "current" && !blessed && tries_left == 0 && !is_running;
            let failed = menu == "failed";
            let next = !is_running && menu == top && !didnt_finish;
            let image = o["image"].as_bool().unwrap_or(false);
            if !is_running && !failed && !didnt_finish && (menu == "backup" || menu == "current") {
                backup = ver.clone();
            }
            let boot = if !o["bootable"].as_bool().unwrap_or(true) {
                "Its start menu entry is missing".to_string()
            } else if didnt_finish {
                format!("Didn't finish starting {tries_done} time(s)")
            } else if failed {
                "Didn't start".into()
            } else if blessed {
                "Started fine".into()
            } else if next {
                "Starts after a restart".into()
            } else {
                format!("{tries_left} attempt(s) left")
            };
            let role = if is_running {
                "running"
            } else if didnt_finish {
                "unfinished"
            } else if next {
                "next"
            } else if failed {
                "failed"
            } else if menu == "backup" {
                "backup"
            } else {
                "kept"
            };
            let next_once = o["nextOnce"].as_bool().unwrap_or(false);
            let menu_title = match menu.as_str() {
                "current" => "Current",
                "backup" => "Backup",
                "failed" => "Failed update",
                _ => "Not in the start menu",
            };
            let tone = if is_running {
                if blessed {
                    "ok"
                } else {
                    "info"
                }
            } else if failed || didnt_finish || !image {
                "error"
            } else {
                "info"
            };
            let status = if is_running {
                if blessed {
                    "Running · good"
                } else {
                    "Running · being checked"
                }
            } else if !image {
                "Damaged"
            } else if didnt_finish {
                "Didn't finish starting"
            } else if failed {
                "Failed to start"
            } else if next_once {
                "Starts once next time"
            } else if next && blessed {
                "Starts next time"
            } else if next {
                "Installed · restart"
            } else {
                "Ready"
            };
            let installed_at = o["installed"].as_f64().unwrap_or(0.0);
            let detail = if is_running {
                if started_once {
                    "The backup version, started once. The current version starts again next time."
                } else if !unfinished.is_null()
                    && unfinished.as_object().is_some_and(|o| !o.is_empty())
                {
                    "The version you are using now: the newer one didn't finish starting, so this one starts until you choose."
                } else if menu == "backup" {
                    "The version you are using now. It stays as the backup after the restart."
                } else {
                    "The version you are using now."
                }
            } else if didnt_finish {
                "It keeps its place in the start menu. Try it again, or keep the version you are using."
            } else if next && blessed {
                "It is on top of the start menu: it starts at the next start."
            } else if next {
                "Installed: it starts at the next restart."
            } else if failed {
                "This update didn't start. It is removed with the next update."
            } else {
                "Kept unchanged so you can go back to it."
            };
            self.versions.push(json!({
                "version": ver, "role": role, "menuRole": menu, "nextOnce": next_once,
                "fresh": next && !blessed, "startedOnce": is_running && started_once,
                "menuTitle": menu_title, "tone": tone, "statusText": status,
                "installed": if installed_at > 0.0 { format_epoch(installed_at) } else { String::new() },
                "size": o["size"].as_f64().unwrap_or(0.0), "boot": boot, "detail": detail
            }));
        }
        self.start_menu = json!({
            "running": running, "backup": backup,
            "settingsRollback": s["settingsRollback"].as_str().unwrap_or(""),
            "unfinished": unfinished,
            "currentOnTrial": current_on_trial, "currentSkipped": current_skipped,
            "shown": s["menuShown"].as_bool().unwrap_or(false),
            "order": s["startOrder"],
        });
    }

    pub fn on_tick(&mut self) {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        for ev in events {
            self.handle_event(ev);
        }
        if self.demo {
            // demo timers
            if self.demo_finger_enrolling {
                self.demo_finger_stage += 1;
                if self.demo_finger_stage >= 8 {
                    self.demo_finger_enrolling = false;
                    self.finger.enrolling = false;
                    if !self.demo_finger_enrolled.contains(&self.demo_finger_finger) {
                        self.demo_finger_enrolled
                            .push(self.demo_finger_finger.clone());
                    }
                    self.finger.enrolled = self.demo_finger_enrolled.clone();
                    self.toast = Some((
                        format!(
                            "Your {} is ready to use.",
                            engines::finger_title(&self.demo_finger_finger).to_lowercase()
                        ),
                        "ok".into(),
                    ));
                } else {
                    self.finger.stage = self.demo_finger_stage;
                    self.finger.enrolling = true;
                    self.finger.finger = self.demo_finger_finger.clone();
                    self.finger.stages = 8;
                    self.finger.message = format!(
                        "Lift your finger and touch again ({} of 8)",
                        self.demo_finger_stage
                    );
                }
            }
            if self.demo_face_enrolling {
                self.demo_face_progress = (self.demo_face_progress + 0.02).min(1.0);
                self.face.progress = self.demo_face_progress;
                self.face.enrolling = true;
                if self.demo_face_progress >= 1.0 {
                    self.demo_face_enrolling = false;
                    self.face.enrolling = false;
                    if self.demo_face_faces.is_empty() {
                        self.demo_face_faces.push("Your face".into());
                    }
                    self.face.faces = self.demo_face_faces.clone();
                    self.toast = Some(("Face sign-in is ready.".into(), "ok".into()));
                } else {
                    let idx = (self.demo_face_progress * 6.0).floor() as i32;
                    let hints = [
                        "straight",
                        "turn-left",
                        "turn-right",
                        "nod-up",
                        "nod-down",
                        "blink",
                    ];
                    self.demo_face_hint = hints[idx.min(5) as usize].into();
                    self.face.hint = self.demo_face_hint.clone();
                }
            }
            if let Some(until) = self.demo_rescue_writing_until {
                if Instant::now() >= until {
                    self.demo_rescue_writing_until = None;
                    self.demo_rescue_last = Some(json!({"device": "sdb", "state": "done"}));
                    self.rescue_stick["last"] = json!({"device": "sdb", "state": "done"});
                }
            }
            if self.demo_network_looking {
                self.demo_network_looking = false;
                self.demo_network_found = vec![json!({
                    "name": "Asima OS 2026.12.15.1 on asha-desktop", "version": "2026.12.15.1",
                    "url": "http://192.168.1.20:47215/asimaos-2026.12.15.1-x86_64.aosupd",
                    "file": "asimaos-2026.12.15.1-x86_64.aosupd"
                })];
                self.network["looking"] = json!(false);
                self.network["found"] = json!(self.demo_network_found);
            }
        }
        if !self.demo {
            // live device readings every 3 s
            if self.last_live.elapsed() >= Duration::from_secs(3) {
                self.last_live = Instant::now();
                self.battery = sys::battery();
                self.biometrics = self.biometrics.clone();
                if sys::desktop_kind() != "kde" {
                    // keep DDC monitors that are already found
                    let ddc: Vec<sys::Monitor> = self
                        .display
                        .monitors
                        .iter()
                        .filter(|m| m.name.starts_with("ddc:"))
                        .cloned()
                        .collect();
                    let mut fresh = sys::backlights();
                    fresh.extend(ddc);
                    self.display.monitors = fresh;
                } else {
                    self.display.monitors = sys::kde_monitors();
                }
            }
            if self.page == Page::Changes && !self.changes_loaded {
                engines::request_maint_changes(self.tx.clone());
            }
            self.dispatch_diffs();
            // Fingerprint reader added/removed: refresh every few seconds on the biometrics page
            if self.page == Page::Biometrics
                && self.history_refresh.elapsed() >= Duration::from_secs(4)
            {
                self.history_refresh = Instant::now();
            }
        }
    }

    fn dispatch_diffs(&self) {
        if self.demo {
            return;
        }
        for c in &self.changes {
            if c.secret || !c.diff.is_empty() {
                continue;
            }
            if self.show_details_for.contains_key(&c.path) {
                continue;
            }
            // Extension point handled in `request_diff`
        }
    }

    // ─────────────────────────────────────────────────────────────── readings

    pub fn maint_value(&self, key: &str) -> Value {
        self.maint.get(key).cloned().unwrap_or(Value::Null)
    }

    pub fn health_facts(&self) -> Vec<String> {
        let sec = &self.maint["security"];
        let mut facts = Vec::new();
        if sec["verity"].as_bool().unwrap_or(false) {
            facts.push("Verified system".into());
        }
        if sec["encrypted"].as_bool().unwrap_or(false) {
            facts.push("Encrypted disk".into());
        }
        if sec["secureBoot"].as_str() == Some("on") {
            facts.push("Secure Boot on".into());
        }
        facts
    }

    pub fn health_title(&self) -> String {
        if self.demo || self.maint["security"]["verity"].as_bool().unwrap_or(false) {
            "Everything looks good".into()
        } else {
            "Needs a look".into()
        }
    }

    pub fn health_text(&self) -> String {
        if self.demo || self.maint["security"]["verity"].as_bool().unwrap_or(false) {
            "System files are verified, and Asima OS looks after itself in the background.".into()
        } else {
            "System files couldn't be confirmed as verified. Run a health check.".into()
        }
    }

    pub fn set_power_profile(&mut self, profile: &str) {
        if self.demo {
            self.power.profile = profile.to_string();
            return;
        }
        if let Err(e) = sys::power_set(&self.power, profile) {
            self.toast = Some((e, "warn".into()));
        }
        self.power = sys::power_read();
    }

    pub fn set_biometrics(&mut self, key: &str, on: bool) {
        if !self.demo {
            if !self.manager_available() {
                self.toast = Some((
                    "Changing this setting needs the Asima OS Manager service (asimaos-managerd), which isn't available on this computer.".into(),
                    "info".into(),
                ));
                return;
            }
            let tx = self.tx.clone();
            engines::manager_set_bool_async(tx, "biometrics", key, on);
        }
        match key {
            "useLogin" => self.biometrics.use_login = on,
            "useUnlock" => self.biometrics.use_unlock = on,
            "useWebcam" => self.biometrics.use_webcam = on,
            _ => {}
        }
        if self.demo && key == "useWebcam" {
            self.demo_face_webcam = if on {
                "HD Webcam C615".into()
            } else {
                String::new()
            };
        }
    }

    pub fn set_shield(&mut self, key: &str, value: &str) {
        if !self.demo {
            if !self.manager_available() {
                self.toast = Some((
                    "Switching zones needs the Asima OS Manager service (asimaos-managerd), which isn't available on this computer.".into(),
                    "info".into(),
                ));
                return;
            }
            let tx = self.tx.clone();
            engines::manager_set_shield_async(tx, key, value);
        }
        if key == "killSwitch" {
            self.shield.kill_switch = value == "true";
        } else if key == "zone" {
            self.shield.zone = value.to_string();
        } else if key == "forget" {
            self.shield.remembered.retain(|r| r.uuid != value);
            for n in &mut self.shield.networks {
                if n.uuid == value {
                    n.zone = self.shield.zone.clone();
                    n.own = false;
                }
            }
        } else if key == "networkZone" {
            if let Some((uuid, zone)) = value.split_once(' ') {
                for n in &mut self.shield.networks {
                    if n.uuid == uuid {
                        n.zone = zone.to_string();
                        n.own = true;
                    }
                }
            }
        }
    }

    fn manager_available(&self) -> bool {
        self.shield.managed
    }

    pub fn set_keyboard_light(&mut self, level: i32) {
        if !self.demo {
            sys::kbd_light_set(level);
        }
        self.display.kbd_level = level;
    }

    pub fn set_monitor_brightness(&mut self, name: &str, value: i32) {
        let max = self
            .display
            .monitors
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.max)
            .unwrap_or(100);
        let v = value.clamp(0, max);
        for m in &mut self.display.monitors {
            if m.name == name {
                m.brightness = v;
            }
        }
        if !self.demo {
            sys::monitor_set(name, v);
        }
    }

    pub fn open_settings(&mut self, module: &str) {
        if self.demo || !sys::open_settings(module) {
            self.toast = Some((
                format!("Opens the desktop's settings ({module})."),
                "info".into(),
            ));
        }
    }

    pub fn open_app(&mut self, command: &str) {
        let parts: Vec<&str> = command.split_whitespace().collect();
        let first = parts.first().copied().unwrap_or("");
        let ok = !self.demo
            && !parts.is_empty()
            && Command::new(parts[0]).args(&parts[1..]).spawn().is_ok();
        if !ok {
            self.toast = Some((format!("Opens {first}."), "info".into()));
        }
    }

    pub fn copy_report(&mut self) {
        let mut lines = vec![
            format!("Device: {} ({})", self.device.model, self.device.type_label),
            format!("System: {} · {}", self.device.os, self.device.kernel),
            format!(
                "Processor: {} · {} cores / {} threads",
                self.device.cpu, self.device.cores, self.device.threads
            ),
            format!(
                "Memory: {} GB",
                (self.device.memory / (1024.0 * 1024.0 * 1024.0)).round() as i64
            ),
        ];
        for g in &self.device.gpus {
            lines.push(format!("Graphics: {} ({})", g.name, g.driver));
        }
        if self.battery.present {
            lines.push(format!(
                "Battery: {}% · health {}% · {} cycles",
                self.battery.percent, self.battery.health, self.battery.cycles as i32
            ));
        }
        let text = lines.join("\n");
        self.pwd_inputs.insert("clipboard", text);
        self.toast = Some(("System report copied.".into(), "ok".into()));
    }

    pub fn clipboard_text(&self) -> String {
        self.pwd_inputs
            .get("clipboard")
            .cloned()
            .unwrap_or_default()
    }

    // ─────────────────────────────────────────────────────────────── maintenance actions

    pub fn refresh_maint(&self) {
        engines::refresh_maint_async(self.tx.clone());
    }

    pub fn run_health_check(&mut self) {
        if self.demo {
            self.checking = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(2600));
                let _ = tx.send(Ev::MaintResult {
                    tag: "demo-health-done",
                    result: Ok(Value::Null),
                });
            });
            return;
        }
        if !self.maint_available {
            self.toast = Some((
                "A full health check needs the Asima OS Manager service, which isn't available on this computer.".into(),
                "info".into(),
            ));
            return;
        }
        self.checking = true;
        engines::call_maint_async(
            self.tx.clone(),
            "run-health-check",
            "RunHealthCheck",
            MArgs::None,
        );
    }

    pub fn clear_crashes(&mut self) {
        if self.demo {
            self.crashes.clear();
            self.toast = Some((
                "The record of failed starts and crashes is cleared.".into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Clearing old results");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "clear-history",
            "ClearHealthHistory",
            MArgs::None,
        );
    }

    fn need_service(&mut self, action: &str) {
        self.toast = Some((
            format!(
                "{action} needs the Asima OS Manager service, which isn't available on this computer."
            ),
            "info".into(),
        ));
    }

    pub fn snapshot_now(&mut self) {
        if self.demo {
            self.toast = Some((
                "Snapshot taken. Your files are kept as they are now.".into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Taking a snapshot");
            return;
        }
        engines::call_maint_async(self.tx.clone(), "snapshot-now", "SnapshotNow", MArgs::None);
    }

    pub fn delete_snapshot(&mut self, id: &str) {
        if self.demo {
            if let Some(pos) = self.snapshots.iter().position(|s| s.id == id && !s.keep) {
                self.snapshots.remove(pos);
            }
            self.toast = Some(("The snapshot is deleted.".into(), "ok".into()));
            return;
        }
        if !self.maint_available {
            self.need_service("Deleting a snapshot");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "delete-snapshot",
            "DeleteSnapshot",
            MArgs::S(id.into()),
        );
    }

    pub fn clean_up_snapshots(&mut self) {
        if self.demo {
            let mut seen_daily = false;
            let mut seen_update = false;
            let mut gone = 0;
            let mut out = Vec::new();
            for s in std::mem::take(&mut self.snapshots) {
                let seen = if s.kind == "update" {
                    &mut seen_update
                } else {
                    &mut seen_daily
                };
                if *seen {
                    gone += 1;
                } else {
                    *seen = true;
                    out.push(s);
                }
            }
            self.snapshots = out;
            self.toast = Some((
                if gone == 0 {
                    "Nothing to clean up: only the newest snapshots are kept.".into()
                } else {
                    format!("{gone} old snapshot(s) deleted.")
                },
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Cleaning up snapshots");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "clean-up-snapshots",
            "CleanUpSnapshots",
            MArgs::None,
        );
    }

    pub fn set_snapshot_schedule(&mut self, schedule: &str) {
        self.pwd_inputs.insert("schedule", schedule.into());
        let msg = if schedule == "off" {
            "Automatic snapshots are off. “Snapshot now” still works.".to_string()
        } else {
            format!(
                "Snapshots will be taken {}.",
                match schedule {
                    "weekly" => "every week",
                    "monthly" => "every month",
                    _ => "every day",
                }
            )
        };
        if self.demo {
            self.maint["snapshotSchedule"] = json!(schedule);
            self.toast = Some((msg, "ok".into()));
            return;
        }
        if !self.maint_available {
            self.need_service("Changing the snapshot schedule");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "set-snapshot-schedule",
            "SetSnapshotSchedule",
            MArgs::S(schedule.into()),
        );
        self.maint["snapshotSchedule"] = json!(schedule);
        self.toast = Some((msg, "ok".into()));
    }

    pub fn open_snapshots(&mut self) {
        if self.demo {
            return;
        }
        let _ = Command::new("xdg-open").arg("/home/.snapshots").spawn();
    }

    pub fn make_report(&mut self) {
        if self.demo {
            self.report = "# Asima OS problem report\n\nVersion 2026.11.18.1 · Secure Boot on\n\n## Health check\n\nok   system-files\nok   boot: 2026.11.18.1\nok   space: 687.6 GB free\nok   filesystem\nFAIL services: bluetooth.service\nok   secure-boot: on\n\n## Failed starts and crashes\n\nfailed start of 2026.11.17.1: the login screen did not start (desktop)\n\n## Errors since this start\n\n[   12.410213] bluetoothd[812]: Failed to set mode: Failed (0x03)\n".into();
            return;
        }
        if !self.maint_available {
            self.need_service("A problem report");
            return;
        }
        self.reporting = true;
        engines::call_maint_async(
            self.tx.clone(),
            "problem-report",
            "ProblemReport",
            MArgs::None,
        );
    }

    pub fn save_report(&mut self, path: &str) {
        if std::fs::write(path, &self.report).is_ok() {
            self.toast = Some((
                "Report saved. Nothing was sent anywhere.".into(),
                "ok".into(),
            ));
        } else {
            self.toast = Some((
                "The report could not be saved there.".into(),
                "error".into(),
            ));
        }
    }

    pub fn copy_text(&mut self, text: &str) {
        self.pwd_inputs.insert("clipboard", text.to_string());
        self.toast = Some(("Copied.".into(), "ok".into()));
    }

    pub fn revert_change(&mut self, path: &str) {
        if self.demo {
            self.changes.retain(|c| c.path != path);
            self.toast = Some((
                format!("{path} is back to its factory version."),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Restoring a factory file");
            return;
        }
        self.pwd_inputs.insert("revert", path.into());
        engines::call_maint_async(
            self.tx.clone(),
            "restore-etc",
            "RestoreEtc",
            MArgs::S(path.into()),
        );
    }

    pub fn reset_settings(&mut self) {
        if self.demo {
            self.toast = Some(("Demo mode: no setting was changed.".into(), "info".into()));
            return;
        }
        if !self.maint_available {
            self.need_service("Resetting the settings");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "reset-settings",
            "ResetSettings",
            MArgs::None,
        );
    }

    pub fn start_version_once(&mut self, version: &str) {
        if self.demo {
            self.toast = Some((
                format!(
                    "The next start will use {version} once. After that, {} is used again.",
                    display_version(self.maint["version"].as_str().unwrap_or(""))
                ),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Starting another version");
            return;
        }
        self.pwd_inputs.insert(
            "version-msg",
            format!("The next start uses {version} once."),
        );
        engines::call_maint_async(
            self.tx.clone(),
            "set-default-version",
            "SetDefaultVersion",
            MArgs::SB(version.into(), true),
        );
    }

    pub fn make_version_current(&mut self, version: &str) {
        if self.demo {
            self.toast = Some((
                format!("{version} will be used from the next start. Nothing was deleted."),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Changing the version that starts");
            return;
        }
        self.pwd_inputs.insert(
            "version-msg",
            format!("{version} is the current version from the next start. Nothing was deleted."),
        );
        engines::call_maint_async(
            self.tx.clone(),
            "set-default-version",
            "SetDefaultVersion",
            MArgs::SB(version.into(), false),
        );
    }

    pub fn set_start_menu_shown(&mut self, shown: bool) {
        if self.demo {
            self.start_menu["shown"] = json!(shown);
            self.toast = Some((
                if shown {
                    "The start menu shows for three seconds at every start."
                } else {
                    "The computer starts straight away. Hold Space while it starts to see the start menu."
                }
                .into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Changing the start menu");
            return;
        }
        self.pwd_inputs
            .insert("menu-shown", if shown { "true" } else { "false" }.into());
        engines::call_maint_async(
            self.tx.clone(),
            "set-start-menu",
            "SetStartMenuShown",
            MArgs::B(shown),
        );
        self.start_menu["shown"] = json!(shown);
    }

    pub fn set_start_order(&mut self, order: Vec<String>) {
        if self.demo {
            self.start_menu["order"] = json!(order);
            return;
        }
        if !self.maint_available {
            self.need_service("Changing the start menu");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "set-start-order",
            "SetStartOrder",
            MArgs::AS(order.clone()),
        );
        self.start_menu["order"] = json!(order);
    }

    pub fn set_maintenance_window(&mut self, window: &str) {
        let msg = match window {
            "night" => "Maintenance runs at night, between 01:00 and 04:00.",
            "evening" => "Maintenance runs in the evening, between 19:00 and 22:00.",
            _ => "Maintenance runs at any time, quietly in the background.",
        };
        self.pwd_inputs.insert("window", window.into());
        if self.demo {
            self.maintenance_window = window.into();
            self.maint["window"] = json!({"window": window});
            self.toast = Some((msg.into(), "ok".into()));
            return;
        }
        if !self.maint_available {
            self.need_service("Choosing when maintenance runs");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "set-maintenance-window",
            "SetMaintenanceWindow",
            MArgs::S(window.into()),
        );
        self.maintenance_window = window.into();
        self.maint["window"] = json!({"window": window});
        self.toast = Some((msg.into(), "ok".into()));
    }

    pub fn find_rescue_sticks(&mut self) {
        if self.demo {
            self.rescue_stick["sticks"] = engines::demo_rescue_sticks()["sticks"].clone();
            return;
        }
        if !self.maint_available {
            self.need_service("Making a Rescue stick");
            return;
        }
        self.rescue_stick["looking"] = json!(true);
        engines::request_rescue_sticks(self.tx.clone());
    }

    pub fn make_rescue_stick(&mut self, device: &str) {
        if self.demo {
            self.rescue_stick["last"] = json!({"device": device, "state": "writing"});
            self.demo_rescue_writing_until = Some(Instant::now() + Duration::from_secs(3));
            return;
        }
        if !self.maint_available {
            self.need_service("Making a Rescue stick");
            return;
        }
        self.pwd_inputs.insert("stick-device", device.into());
        engines::call_maint_async(
            self.tx.clone(),
            "make-rescue-stick",
            "MakeRescueStick",
            MArgs::S(device.into()),
        );
    }

    pub fn restore_snapshot(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        if self.demo {
            self.toast = Some((
                format!("{} item(s) copied back to your home folder.", paths.len()),
                "ok".into(),
            ));
            return;
        }
        engines::restore_snapshot_items(self.tx.clone(), paths);
    }

    // ─────────────────────────────────────────────────────────────── security actions

    fn pending_code(&self) -> String {
        format!(
            "{} {}",
            1000 + (self.started.elapsed().as_millis() % 9000),
            1000 + ((self.started.elapsed().as_nanos() / 7) % 9000)
        )
    }

    pub fn approve_key(&mut self) {
        if self.demo {
            let code = self.pending_code();
            self.pending_code = code.clone();
            self.maint["security"]["keyPending"] = json!(true);
            self.maint["security"]["pendingCode"] = json!(code);
            return;
        }
        if !self.maint_available {
            self.need_service("Approving the Asima OS key");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "approve-key",
            "ApproveAsimaosKey",
            MArgs::None,
        );
    }

    pub fn cancel_key_approval(&mut self) {
        if self.demo {
            self.maint["security"]["keyPending"] = json!(false);
            self.pending_code.clear();
            self.toast = Some((
                "Cancelled. Nothing changes at the next start.".into(),
                "info".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Cancelling the key approval");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "cancel-key-approval",
            "CancelKeyApproval",
            MArgs::None,
        );
        self.maint["security"]["keyPending"] = json!(false);
        self.pending_code.clear();
        self.toast = Some((
            "Cancelled. Nothing changes at the next start.".into(),
            "info".into(),
        ));
    }

    pub fn retire_keys(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        if self.demo {
            self.retire_code = self.pending_code();
            self.maint["security"]["retirePending"] = json!(true);
            self.maint["security"]["retireCode"] = json!(self.retire_code);
            return;
        }
        if !self.maint_available {
            self.need_service("Retiring keys");
            return;
        }
        engines::call_maint_async(self.tx.clone(), "retire-keys", "RetireKeys", MArgs::AS(ids));
    }

    pub fn cancel_retire_keys(&mut self) {
        if self.demo {
            self.maint["security"]["retirePending"] = json!(false);
            self.retire_code.clear();
            self.toast = Some((
                "Cancelled. Nothing changes at the next start.".into(),
                "info".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Cancelling");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "cancel-retire-keys",
            "CancelRetireKeys",
            MArgs::None,
        );
        self.maint["security"]["retirePending"] = json!(false);
        self.retire_code.clear();
        self.toast = Some((
            "Cancelled. Nothing changes at the next start.".into(),
            "info".into(),
        ));
    }

    pub fn prepare_own_keys(&mut self) {
        if self.demo {
            let _ = &self.own_dropped;
            self.maint["security"]["ownKeys"] = json!({
                "prepared": true, "setupMode": false, "own": false,
                "certificates": self.maint["security"]["ownKeys"]["certificates"].clone()
            });
            self.maint["security"]["secureBoot"] = json!("on");
            self.maint["security"]["keyApproved"] = json!(true);
            return;
        }
        if !self.maint_available {
            self.need_service("Own Secure Boot keys");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "prepare-own-keys",
            "PrepareOwnKeys",
            MArgs::None,
        );
    }

    pub fn enroll_own_keys(&mut self, drop: Vec<String>) {
        if self.demo {
            self.maint["security"]["ownKeys"]["own"] = json!(true);
            self.maint["security"]["ownKeys"]["setupMode"] = json!(false);
            self.toast = Some((
                "The keys are in the firmware. Restart, and switch Secure Boot on in the firmware settings if it is off.".into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Own Secure Boot keys");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "enroll-own-keys",
            "EnrollOwnKeys",
            MArgs::AS(drop),
        );
        self.toast = Some((
            "The keys are in the firmware. Restart, and switch Secure Boot on in the firmware settings if it is off.".into(),
            "ok".into(),
        ));
    }

    pub fn enroll_tpm(&mut self, passphrase: &str) {
        if self.demo {
            self.demo_pending_keys.push("tpm".into());
            self.toast = Some((
                "Automatic unlock is set up at the next start. Your passphrase keeps working too."
                    .into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Setting up automatic unlock");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "enroll-tpm",
            "EnrollTpm",
            MArgs::S(passphrase.into()),
        );
    }

    pub fn enroll_tpm_pin(&mut self, passphrase: &str, pin: &str) {
        if self.demo {
            self.demo_pending_keys.push("tpm-pin".into());
            self.toast = Some((
                "Unlock with a PIN is set up at the next start; from then on, type the PIN at every start. Your passphrase keeps working too.".into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Setting up unlock with a PIN");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "enroll-tpm-pin",
            "EnrollTpmPin",
            MArgs::SS(passphrase.into(), pin.into()),
        );
    }

    pub fn remove_tpm(&mut self) {
        if self.demo {
            self.demo_pending_keys.push("remove-tpm".into());
            self.toast = Some((
                "Automatic unlock goes at the next start; from then on the disk asks for your passphrase.".into(),
                "info".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Turning off automatic unlock");
            return;
        }
        engines::call_maint_async(self.tx.clone(), "remove-tpm", "RemoveTpm", MArgs::None);
    }

    pub fn change_passphrase(&mut self, current: &str, next: &str, keyboard: &str) {
        if !self.demo && keyboard != "us" {
            self.set_typing_layout(keyboard);
        }
        if self.demo {
            self.demo_pending_keys.push("passphrase".into());
            self.toast = Some((
                "The new passphrase and start-up keyboard are made at the next start: type the old one then, the new one after.".into(),
                "ok".into(),
            ));
            return;
        }
        if !self.maint_available {
            self.need_service("Changing the disk passphrase");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "change-passphrase",
            "ChangePassphraseWithKeyboard",
            MArgs::Sss(current.into(), next.into(), keyboard.into()),
        );
    }

    pub fn set_typing_layout(&mut self, _keyboard: &str) {
        // The live session's keyboard layout is the desktop's own setting.
    }

    pub fn new_recovery_key(&mut self, current: &str) {
        if self.demo {
            self.demo_pending_keys.push("recovery-key".into());
            self.demo_new_key = demo_recovery_key();
            return;
        }
        if !self.maint_available {
            self.need_service("Making a new recovery key");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "new-recovery-key",
            "NewRecoveryKey",
            MArgs::S(current.into()),
        );
    }

    pub fn cancel_key_changes(&mut self) {
        self.demo_pending_keys.clear();
        if !self.demo {
            if !self.maint_available {
                self.need_service("Cancelling the disk's key changes");
                return;
            }
            engines::call_maint_async(
                self.tx.clone(),
                "cancel-key-changes",
                "CancelKeyChanges",
                MArgs::None,
            );
        }
        self.maint["security"]["keysPending"] = json!([]);
        self.toast = Some((
            "Nothing changes at the next start: the disk's keys stay as they are.".into(),
            "info".into(),
        ));
    }

    pub fn keys_result_seen(&mut self) {
        if self.demo {
            self.maint["security"]
                .as_object_mut()
                .map(|o| o.remove("keysResult"));
            return;
        }
        if self.maint_available {
            engines::call_maint_async(
                self.tx.clone(),
                "keys-result-seen",
                "KeysResultSeen",
                MArgs::None,
            );
            self.maint["security"]
                .as_object_mut()
                .map(|o| o.remove("keysResult"));
        }
    }

    pub fn restart_now(&mut self) {
        if self.demo {
            self.toast = Some((
                "Demo mode: the computer would restart now.".into(),
                "info".into(),
            ));
            return;
        }
        if Command::new("systemctl").arg("reboot").spawn().is_err() {
            self.toast = Some((
                "The computer couldn't be restarted. Use the power menu.".into(),
                "warn".into(),
            ));
        }
    }

    pub fn restart_to_firmware(&mut self) {
        if self.demo {
            self.toast = Some((
                "Demo mode: the computer would now restart into its firmware settings.".into(),
                "info".into(),
            ));
            return;
        }
        if Command::new("systemctl")
            .args(["reboot", "--firmware-setup"])
            .spawn()
            .is_err()
        {
            self.toast = Some((
                "The firmware settings could not be opened. Restart and press the setup key (often F2 or Del).".into(),
                "warn".into(),
            ));
        }
    }

    pub fn prepare_factory_reset(&mut self, fresh: Value) {
        if !self.demo {
            if !self.maint_available {
                self.need_service("Preparing the factory reset");
                return;
            }
            engines::call_maint_async(
                self.tx.clone(),
                "prepare-factory-reset",
                "PrepareFactoryReset",
                MArgs::S(fresh.to_string()),
            );
            return;
        }
        self.demo_reset_prepared = true;
        self.demo_reset_key = if self.maint["security"]["encrypted"]
            .as_bool()
            .unwrap_or(false)
        {
            demo_recovery_key()
        } else {
            String::new()
        };
        self.reset_prepared = true;
        self.reset_key = self.demo_reset_key.clone();
    }

    pub fn cancel_factory_reset(&mut self) {
        if !self.demo && self.maint_available && (self.reset_prepared || self.demo_reset_prepared) {
            engines::call_maint_async(
                self.tx.clone(),
                "cancel-factory-reset",
                "CancelFactoryReset",
                MArgs::None,
            );
        }
        self.reset_prepared = false;
        self.reset_key.clear();
        self.demo_reset_prepared = false;
        self.demo_reset_key.clear();
    }

    pub fn factory_reset(&mut self) {
        if self.demo {
            self.toast = Some(("Demo mode: nothing was deleted.".into(), "info".into()));
            return;
        }
        if !self.maint_available {
            self.need_service("Factory reset");
            return;
        }
        engines::call_maint_async(
            self.tx.clone(),
            "factory-reset",
            "ScheduleFactoryReset",
            MArgs::None,
        );
    }

    // ─────────────────────────────────────────────────────────────── host actions

    pub fn refresh_host_storage(&mut self) {
        if self.demo {
            self.host_storage = engines::demo_host_storage();
            return;
        }
        engines::request_host_storage(self.tx.clone());
    }

    pub fn set_storage_limit(&mut self, area: &str, gb: f64) {
        let bytes = if gb <= 0.0 { 0u64 } else { (gb * 1e9) as u64 };
        if self.demo {
            if let Some(areas) = self.host_storage["areas"].as_array_mut() {
                for a in areas {
                    if a["id"].as_str() == Some(area) {
                        a["limit"] = if bytes == 0 {
                            Value::Null
                        } else {
                            json!(bytes as f64)
                        };
                    }
                }
            }
            return;
        }
        if !self.maint_available {
            self.toast = Some((
                "Disk limits need Asima OS Manager's service, which isn't available here.".into(),
                "info".into(),
            ));
            return;
        }
        self.pwd_inputs.insert("limit", format!("{gb}"));
        engines::call_maint_async(
            self.tx.clone(),
            "set-storage-limit",
            "SetStorageLimit",
            MArgs::SU64(area.into(), bytes),
        );
    }

    pub fn read_ports(&mut self) {
        if self.demo {
            self.ports = engines::demo_ports();
            return;
        }
        engines::request_ports(self.tx.clone());
    }

    pub fn keep_gpu(&mut self, address: &str, slot: &str) {
        if self.demo {
            for g in &mut self.passthrough.gpus {
                g.kept = g.address == address;
            }
            self.passthrough.kept = slot.into();
            self.toast = Some((
                "The graphics card is kept for virtual machines from the next start.".into(),
                "ok".into(),
            ));
            return;
        }
        engines::start_unit_async(
            self.tx.clone(),
            format!("asimaos-passthrough-on@{address}.service"),
            "The graphics card is kept for virtual machines from the next start. Restart when you're ready.".into(),
        );
    }

    pub fn release_gpu(&mut self) {
        if self.demo {
            for g in &mut self.passthrough.gpus {
                g.kept = false;
            }
            self.passthrough.kept.clear();
            self.toast = Some((
                "The graphics card goes back to Asima OS at the next start.".into(),
                "ok".into(),
            ));
            return;
        }
        engines::start_unit_async(
            self.tx.clone(),
            "asimaos-passthrough-off.service".into(),
            "The graphics card goes back to Asima OS at the next start.".into(),
        );
    }

    pub fn host_open_url(&mut self, url: &str) {
        if self.demo || Command::new("xdg-open").arg(url).spawn().is_err() {
            self.toast = Some((format!("Opens {url}."), "info".into()));
        }
    }

    pub fn free_up_space_host(&mut self) {
        if self.demo {
            self.toast = Some(("Unused container images removed.".into(), "ok".into()));
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let out = Command::new("podman")
                .args(["image", "prune", "--all", "--force"])
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    let lines = String::from_utf8_lossy(&o.stdout);
                    let images = lines.lines().filter(|l| !l.is_empty()).count();
                    let _ = tx.send(Ev::Toast(
                        if images > 0 {
                            format!("{images} unused container image(s) removed.")
                        } else {
                            "No unused container images.".into()
                        },
                        "ok".into(),
                    ));
                    engines::request_host_storage(tx.clone());
                }
                _ => {
                    let _ = tx.send(Ev::Toast(
                        "Unused container images could not be removed.".into(),
                        "warn".into(),
                    ));
                }
            }
        });
    }

    pub fn start_fan_control(&mut self) {
        if self.demo {
            self.demo_fan_running = true;
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ok = Command::new("systemctl")
                .args(["enable", "--now", "coolercontrold.service"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let _ = tx.send(Ev::Extras(true, true));
            }
        });
    }

    pub fn open_fan_control(&mut self) {
        self.host_open_url("http://localhost:11987");
    }

    // ─────────────────────────────────────────────────────────────── biometrics actions

    pub fn finger_enroll(&mut self, finger: &str) {
        if self.finger.enrolling {
            return;
        }
        if self.demo {
            self.demo_finger_enrolling = true;
            self.demo_finger_stage = 0;
            self.demo_finger_finger = finger.into();
            self.finger.enrolling = true;
            self.finger.finger = finger.into();
            self.finger.stage = 0;
            self.finger.stages = 8;
            self.finger.message = format!(
                "Touch the sensor with your {}",
                engines::finger_title(finger).to_lowercase()
            );
            return;
        }
        if !self.finger.available {
            return;
        }
        let msg = format!(
            "Touch the sensor with your {}",
            engines::finger_title(finger).to_lowercase()
        );
        self.finger.enrolling = true;
        self.finger.finger = finger.into();
        self.finger.stage = 0;
        self.finger.message = msg;
        engines::fingerprint_enroll(self.tx.clone(), finger.into());
    }

    pub fn finger_cancel(&mut self) {
        if self.demo {
            self.demo_finger_enrolling = false;
        } else {
            engines::fingerprint_cancel();
        }
        self.finger.enrolling = false;
        self.finger.message.clear();
    }

    pub fn finger_remove_all(&mut self) {
        if self.demo {
            self.demo_finger_enrolled.clear();
            self.finger.enrolled.clear();
            self.toast = Some(("All fingerprints were removed.".into(), "ok".into()));
            return;
        }
        engines::fingerprint_remove_all(self.tx.clone());
    }

    pub fn face_enroll(&mut self) {
        if self.face.enrolling {
            return;
        }
        let label = if self.face.faces.is_empty() {
            "Your face"
        } else {
            "Alternative look"
        };
        if self.demo {
            self.demo_face_enrolling = true;
            self.demo_face_progress = 0.0;
            self.demo_face_hint = "look".into();
            self.face.enrolling = true;
            self.face.progress = 0.0;
            self.face.hint = "look".into();
            return;
        }
        if !self.face.service {
            self.toast = Some((
                "Face sign-in needs the Asima OS face service (asimaosed), which isn't available on this computer.".into(),
                "warn".into(),
            ));
            return;
        }
        self.face.enrolling = true;
        self.face.progress = 0.0;
        self.face.hint = "look".into();
        engines::face_enroll(self.tx.clone(), label.into());
    }

    pub fn face_cancel(&mut self) {
        if self.demo {
            self.demo_face_enrolling = false;
        } else {
            engines::face_cancel();
        }
        self.face.enrolling = false;
        self.face.progress = 0.0;
        self.face.hint.clear();
    }

    pub fn face_remove_all(&mut self) {
        if self.demo {
            self.demo_face_faces.clear();
            self.face.faces.clear();
            self.toast = Some(("Face data removed from this device.".into(), "ok".into()));
            return;
        }
        engines::face_remove_all(self.tx.clone());
    }

    // ─────────────────────────────────────────────────────────────── network / rescue file shares

    pub fn share_update(&mut self, path: &str) {
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if self.demo {
            self.demo_network_sharing = name;
            self.network["sharing"] = json!(self.demo_network_sharing);
            self.toast = Some((
                "Other Asima OS computers on this network can get this update for the next hour."
                    .into(),
                "ok".into(),
            ));
            return;
        }
        let _ = Command::new("systemctl")
            .args(["--user", "stop", "asimaos-update-share"])
            .status();
        let _ = Command::new("systemd-run")
            .args([
                "--user",
                "--unit=asimaos-update-share",
                "--collect",
                "--property=RuntimeMaxSec=3600",
                "/usr/lib/asimaos/asimaos-update-share",
                path,
            ])
            .status();
        self.network["sharing"] = json!(name);
        self.demo_network_sharing = self.network["sharing"].as_str().unwrap_or("").to_string();
    }

    pub fn stop_sharing(&mut self) {
        if !self.demo {
            let _ = Command::new("systemctl")
                .args(["--user", "stop", "asimaos-update-share"])
                .status();
        }
        self.network["sharing"] = json!("");
        self.demo_network_sharing.clear();
    }

    pub fn find_on_network(&mut self) {
        if self.demo {
            self.demo_network_looking = true;
            self.network["looking"] = json!(true);
            return;
        }
        self.network["looking"] = json!(true);
        engines::find_on_network_async(self.tx.clone());
    }

    pub fn get_from_network(&mut self, url: &str, file: &str) {
        if self.demo {
            self.demo_network_downloading = -1.0;
            self.network["downloading"] = json!(-1.0);
            self.toast = Some((
                "Opens Asima Updater with the downloaded file.".into(),
                "info".into(),
            ));
            return;
        }
        engines::download_network_async(self.tx.clone(), url.into(), file.into());
    }

    // ─────────────────────────────────────────────────────────────── UI confirm handling

    pub fn ask(
        &mut self,
        action: ConfirmAction,
        title: &str,
        text: &str,
        confirm_text: &str,
        tone: &'static str,
    ) {
        self.confirm = Some(Confirm {
            title: title.into(),
            text: text.into(),
            confirm_text: confirm_text.into(),
            tone,
            action,
            secret: false,
            new_secret: false,
            new_secret_min: 8,
        });
        self.confirm_word.clear();
        self.confirm_secret.clear();
        self.confirm_new_secret.clear();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ask_with_secret(
        &mut self,
        action: ConfirmAction,
        title: &str,
        text: &str,
        confirm_text: &str,
        tone: &'static str,
        secret_label: &str,
        new_secret: bool,
        new_secret_min: usize,
        keyboard: bool,
    ) {
        self.ask(action, title, text, confirm_text, tone);
        if let Some(c) = &mut self.confirm {
            c.secret = true;
            c.new_secret = new_secret;
            c.new_secret_min = new_secret_min;
            let _ = secret_label;
        }
        if keyboard {
            self.confirm_keyboard = self.startup_keyboard.clone();
        }
    }

    pub fn confirm_yes(&mut self) {
        let Some(c) = self.confirm.clone() else {
            return;
        };
        // The confirmation word for reset.
        if matches!(c.action, ConfirmAction::ResetFactory)
            && self.confirm_word.trim().to_uppercase() != "RESET"
        {
            return;
        }
        if c.secret {
            if c.new_secret && self.confirm_new_secret.len() < c.new_secret_min {
                return;
            }
            if self.confirm_secret.is_empty() {
                return;
            }
        }
        self.confirm = None;
        let secret = std::mem::take(&mut self.confirm_secret);
        let new_secret = std::mem::take(&mut self.confirm_new_secret);
        let keyboard = self.confirm_keyboard.clone();
        self.confirm_word.clear();
        match c.action {
            ConfirmAction::FingerprintRemoveAll => self.finger_remove_all(),
            ConfirmAction::FaceRemoveAll => self.face_remove_all(),
            ConfirmAction::ShieldZone(zone) => {
                // networkZone is applied to the chosen network; other-zone fallback otherwise
                if let Some(uuid) = self.pwd_inputs.get("shield-uuid").cloned() {
                    if !uuid.is_empty() {
                        let v = format!("{uuid} {zone}");
                        self.set_shield("networkZone", &v);
                        return;
                    }
                }
                self.set_shield("zone", &zone);
            }
            ConfirmAction::DeleteSnapshot(id) => self.delete_snapshot(&id),
            ConfirmAction::CleanUpSnapshots => self.clean_up_snapshots(),
            ConfirmAction::ClearCrashes => self.clear_crashes(),
            ConfirmAction::RevertChange(path) => self.revert_change(&path),
            ConfirmAction::ResetSettings => self.reset_settings(),
            ConfirmAction::ResetFactory => self.factory_reset(),
            ConfirmAction::RemoveTpm => self.remove_tpm(),
            ConfirmAction::EnrollTpm => self.enroll_tpm(&secret),
            ConfirmAction::EnrollTpmPin => self.enroll_tpm_pin(&secret, &new_secret),
            ConfirmAction::ChangePassphrase => {
                self.change_passphrase(&secret, &new_secret, &keyboard)
            }
            ConfirmAction::NewRecoveryKey => self.new_recovery_key(&secret),
            ConfirmAction::KeepGpu(address) => {
                let slot = address.split('.').next().unwrap_or("").to_string();
                self.keep_gpu(&address, &slot);
            }
            ConfirmAction::MakeRescueStick(device) => self.make_rescue_stick(&device),
            ConfirmAction::RetireKeys(ids) => self.retire_keys(ids),
            ConfirmAction::OwnKeysPrepare => self.prepare_own_keys(),
            ConfirmAction::OwnKeysEnroll(drop) => self.enroll_own_keys(drop),
            ConfirmAction::RestartFirmware => self.restart_to_firmware(),
            ConfirmAction::RestartNow => self.restart_now(),
            ConfirmAction::TryVersionAgain(v) => self.make_version_current(&v),
            ConfirmAction::MakeVersionCurrent(v) => self.make_version_current(&v),
            ConfirmAction::PrepareReset => {
                let fresh = json!({
                    "passphrase": new_secret,
                    "current": secret,
                    "keyboard": keyboard,
                });
                self.prepare_factory_reset(fresh);
            }
        }
    }

    pub fn tx_clone(&self) -> Sender<Ev> {
        self.tx.clone()
    }

    pub fn on_page_entered(&mut self) {
        match self.page {
            Page::Health => {
                if !self.demo {
                    engines::request_health_extras(self.tx.clone());
                }
            }
            Page::Power => {
                if !self.demo {
                    engines::request_battery_history(self.tx.clone());
                }
            }
            Page::Display => {
                if !self.demo {
                    self.display.searching = true;
                    engines::refresh_monitors_async(self.tx.clone());
                }
            }
            Page::Hardware => {
                if !self.demo {
                    engines::request_extras(self.tx.clone());
                }
            }
            Page::Storage => self.refresh_host_storage(),
            Page::Ports => self.read_ports(),
            Page::Biometrics => {
                if !self.demo {
                    self.request_finger_refresh();
                    self.request_face_refresh();
                }
            }
            Page::Versions => {
                if !self.demo {
                    self.refresh_maint();
                }
            }
            Page::Changes if !self.demo => {
                engines::request_maint_changes(self.tx.clone());
            }
            _ => {}
        }
    }
}

fn demo_recovery_key() -> String {
    let alphabet = [
        'c', 'b', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'n', 'r', 't', 'u', 'v',
    ];
    let mut out = Vec::new();
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(7);
    let mut state = seed;
    for _ in 0..8 {
        let mut group = String::new();
        for _ in 0..8 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            group.push(alphabet[((state >> 33) as usize) % 16]);
        }
        out.push(group);
    }
    out.join("-")
}

fn parse_json_result(v: Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(&s).unwrap_or(Value::Null),
        other => other,
    }
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn value_u32(v: &Value) -> u32 {
    v.as_u64().unwrap_or(0) as u32
}

pub fn display_version_pub(v: &str) -> String {
    display_version(v)
}

fn display_version(v: &str) -> String {
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() == 4
        && parts.iter().all(|p| p.parse::<u32>().is_ok())
        && parts[0].parse::<u32>().unwrap_or(0) >= 2027
    {
        return format!("{}.{}.{}", parts[0], parts[1], parts[2]);
    }
    v.to_string()
}

fn sentence(s: &str) -> String {
    let mut out = s.to_string();
    if let Some(first) = out.chars().next() {
        out = first.to_uppercase().collect::<String>() + &out[first.len_utf8()..];
    }
    if !out.is_empty() && !out.ends_with('.') {
        out.push('.');
    }
    out
}

fn format_snapshot_when(when: &str) -> String {
    // "2026-11-17-0300" → local date + time if it parses
    let bytes = when.as_bytes();
    if bytes.len() < 15 {
        return when.to_string();
    }
    let y: i32 = when[0..4].parse().unwrap_or(0);
    let m: u32 = when[5..7].parse().unwrap_or(0);
    let d: u32 = when[8..10].parse().unwrap_or(0);
    let hh: u32 = when[11..13].parse().unwrap_or(0);
    let mm: u32 = when[13..15].parse().unwrap_or(0);
    if y == 0 || m == 0 || d == 0 {
        return when.to_string();
    }
    // UTC → local using libc mktime
    let days = days_from_civil(y as i64, m, d);
    let secs = days * 86400 + hh as i64 * 3600 + mm as i64 * 60;
    format_epoch(secs as f64)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m as i64 - 3 } else { m as i64 + 9 };
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn format_epoch(secs: f64) -> String {
    let t = secs as i64;
    if t <= 0 {
        return String::new();
    }
    unsafe {
        let tt = t as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&tt, &mut tm).is_null() {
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

fn change_from_json(v: Value) -> ChangeRow {
    ChangeRow {
        path: v["path"].as_str().unwrap_or("").to_string(),
        kind: v["kind"].as_str().unwrap_or("modified").to_string(),
        new_default: v["newDefault"].as_bool().unwrap_or(false),
        secret: v["secret"].as_bool().unwrap_or(false),
        diff: v["diff"].as_str().unwrap_or("").to_string(),
    }
}

fn demo_passthrough() -> engines::GpuInfoList {
    engines::GpuInfoList {
        iommu: true,
        kept: String::new(),
        gpus: vec![
            engines::GpuInfo {
                address: "0000:06:00.0".into(),
                slot: "0000:06:00".into(),
                name: "AMD Radeon 780M".into(),
                screen: true,
                driver: "amdgpu".into(),
                kept: false,
                ready: false,
                shared: Vec::new(),
            },
            engines::GpuInfo {
                address: "0000:01:00.0".into(),
                slot: "0000:01:00".into(),
                name: "NVIDIA GeForce RTX 4060".into(),
                screen: false,
                driver: "nvidia".into(),
                kept: false,
                ready: false,
                shared: Vec::new(),
            },
        ],
    }
}
