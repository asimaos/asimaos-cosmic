//! Asima OS Installer's state (D59, D87): the computer's facts (UEFI, Secure Boot, TPM, memory,
//! disks), the choices (whole disk, encryption, passphrase, keyboard), the install and repair
//! jobs driven through `asimaos-install` / `asimaos-repair --json`, and the demo states for
//! screenshots. Mirrors apps/asimaos-installer's installerengine.cpp / installerrepair.cpp.

use crate::keyboards::physical_keyboards;
use serde_json::Value;
use std::process::Stdio;

const MIN_DISK_BYTES: f64 = 48.0 * 1024.0 * 1024.0 * 1024.0;
pub const DEMO_KEY: &str =
    "fkcrtjbg-ndhvhjrl-bucdbhit-tirlukce-hkjgrdlg-kbtnbilh-djvbrkfu-ihfcehcn";
pub const MIN_PASSPHRASE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Welcome,
    Disk,
    Encryption,
    Summary,
    Install,
    Done,
    RepairDisk,
    RepairChoice,
    RepairRun,
}

impl Page {
    #[allow(dead_code)]
    pub fn key(&self) -> &'static str {
        match self {
            Page::Welcome => "welcome",
            Page::Disk => "disk",
            Page::Encryption => "encryption",
            Page::Summary => "summary",
            Page::Install => "install",
            Page::Done => "done",
            Page::RepairDisk => "repair-disk",
            Page::RepairChoice => "repair-choice",
            Page::RepairRun => "repair-run",
        }
    }
    pub fn from_key(k: &str) -> Page {
        match k {
            "disk" => Page::Disk,
            "encryption" => Page::Encryption,
            "summary" => Page::Summary,
            "install" => Page::Install,
            "done" => Page::Done,
            "repair-disk" => Page::RepairDisk,
            "repair-choice" => Page::RepairChoice,
            "repair-run" => Page::RepairRun,
            _ => Page::Welcome,
        }
    }
    pub fn repairing(&self) -> bool {
        matches!(
            self,
            Page::RepairDisk | Page::RepairChoice | Page::RepairRun
        )
    }
    /// The rail's steps: installing (5) or repairing (3).
    pub fn step_index(&self) -> usize {
        if self.repairing() {
            match self {
                Page::RepairDisk => 0,
                Page::RepairChoice => 1,
                _ => 2,
            }
        } else if *self == Page::Done {
            4
        } else {
            match self {
                Page::Welcome => 0,
                Page::Disk => 1,
                Page::Encryption => 2,
                Page::Summary => 3,
                _ => 4,
            }
        }
    }
    #[allow(dead_code)]
    pub fn next(&self) -> Page {
        match self {
            Page::Welcome => Page::Disk,
            Page::Disk => Page::Encryption,
            Page::Encryption => Page::Summary,
            Page::Summary => Page::Install,
            other => *other,
        }
    }
    pub fn back(&self) -> Page {
        match self {
            Page::Disk => Page::Welcome,
            Page::Encryption => Page::Disk,
            Page::Summary => Page::Encryption,
            Page::Install => Page::Summary,
            Page::RepairChoice => Page::RepairDisk,
            other => *other,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Disk {
    pub path: String,
    pub model: String,
    pub size: f64,
    #[allow(dead_code)]
    pub transport: String,
    pub transport_label: String,
    pub serial: String,
    pub contents: String,
    pub usable: bool,
    pub label: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct Requirement {
    #[allow(dead_code)]
    pub icon: &'static str,
    pub title: String,
    pub value: String,
    pub tone: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub id: String,
    pub title: String,
    pub detail: String,
    /// pending | active | done | failed
    pub state: String,
}

#[derive(Debug, Clone, Default)]
pub struct Install {
    /// idle | running | done | error
    pub state: String,
    pub progress: f64,
    pub detail: String,
    pub steps: Vec<Step>,
    pub recovery_key: String,
    pub error: String,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default)]
pub struct System {
    #[allow(dead_code)]
    pub version: String,
    pub uefi: bool,
    pub secure_boot: bool,
    pub tpm: bool,
    pub memory: f64,
    pub has_battery: bool,
    pub on_battery: bool,
    #[allow(dead_code)]
    pub gpu: String,
    #[allow(dead_code)]
    pub threads: usize,
    #[allow(dead_code)]
    pub device_type: String,
}

#[derive(Debug, Clone, Default)]
pub struct Probe {
    pub versions: Vec<String>,
    pub stick: String,
    pub settings: String,
    pub snapshot: String,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RepairDisk {
    pub path: String,
    pub size: String,
    pub model: String,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Repair {
    /// "" | disks | probe | run
    pub phase: String,
    /// "" | working | ok | error
    pub state: String,
    pub disks: Vec<RepairDisk>,
    pub stick: String,
    pub probe: Option<Probe>,
    pub message: String,
    pub steps: Vec<Step>,
    pub log: Vec<String>,
    pub disk: String,
    pub install_stick: bool,
    pub restore_account: bool,
    pub version: String,
}

#[derive(Debug, Clone)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub confirm_text: String,
    pub required_word: String,
    pub tone: &'static str,
    /// "install" | "repair"
    pub action: &'static str,
}

pub struct App {
    pub demo: bool,
    pub dry_run: bool,
    pub dark: bool,
    pub page: Page,
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: std::time::Instant,
    pub system: System,
    pub disks: Vec<Disk>,
    pub default_disk: String,
    pub keyboards: Vec<(String, String)>,
    pub disk: String,
    pub encrypt: bool,
    pub passphrase: String,
    pub passphrase_repeat: String,
    pub keyboard: String,
    pub install: Install,
    pub install_encrypted: bool,
    pub repair: Repair,
    pub repair_disk: String,
    pub repair_passphrase: String,
    pub repair_install_stick: bool,
    pub repair_restore_account: bool,
    pub confirm: Option<Confirm>,
    pub confirm_word: String,
    pub toast: Option<(String, String)>,
    pub saved_key: bool,
    pub tip: usize,
    pub tick_timer: std::time::Instant,
    pub demo_progress: f64,
    pub demo_repair_timer: std::time::Instant,
    pub done_scheduled: bool,
    pub autotest_target: String,
    #[allow(dead_code)]
    pub quit: bool,
}

fn read_trimmed(path: &str) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn display_version(v: &str) -> String {
    let p: Vec<&str> = v.split('.').collect();
    if p.len() == 4
        && p.iter().all(|x| x.parse::<u32>().is_ok())
        && p[0].parse::<u32>().unwrap_or(0) >= 2027
    {
        return format!("{}.{}.{}", p[0], p[1], p[2]);
    }
    v.to_string()
}

pub fn display_version_of(v: &str) -> String {
    display_version(v)
}

fn run_command(program: &str, args: &[&str]) -> String {
    std::process::Command::new(program)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn memory_text(bytes: f64) -> String {
    format!("{} GB", (bytes / (1024.0 * 1024.0 * 1024.0)).round() as i64)
}

fn gpu_name(vendor: &str, device: &str) -> String {
    let v = vendor.trim_start_matches("0x").to_lowercase();
    let d = device.trim_start_matches("0x").to_lowercase();
    let short = match v.as_str() {
        "10de" => "NVIDIA",
        "1002" => "AMD",
        "8086" => "Intel",
        _ => "",
    };
    if let Ok(text) = std::fs::read_to_string("/usr/share/hwdata/pci.ids") {
        let mut in_vendor = false;
        for line in text.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            if !line.starts_with('\t') {
                if in_vendor {
                    break;
                }
                in_vendor = line.starts_with(&v);
                continue;
            }
            if in_vendor
                && line.len() > 6
                && !line[1..].starts_with('\t')
                && line[1..5].eq_ignore_ascii_case(&d)
            {
                let mut name = line[5..].trim().to_string();
                if let (Some(a), Some(b)) = (name.find('['), name.rfind(']')) {
                    if b > a {
                        name = name[a + 1..b].to_string();
                    }
                }
                return if short.is_empty() {
                    name
                } else {
                    format!("{short} {name}")
                };
            }
        }
    }
    if short.is_empty() {
        String::new()
    } else {
        format!("{short} graphics")
    }
}

fn device_type() -> String {
    let chassis = read_trimmed("/sys/class/dmi/id/chassis_type")
        .parse::<u32>()
        .unwrap_or(0);
    match chassis {
        8..=10 | 14 => "laptop",
        30..=32 => "tablet",
        _ => "desktop",
    }
    .to_string()
}

fn load_system_info() -> System {
    let mut version = read_trimmed("/run/initramfs/live/asimaos/VERSION");
    if version.is_empty() {
        if let Ok(src) = std::env::var("ASIMAOS_INSTALL_SOURCE") {
            version = read_trimmed(&format!("{src}/VERSION"));
        }
    }
    if version.is_empty() {
        version = "unknown version".into();
    }
    let secure_boot =
        std::fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c")
            .map(|b| b.last() == Some(&1))
            .unwrap_or(false);
    let tpm = read_trimmed("/sys/class/tpm/tpm0/tpm_version_major") == "2";
    let mut memory = 0.0;
    for line in std::fs::read_to_string("/proc/meminfo")
        .unwrap_or_default()
        .lines()
    {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            if let Some(kb) = rest.split_whitespace().next() {
                memory = kb.parse::<f64>().unwrap_or(0.0) * 1024.0;
            }
        }
    }
    let mut has_battery = false;
    let mut on_battery = false;
    if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
        for e in entries.flatten() {
            let p = e.path();
            if read_trimmed(&p.join("type").to_string_lossy()) != "Battery" {
                continue;
            }
            has_battery = true;
            on_battery |= read_trimmed(&p.join("status").to_string_lossy()) == "Discharging";
        }
    }
    let mut gpus: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        let mut cards: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        cards.sort();
        for card in cards {
            let name = card
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !(name.starts_with("card")
                && name[4..].chars().all(|c| c.is_ascii_digit())
                && !name[4..].is_empty())
            {
                continue;
            }
            let vendor = read_trimmed(&card.join("device/vendor").to_string_lossy());
            let device = read_trimmed(&card.join("device/device").to_string_lossy());
            if vendor.is_empty() {
                continue;
            }
            let n = gpu_name(&vendor, &device);
            if !n.is_empty() && !gpus.contains(&n) {
                gpus.push(n);
            }
        }
    }
    System {
        version,
        uefi: std::path::Path::new("/sys/firmware/efi").exists(),
        secure_boot,
        tpm,
        memory,
        has_battery,
        on_battery,
        gpu: gpus.first().cloned().unwrap_or_default(),
        threads: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        device_type: device_type(),
    }
}

fn demo_system() -> System {
    System {
        version: "2026.11.15.1".into(),
        uefi: true,
        secure_boot: true,
        tpm: true,
        memory: 34_359_738_368.0,
        has_battery: true,
        on_battery: false,
        gpu: "NVIDIA GeForce RTX 4060".into(),
        threads: 16,
        device_type: "laptop".into(),
    }
}

fn demo_disks() -> Vec<Disk> {
    vec![
        Disk {
            path: "/dev/nvme0n1".into(),
            model: "Samsung SSD 990 PRO 1TB".into(),
            size: 1_000_204_886_016.0,
            transport: "nvme".into(),
            transport_label: "NVMe SSD".into(),
            serial: "S6Z2NJ0W817K2Q".into(),
            contents: "Windows · 4 partitions".into(),
            usable: true,
            label: String::new(),
            reason: String::new(),
        },
        Disk {
            path: "/dev/sda".into(),
            model: "WD Blue SA510 2TB".into(),
            size: 2_000_398_934_016.0,
            transport: "sata".into(),
            transport_label: "SATA SSD".into(),
            serial: "23045L801234".into(),
            contents: "Empty".into(),
            usable: true,
            label: String::new(),
            reason: String::new(),
        },
        Disk {
            path: "/dev/sdb".into(),
            model: "SanDisk Ultra Fit".into(),
            size: 32_015_679_488.0,
            transport: "usb".into(),
            transport_label: "USB".into(),
            serial: "4C530001190805".into(),
            contents: "Asima OS installer".into(),
            usable: false,
            label: "Live USB".into(),
            reason: "Asima OS is running from this USB stick.".into(),
        },
    ]
}

fn num(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0.0)
}

fn strv(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn inspect_disk(d: &Value, live_source: &str) -> (Vec<String>, bool, bool) {
    let mut mounted = false;
    let mut live = strv(&d["path"]) == live_source;
    let mut kinds: Vec<String> = Vec::new();
    let mut inspect = |o: &Value| {
        if let Some(mps) = o["mountpoints"].as_array() {
            mounted |= mps.iter().any(|m| !m.is_null());
        }
        let fs = strv(&o["fstype"]);
        let label = strv(&o["label"]);
        let partlabel = strv(&o["partlabel"]);
        if strv(&o["path"]) == live_source || label == "ASIMAOS_LIVE" {
            live = true;
        }
        let kind = if partlabel == "crypt_pool" {
            Some("Asima OS")
        } else if fs == "ntfs" || partlabel.contains("Microsoft") {
            Some("Windows")
        } else if fs == "crypto_LUKS" {
            Some("Encrypted data")
        } else if fs == "iso9660" {
            Some("Installer or disc image")
        } else if ["ext4", "btrfs", "xfs", "f2fs"].contains(&fs.as_str()) {
            Some("Linux")
        } else {
            None
        };
        if let Some(k) = kind {
            if !kinds.iter().any(|x| x == k) {
                kinds.push(k.to_string());
            }
        }
    };
    inspect(d);
    let children = d["children"].as_array().cloned().unwrap_or_default();
    for c in &children {
        inspect(c);
    }
    (kinds, mounted, live)
}

/// One engine run: the program and its arguments, and what goes on stdin (the secret).
#[derive(Debug, Clone)]
pub struct EngineCmd {
    pub program: String,
    pub args: Vec<String>,
    pub stdin: String,
}

/// Without root (when allowed), pkexec runs the tool; `args` never includes the tool itself.
fn wrap_engine(tool: &str, args: Vec<String>, stdin: String, allow_pkexec: bool) -> EngineCmd {
    if allow_pkexec && unsafe { libc::geteuid() } != 0 {
        let mut a = vec![tool.to_string()];
        a.extend(args);
        EngineCmd {
            program: "pkexec".into(),
            args: a,
            stdin,
        }
    } else {
        EngineCmd {
            program: tool.to_string(),
            args,
            stdin,
        }
    }
}

impl App {
    pub fn new(
        demo: bool,
        dry_run: bool,
        page: &str,
        state: &str,
        width: u32,
        height: u32,
    ) -> Self {
        let _ = (width, height);
        let demo_state = if demo {
            state.to_string()
        } else {
            String::new()
        };
        let mut app = Self {
            demo,
            dry_run,
            dark: false,
            page: Page::from_key(page),
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: std::time::Instant::now(),
            system: if demo {
                demo_system()
            } else {
                load_system_info()
            },
            disks: Vec::new(),
            default_disk: String::new(),
            keyboards: physical_keyboards(),
            disk: String::new(),
            encrypt: true,
            passphrase: String::new(),
            passphrase_repeat: String::new(),
            keyboard: "us".into(),
            install: Install::default(),
            install_encrypted: true,
            repair: Repair::default(),
            repair_disk: String::new(),
            repair_passphrase: String::new(),
            repair_install_stick: false,
            repair_restore_account: false,
            confirm: None,
            confirm_word: String::new(),
            toast: None,
            saved_key: false,
            tip: 0,
            tick_timer: std::time::Instant::now(),
            demo_progress: 0.0,
            demo_repair_timer: std::time::Instant::now(),
            done_scheduled: false,
            autotest_target: String::new(),
            quit: false,
        };
        if demo {
            app.disks = demo_disks();
            app.default_disk = "/dev/nvme0n1".into();
        } else {
            app.refresh_disks_inner();
        }
        app.reset_install(true);
        app.disk = app.default_disk.clone();
        if app.demo && demo_state.starts_with("repair-") {
            app.repair_disk = "/dev/nvme0n1".into();
            app.repair_install_stick = true;
        }
        if app.demo && demo_state.contains("filled") {
            app.passphrase = "Blue-Lantern-42".into();
            app.passphrase_repeat = "Blue-Lantern-42".into();
        }
        if app.demo && demo_state.contains("plain") {
            app.encrypt = false;
        }
        if app.demo && !demo_state.is_empty() {
            app.set_demo_state(&demo_state);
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

    pub fn disk_info(&self, path: &str) -> Disk {
        self.disks
            .iter()
            .find(|d| d.path == path)
            .cloned()
            .unwrap_or_default()
    }

    pub fn chosen_disk(&self) -> Disk {
        self.disk_info(&self.disk)
    }

    pub fn keyboard_title(&self, id: &str) -> String {
        self.keyboards
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn encryption_ready(&self) -> bool {
        !self.encrypt
            || (self.passphrase.chars().count() >= MIN_PASSPHRASE
                && self.passphrase == self.passphrase_repeat)
    }

    /// 0–4: length plus variety (EncryptionPage.qml's strength()).
    pub fn password_strength(p: &str) -> usize {
        if p.chars().count() < MIN_PASSPHRASE {
            return 0;
        }
        let len = p.chars().count();
        let mut s = 1;
        if len >= 12 {
            s += 1;
        }
        if len >= 16 {
            s += 1;
        }
        let mut classes = 0;
        if p.chars().any(|c| c.is_ascii_lowercase()) {
            classes += 1;
        }
        if p.chars().any(|c| c.is_ascii_uppercase()) {
            classes += 1;
        }
        if p.chars().any(|c| c.is_ascii_digit()) {
            classes += 1;
        }
        if p.chars().any(|c| !c.is_ascii_alphanumeric()) {
            classes += 1;
        }
        if classes >= 3 {
            s += 1;
        }
        s.min(4)
    }

    pub fn strength_word(score: usize) -> (&'static str, &'static str) {
        match score {
            0 => ("Too short", "error"),
            1 => ("Weak", "error"),
            2 => ("Okay", "warn"),
            3 => ("Strong", "ok"),
            _ => ("Very strong", "ok"),
        }
    }

    /// The live session types with this keyboard now (D59): Plasma's or COSMIC's own setting.
    pub fn set_typing_layout(&self, keyboard: &str) {
        if self.demo {
            return;
        }
        let valid = {
            let re_ok = |s: &str, min: usize, max: usize, extra: &[char]| {
                s.len() >= min
                    && s.len() <= max
                    && s.chars().all(|c| {
                        c.is_ascii_alphanumeric() || c == '_' || c == '-' || extra.contains(&c)
                    })
            };
            match keyboard.split_once(':') {
                Some((l, v)) => re_ok(l, 2, 16, &[]) && re_ok(v, 1, 40, &[]),
                None => re_ok(keyboard, 2, 16, &[]),
            }
        };
        if !valid {
            return;
        }
        let (layout, variant) = keyboard.split_once(':').unwrap_or((keyboard, ""));
        let desktop = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_lowercase();
        if desktop.contains("kde") || desktop.contains("plasma") {
            for (key, value) in [
                ("LayoutList", layout),
                ("VariantList", variant),
                ("Use", "true"),
            ] {
                let _ = std::process::Command::new("kwriteconfig6")
                    .args(["--file", "kxkbrc", "--group", "Layout", "--key", key, value])
                    .status();
            }
            let _ = std::process::Command::new("qdbus6")
                .args(["/Layouts", "org.kde.keyboard", "reloadConfig"])
                .status();
        } else if desktop.contains("cosmic") {
            let base = std::env::var("XDG_CONFIG_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|_| {
                    std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
                        .join(".config")
                });
            let path = base.join("cosmic/com.system76.CosmicComp/v1/xkb_config");
            let mut ron = std::fs::read_to_string(&path).unwrap_or_default();
            let replace_key = |text: &str, key: &str, value: &str| -> String {
                let mut out = String::new();
                let mut replaced = false;
                for part in text.split(',') {
                    if part.trim_start().starts_with(&format!("{key}:")) {
                        out.push_str(&format!("{key}: \"{value}\""));
                        replaced = true;
                    } else {
                        out.push_str(part);
                    }
                    out.push(',');
                }
                if replaced {
                    out.pop();
                    out
                } else {
                    text.to_string()
                }
            };
            if ron.contains("layout:") && ron.contains("variant:") {
                ron = replace_key(&ron, "layout", layout);
                ron = replace_key(&ron, "variant", variant);
            } else {
                ron = format!(
                    "(\n    rules: \"\",\n    model: \"pc104\",\n    layout: \"{layout}\",\n    variant: \"{variant}\",\n    options: None,\n    repeat_delay: 600,\n    repeat_rate: 25,\n)"
                );
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, ron);
        }
    }

    pub fn requirements(&self) -> Vec<Requirement> {
        let s = &self.system;
        let usable = self.disks.iter().filter(|d| d.usable).count();
        let mut out = vec![
            Requirement {
                icon: "computer",
                title: "Starts in UEFI mode".into(),
                value: if s.uefi {
                    "UEFI".into()
                } else {
                    "Legacy BIOS".into()
                },
                tone: if s.uefi { "ok" } else { "error" },
                detail: if s.uefi {
                    "Required by Asima OS".into()
                } else {
                    "Turn off legacy (CSM) mode in the firmware settings, then start again.".into()
                },
            },
            Requirement {
                icon: "view-certificate",
                title: "Secure Boot".into(),
                value: if s.secure_boot {
                    "On".into()
                } else {
                    "Off".into()
                },
                tone: if s.secure_boot { "ok" } else { "info" },
                detail: if s.secure_boot {
                    "Only signed boot files can start this computer".into()
                } else {
                    "Works without it; you can turn it on later".into()
                },
            },
            Requirement {
                icon: "object-locked",
                title: "Security chip (TPM 2.0)".into(),
                value: if s.tpm {
                    "Found".into()
                } else {
                    "Not found".into()
                },
                tone: if s.tpm { "ok" } else { "info" },
                detail: if s.tpm {
                    "Can unlock your disk automatically".into()
                } else {
                    "You'll type your disk passphrase at every start".into()
                },
            },
            Requirement {
                icon: "speedometer",
                title: "Memory".into(),
                value: memory_text(s.memory),
                tone: if s.memory >= 3.8 * 1024.0 * 1024.0 * 1024.0 {
                    "ok"
                } else {
                    "warn"
                },
                detail: "4 GB or more recommended".into(),
            },
            Requirement {
                icon: "drive-harddisk",
                title: "A disk for Asima OS".into(),
                value: if usable > 0 {
                    if usable == 1 {
                        "1 suitable".into()
                    } else {
                        format!("{usable} suitable")
                    }
                } else {
                    "None".into()
                },
                tone: if usable > 0 { "ok" } else { "error" },
                detail: if usable > 0 {
                    "48 GB or more, not in use".into()
                } else {
                    "Connect a disk with at least 48 GB".into()
                },
            },
        ];
        if s.has_battery {
            out.push(Requirement {
                icon: "battery-100",
                title: "Power".into(),
                value: if s.on_battery {
                    "On battery".into()
                } else {
                    "Plugged in".into()
                },
                tone: if s.on_battery { "warn" } else { "ok" },
                detail: if s.on_battery {
                    "Plug in the charger before you start".into()
                } else {
                    "Keep it plugged in until the end".into()
                },
            });
        }
        out
    }

    pub fn welcome_can_continue(&self) -> bool {
        !self.requirements().iter().any(|r| r.tone == "error")
    }

    pub fn refresh_disks(&mut self) {
        if self.demo {
            self.toast = Some(("Disks refreshed.".into(), "ok".into()));
            return;
        }
        self.refresh_disks_inner();
        if self.default_disk.is_empty() {
            if let Some(d) = self.disks.iter().find(|d| d.usable) {
                self.default_disk = d.path.clone();
                if self.disk.is_empty() {
                    self.disk = d.path.clone();
                }
            }
        }
    }

    fn refresh_disks_inner(&mut self) {
        let live_source = run_command("findmnt", &["-no", "SOURCE", "/run/initramfs/live"]);
        let json = run_command(
            "lsblk",
            &[
                "-J",
                "-b",
                "-o",
                "NAME,PATH,TYPE,SIZE,MODEL,SERIAL,TRAN,RO,MOUNTPOINTS,FSTYPE,LABEL,PARTLABEL",
            ],
        );
        let root: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
        let mut disks = Vec::new();
        for d in root["blockdevices"].as_array().into_iter().flatten() {
            if strv(&d["type"]) != "disk" {
                continue;
            }
            let path = strv(&d["path"]);
            let name = strv(&d["name"]);
            let tran = strv(&d["tran"]);
            let size = num(&d["size"]);
            let (kinds, mounted, live) = inspect_disk(d, &live_source);
            let children = d["children"].as_array().cloned().unwrap_or_default();
            let mut contents = kinds.join(" · ");
            if !children.is_empty() {
                if !contents.is_empty() {
                    contents.push_str(" · ");
                }
                let n = children.len();
                contents.push_str(&if n == 1 {
                    format!("{n} partition")
                } else {
                    format!("{n} partitions")
                });
            }
            if contents.is_empty() {
                contents = "Empty".into();
            }
            let transport_label = match tran.as_str() {
                "nvme" => "NVMe SSD",
                "sata" => "SATA",
                "usb" => "USB",
                "mmc" => "SD / eMMC",
                _ if name.starts_with("vd") => "Virtual disk",
                _ => "",
            };
            let mut model = strv(&d["model"]).trim().to_string();
            if model.is_empty() {
                model = if name.starts_with("vd") {
                    "Virtual disk".into()
                } else {
                    format!("Disk {name}")
                };
            }
            let read_only = d["ro"]
                .as_bool()
                .unwrap_or_else(|| d["ro"].as_u64().unwrap_or(0) != 0);
            let (label, reason) = if live {
                (
                    "Live USB".to_string(),
                    "Asima OS is running from this USB stick.".to_string(),
                )
            } else if read_only {
                (
                    "Read-only".to_string(),
                    "This disk can't be written to.".to_string(),
                )
            } else if mounted {
                (
                    "In use".to_string(),
                    "Something on this disk is open. Close it, then refresh.".to_string(),
                )
            } else if size < MIN_DISK_BYTES {
                (
                    "Too small".to_string(),
                    "Asima OS needs at least 48 GB.".to_string(),
                )
            } else {
                (String::new(), String::new())
            };
            disks.push(Disk {
                path,
                model,
                size,
                transport: tran,
                transport_label: transport_label.into(),
                serial: strv(&d["serial"]).trim().to_string(),
                contents,
                usable: label.is_empty(),
                label,
                reason,
            });
        }
        self.disks = disks;
    }

    pub fn serial_tail(&self) -> String {
        let serial = &self.chosen_disk().serial;
        let chars: Vec<char> = serial.chars().collect();
        if chars.len() >= 4 {
            chars[chars.len() - 4..].iter().collect()
        } else {
            "ERASE".into()
        }
    }

    pub fn reset_install(&mut self, encrypt: bool) {
        self.install_encrypted = encrypt;
        self.done_scheduled = false;
        let mut steps = vec![
            ("check", "Check the disk"),
            ("prepare", "Prepare Asima OS and your account"),
            (
                "write",
                if encrypt {
                    "Partition, encrypt and copy Asima OS"
                } else {
                    "Partition and copy Asima OS"
                },
            ),
            ("recovery", "Create your recovery key"),
            ("finish", "Finish"),
        ];
        steps.retain(|(id, _)| encrypt || *id != "recovery");
        self.install = Install {
            state: "idle".into(),
            progress: 0.0,
            detail: String::new(),
            steps: steps
                .into_iter()
                .map(|(id, title)| Step {
                    id: id.into(),
                    title: title.into(),
                    detail: String::new(),
                    state: "pending".into(),
                })
                .collect(),
            recovery_key: String::new(),
            error: String::new(),
            dry_run: self.dry_run,
        };
    }

    pub fn set_step(&mut self, id: &str, state: &str) {
        for s in &mut self.install.steps {
            if s.id == id {
                s.state = state.to_string();
                if state == "done" && id != "write" {
                    s.detail.clear();
                }
            }
        }
    }

    pub fn fail_install(&mut self, message: &str) {
        for s in &mut self.install.steps {
            if s.state == "active" {
                s.state = "failed".into();
            }
        }
        self.install.state = "error".into();
        self.install.error = message.to_string();
    }

    pub fn begin_install(&mut self, encrypt: bool) {
        self.reset_install(encrypt);
        self.install.state = "running".into();
        if self.demo {
            self.demo_progress = 0.0;
        }
    }

    /// Handles one line of the install engine's JSON events; returns true when the install just
    /// became "done" (to schedule the Done page).
    pub fn install_event(&mut self, line: &str) -> bool {
        let Ok(e) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        match strv(&e["event"]).as_str() {
            "step" => {
                let id = strv(&e["id"]);
                let state = strv(&e["state"]);
                self.set_step(&id, &state);
            }
            "progress" => {
                self.install.progress = num(&e["value"]);
                let detail = strv(&e["detail"]);
                if !detail.is_empty() {
                    self.install.detail = detail.clone();
                    for s in &mut self.install.steps {
                        if s.state == "active" {
                            s.detail = detail.clone();
                        }
                    }
                }
            }
            "recovery-key" => {
                self.install.recovery_key = strv(&e["key"]);
            }
            "log" => {}
            "error" => {
                let message = strv(&e["message"]);
                self.fail_install(&message);
            }
            "done" => {
                let was_done = self.install.state == "done";
                self.install.state = "done".into();
                self.install.progress = 1.0;
                return !was_done;
            }
            _ => {}
        }
        false
    }

    pub fn install_exit(&mut self, code: i32) {
        if self.install.state == "running" {
            let msg = if code == 126 {
                "Permission to install was not given.".to_string()
            } else {
                format!("The installer stopped unexpectedly (code {code}).")
            };
            self.fail_install(&msg);
        }
    }

    pub fn demo_tick(&mut self, progress: f64) -> bool {
        self.demo_progress = progress.min(1.0);
        let p = self.demo_progress;
        let st = |from: f64, to: f64| -> &'static str {
            if p >= to {
                "done"
            } else if p >= from {
                "active"
            } else {
                "pending"
            }
        };
        self.set_step("check", st(0.0, 0.03));
        self.set_step("prepare", st(0.03, 0.08));
        self.set_step("write", st(0.08, 0.90));
        if self.install_encrypted {
            self.set_step("recovery", st(0.90, 0.97));
        }
        self.set_step(
            "finish",
            st(if self.install_encrypted { 0.97 } else { 0.90 }, 1.0),
        );
        if (0.08..0.90).contains(&p) {
            let written = ((p - 0.08) / 0.82).clamp(0.0, 1.0) * 5.0;
            let detail = format!("Copying Asima OS · {written:.1} of 5.0 GB");
            self.install.detail = detail.clone();
            for s in &mut self.install.steps {
                if s.id == "write" {
                    s.detail = detail.clone();
                }
            }
        }
        if p >= 0.95 && self.install_encrypted {
            self.install.recovery_key = DEMO_KEY.into();
        }
        self.install.progress = p;
        if p >= 1.0 {
            let was_done = self.install.state == "done";
            self.install.state = "done".into();
            return !was_done;
        }
        false
    }

    pub fn set_demo_state(&mut self, full_state: &str) {
        let plain = full_state.contains("plain");
        let state = full_state.split('-').next().unwrap_or("");
        match state {
            "installing" | "done" => {
                self.encrypt = !plain;
                self.begin_install(!plain);
                let p = if state == "done" { 0.999 } else { 0.57 };
                self.demo_tick(p);
            }
            "error" => {
                self.reset_install(true);
                self.install.state = "running".into();
                self.set_step("check", "done");
                self.set_step("prepare", "done");
                self.set_step("write", "active");
                self.install.progress = 0.41;
                self.fail_install("Writing the disk failed: the disk reported a read/write error. Your other disks were not touched.");
            }
            "repair" => {
                let what = full_state.split_once('-').map(|(_, w)| w).unwrap_or("");
                self.demo_repair_state(what);
            }
            _ => {}
        }
    }

    // ─────────────────────────────────────────────────────────────── repair

    pub fn repair_tool() -> Option<String> {
        let candidates = [
            std::env::var("ASIMAOS_REPAIR_ENGINE").ok(),
            Some("/run/initramfs/live/asimaos/asimaos-repair".to_string()),
            std::env::current_exe().ok().and_then(|p| {
                p.parent()
                    .map(|d| d.join("asimaos-repair").to_string_lossy().into_owned())
            }),
        ];
        candidates
            .into_iter()
            .flatten()
            .find(|c| !c.is_empty() && is_executable(c))
    }

    pub fn install_engine() -> Option<String> {
        let candidates = [
            std::env::var("ASIMAOS_INSTALL_ENGINE").ok(),
            Some("/run/initramfs/live/asimaos/asimaos-install".to_string()),
            std::env::current_exe().ok().and_then(|p| {
                p.parent()
                    .map(|d| d.join("asimaos-install").to_string_lossy().into_owned())
            }),
        ];
        candidates
            .into_iter()
            .flatten()
            .find(|c| !c.is_empty() && is_executable(c))
    }

    /// The install command to run: the engine with the chosen disk, encryption and keyboard; the
    /// passphrase goes on stdin (never on the command line). `pkexec` when not root and not a dry run.
    pub fn install_command(&self) -> Result<EngineCmd, String> {
        let engine = Self::install_engine().ok_or_else(|| {
            "The installer engine (asimaos-install) was not found. Start the installer from the Asima OS USB stick."
                .to_string()
        })?;
        let encrypt = self.install_encrypted;
        let mut args: Vec<String> = vec![
            self.disk.clone(),
            "--yes".into(),
            "--json".into(),
            "--encrypt".into(),
            if encrypt { "yes".into() } else { "no".into() },
            "--keymap".into(),
            if self.keyboard.is_empty() {
                "us".into()
            } else {
                self.keyboard.clone()
            },
        ];
        if encrypt {
            args.push("--passphrase-stdin".into());
        }
        if let Ok(source) = std::env::var("ASIMAOS_INSTALL_SOURCE") {
            if !source.is_empty() {
                args.push("--source".into());
                args.push(source);
            }
        }
        if self.dry_run {
            args.push("--dry-run".into());
        }
        let stdin = if encrypt {
            format!("{}\n", self.passphrase)
        } else {
            String::new()
        };
        Ok(wrap_engine(&engine, args, stdin, !self.dry_run))
    }

    /// Starts finding disks with Asima OS (D55): resets the state and returns the repair tool
    /// command to run (None when demo or the tool is missing; missing tool sets the error).
    pub fn find_repair_disks(&mut self) -> Option<EngineCmd> {
        self.repair.phase = "disks".into();
        self.repair.state = "working".into();
        self.repair.disks.clear();
        self.repair.message.clear();
        if self.demo {
            self.demo_repair("disks", "");
            return None;
        }
        let tool = match Self::repair_tool() {
            Some(t) => t,
            None => {
                self.repair_failed(
                    "Repairing works from the Asima OS USB stick: its repair tool was not found.",
                );
                return None;
            }
        };
        Some(wrap_engine(
            &tool,
            vec!["--json".into()],
            String::new(),
            true,
        ))
    }

    /// Opens the chosen disk to read what is on it (`--probe`; nothing changes).
    pub fn probe_repair(&mut self, disk: &str, passphrase: &str) -> Option<EngineCmd> {
        self.repair.phase = "probe".into();
        self.repair.state = "working".into();
        self.repair.disk = disk.into();
        self.repair.probe = None;
        self.repair.message.clear();
        if self.demo {
            self.demo_repair("probe", passphrase);
            return None;
        }
        let tool = match Self::repair_tool() {
            Some(t) => t,
            None => {
                self.repair_failed(
                    "Repairing works from the Asima OS USB stick: its repair tool was not found.",
                );
                return None;
            }
        };
        let mut args: Vec<String> = vec![
            disk.into(),
            "--probe".into(),
            "--yes".into(),
            "--json".into(),
        ];
        if !passphrase.is_empty() {
            args.push("--passphrase-stdin".into());
        }
        let stdin = if passphrase.is_empty() {
            String::new()
        } else {
            format!("{passphrase}\n")
        };
        Some(wrap_engine(&tool, args, stdin, true))
    }

    /// Runs the repair: the start-up is always put back; the stick's version and the settings and
    /// accounts from the snapshot are choices.
    pub fn start_repair(
        &mut self,
        disk: &str,
        passphrase: &str,
        stick: bool,
        account: bool,
    ) -> Option<EngineCmd> {
        let encrypted = self
            .repair
            .probe
            .as_ref()
            .map(|p| p.encrypted)
            .unwrap_or(false);
        self.repair.phase = "run".into();
        self.repair.state = "working".into();
        self.repair.steps = repair_steps(encrypted, stick, account, &self.repair.stick);
        self.repair.install_stick = stick;
        self.repair.restore_account = account;
        self.repair.message.clear();
        self.repair.log.clear();
        if self.demo {
            self.demo_repair("run", passphrase);
            return None;
        }
        let tool = match Self::repair_tool() {
            Some(t) => t,
            None => {
                self.repair_failed(
                    "Repairing works from the Asima OS USB stick: its repair tool was not found.",
                );
                return None;
            }
        };
        let mut args: Vec<String> = vec![disk.into(), "--yes".into(), "--json".into()];
        if encrypted {
            args.push("--passphrase-stdin".into());
        }
        if stick {
            args.push("--install-this-version".into());
        }
        if account {
            args.push("--restore-account".into());
        }
        let stdin = if encrypted && !passphrase.is_empty() {
            format!("{passphrase}\n")
        } else {
            String::new()
        };
        Some(wrap_engine(&tool, args, stdin, true))
    }

    pub fn repair_event(&mut self, line: &str) {
        let Ok(e) = serde_json::from_str::<Value>(line) else {
            return;
        };
        match strv(&e["event"]).as_str() {
            "disks" => {
                self.repair.disks = e["disks"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|d| RepairDisk {
                                path: strv(&d["path"]),
                                size: strv(&d["size"]),
                                model: strv(&d["model"]),
                                encrypted: d["encrypted"].as_bool().unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.repair.stick = strv(&e["stick"]);
                self.repair.state = "ok".into();
                if self.repair.disks.len() == 1 && self.repair_disk.is_empty() {
                    self.repair_disk = self.repair.disks[0].path.clone();
                }
            }
            "probe" => {
                self.repair.probe = Some(Probe {
                    versions: e["versions"]
                        .as_array()
                        .map(|a| a.iter().map(strv).collect())
                        .unwrap_or_default(),
                    stick: strv(&e["stick"]),
                    settings: strv(&e["settings"]),
                    snapshot: strv(&e["snapshot"]),
                    encrypted: e["encrypted"].as_bool().unwrap_or(false),
                });
                if !self.repair.stick.is_empty() {
                    // keep the stick from the probe too
                }
                self.repair.state = "ok".into();
            }
            "step" if self.repair.phase == "run" => {
                let id = strv(&e["id"]);
                let state = strv(&e["state"]);
                for s in &mut self.repair.steps {
                    if s.id == id {
                        s.state = state.clone();
                    }
                }
            }
            "log" => {
                let msg = strv(&e["message"]);
                self.repair.log.push(sentence(&msg));
            }
            "error" => {
                let msg = sentence(&strv(&e["message"]));
                self.repair_failed(&msg);
            }
            "done" => {
                self.repair.state = "ok".into();
                self.repair.version = strv(&e["version"]);
            }
            _ => {}
        }
    }

    pub fn repair_exit(&mut self, code: i32) {
        if self.repair.state != "working" {
            return;
        }
        if code == 0 && self.repair.phase != "run" {
            self.repair.state = "ok".into();
        } else {
            let msg = if code == 126 {
                "Permission to repair was not given.".to_string()
            } else {
                format!("The repair tool stopped unexpectedly (code {code}).")
            };
            self.repair_failed(&msg);
        }
    }

    pub fn repair_failed(&mut self, message: &str) {
        self.repair.state = "error".into();
        self.repair.message = message.to_string();
        for s in &mut self.repair.steps {
            if s.state == "active" {
                s.state = "failed".into();
            }
        }
    }

    fn demo_repair(&mut self, phase: &str, passphrase: &str) {
        let stick = if self.system.version.is_empty() {
            "2026.11.25.1".to_string()
        } else {
            self.system.version.clone()
        };
        match phase {
            "disks" => {
                self.repair.disks = vec![RepairDisk {
                    path: "/dev/nvme0n1".into(),
                    size: "953.9G".into(),
                    model: "Samsung SSD 980 PRO 1TB".into(),
                    encrypted: true,
                }];
                self.repair.stick = stick;
                self.repair.state = "ok".into();
            }
            "probe" => {
                if passphrase == "wrong" {
                    self.repair_failed(
                        "The pool could not be opened: wrong passphrase or recovery key.",
                    );
                    return;
                }
                self.repair.probe = Some(Probe {
                    versions: vec!["2026.11.22.1".into(), "2026.11.15.1".into()],
                    stick: stick.clone(),
                    settings: "2026.11.22.1".into(),
                    snapshot: "2026-11-24-0300".into(),
                    encrypted: true,
                });
                self.repair.stick = stick;
                self.repair.state = "ok".into();
            }
            _ => {
                self.demo_repair_timer = std::time::Instant::now();
            }
        }
    }

    fn demo_repair_step(&mut self) {
        if self.screenshot.is_some() {
            return;
        }
        if !(self.demo && self.repair.phase == "run" && self.repair.state == "working") {
            return;
        }
        if self.demo_repair_timer.elapsed() < std::time::Duration::from_millis(700) {
            return;
        }
        self.demo_repair_timer = std::time::Instant::now();
        for s in &mut self.repair.steps {
            if s.state == "active" {
                s.state = "done".into();
            }
        }
        let mut next_set = false;
        for s in &mut self.repair.steps {
            if s.state == "pending" {
                s.state = "active".into();
                next_set = true;
                break;
            }
        }
        if !next_set {
            for s in &mut self.repair.steps {
                s.state = "done".into();
            }
            self.repair.state = "ok".into();
            self.repair.version = if self.repair.install_stick {
                self.repair.stick.clone()
            } else {
                "2026.11.22.1".into()
            };
        }
    }

    pub fn demo_repair_state(&mut self, what: &str) {
        self.demo_repair("disks", "");
        self.repair.phase = "disks".into();
        if what == "disks" {
            return;
        }
        self.repair.disk = "/dev/nvme0n1".into();
        self.demo_repair("probe", "");
        self.repair.phase = "probe".into();
        if what == "probed" {
            return;
        }
        let mut steps = repair_steps(true, true, false, &self.repair.stick);
        let current = match what {
            "running" => 2,
            "error" => 3,
            _ => steps.len(),
        };
        for (i, s) in steps.iter_mut().enumerate() {
            s.state = if i < current {
                "done"
            } else if i > current {
                "pending"
            } else if what == "error" {
                "failed"
            } else {
                "active"
            }
            .into();
        }
        self.repair.phase = "run".into();
        self.repair.steps = steps;
        self.repair.install_stick = true;
        match what {
            "done" => {
                self.repair.state = "ok".into();
                self.repair.version = self.repair.stick.clone();
            }
            "error" => {
                self.repair.state = "error".into();
                self.repair.message = "The boot partition could not be formatted.".into();
            }
            _ => self.repair.state = "working".into(),
        }
    }

    /// Called from the UI loop's timer: rotates tips, advances the demo jobs, checks sticky toast.
    pub fn on_tick(&mut self) {
        if self.tick_timer.elapsed() >= std::time::Duration::from_millis(6000) {
            self.tip = (self.tip + 1) % 4;
            self.tick_timer = std::time::Instant::now();
        }
        if self.demo
            && self.screenshot.is_none()
            && self.install.state == "running"
            && self.demo_progress < 1.0
        {
            let next = (self.demo_progress + 0.0085).min(1.0);
            self.demo_tick(next);
        }
        self.demo_repair_step();
    }
}

fn is_executable(path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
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

fn repair_step(id: &str, title: &str) -> Step {
    Step {
        id: id.into(),
        title: title.into(),
        detail: String::new(),
        state: "pending".into(),
    }
}

pub fn repair_steps(encrypted: bool, stick: bool, account: bool, stick_version: &str) -> Vec<Step> {
    let mut steps = vec![repair_step("check", "Find Asima OS on the disk")];
    if encrypted {
        steps.push(repair_step("unlock", "Open the encrypted disk"));
    }
    if stick {
        steps.push(repair_step(
            "install",
            &format!(
                "Install Asima OS {} from this USB stick",
                display_version(stick_version)
            ),
        ));
    }
    steps.push(repair_step("esp", "Check the boot partition"));
    steps.push(repair_step("boot", "Put back the start menu"));
    if account {
        steps.push(repair_step(
            "account",
            "Bring back the settings and accounts",
        ));
    }
    steps.push(repair_step("finish", "Finish"));
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_states_mirror_the_qt_ones() {
        let a = App::new(true, false, "welcome", "", 1280, 800);
        assert!(a.welcome_can_continue());
        assert_eq!(a.requirements().len(), 6);
        assert_eq!(a.disk, "/dev/nvme0n1");
        assert_eq!(a.disks.len(), 3);

        let d = App::new(true, false, "done", "done", 1280, 800);
        assert_eq!(d.install.recovery_key, DEMO_KEY);
        assert_eq!(d.install.progress, 0.999);
        assert!(d
            .install
            .steps
            .iter()
            .all(|s| s.state != "pending" || s.id == "finish"));

        let plain = App::new(true, false, "done", "done-filled-plain", 1280, 800);
        assert!(!plain.encrypt);
        assert!(plain.install.recovery_key.is_empty());
        assert!(plain.install.steps.iter().all(|s| s.id != "recovery"));

        let e = App::new(true, false, "install", "error", 1280, 800);
        assert_eq!(e.install.state, "error");
        assert!(e.install.error.contains("Writing the disk failed"));
        assert_eq!(
            e.install
                .steps
                .iter()
                .find(|s| s.id == "write")
                .unwrap()
                .state,
            "failed"
        );

        let inst = App::new(true, false, "install", "installing", 1280, 800);
        assert_eq!(inst.install.state, "running");
        assert!((inst.install.progress - 0.57).abs() < 0.001);
    }

    #[test]
    fn repair_demo_states() {
        let disks = App::new(true, false, "repair-disk", "repair-disks", 1280, 800);
        assert_eq!(disks.repair.phase, "disks");
        assert_eq!(disks.repair.state, "ok");
        assert_eq!(disks.repair.disks.len(), 1);
        assert_eq!(disks.repair_disk, "/dev/nvme0n1");

        let probed = App::new(true, false, "repair-choice", "repair-probed", 1280, 800);
        assert_eq!(probed.repair.phase, "probe");
        let probe = probed.repair.probe.unwrap();
        assert_eq!(probe.versions[0], "2026.11.22.1");
        assert_eq!(probe.snapshot, "2026-11-24-0300");

        let running = App::new(true, false, "repair-run", "repair-running", 1280, 800);
        assert_eq!(running.repair.state, "working");
        assert_eq!(
            running
                .repair
                .steps
                .iter()
                .filter(|s| s.state == "active")
                .count(),
            1
        );

        let done = App::new(true, false, "repair-run", "repair-done", 1280, 800);
        assert_eq!(done.repair.state, "ok");
        assert!(done.repair.steps.iter().all(|s| s.state == "done"));

        let err = App::new(true, false, "repair-run", "repair-error", 1280, 800);
        assert_eq!(err.repair.state, "error");
        assert!(err.repair.message.contains("boot partition"));
    }

    #[test]
    fn encryption_rules_and_strength() {
        let mut a = App::new(true, false, "encryption", "filled", 1280, 800);
        assert!(a.encryption_ready());
        assert_eq!(a.passphrase, "Blue-Lantern-42");
        assert_eq!(a.passphrase_repeat, "Blue-Lantern-42");
        assert!(App::password_strength("Blue-Lantern-42") >= 3);
        assert_eq!(App::password_strength("short"), 0);
        a.passphrase_repeat = "different".into();
        assert!(!a.encryption_ready());
        a.encrypt = false;
        assert!(a.encryption_ready());
        let plain = App::new(true, false, "encryption", "filled-plain", 1280, 800);
        assert!(!plain.encrypt);
        assert!(plain.encryption_ready());
    }

    #[test]
    fn serial_confirmation_word() {
        let a = App::new(true, false, "summary", "filled", 1280, 800);
        assert_eq!(a.serial_tail(), "7K2Q");
        assert_eq!(a.chosen_disk().serial, "S6Z2NJ0W817K2Q");
    }

    #[test]
    fn install_events_drive_the_steps() {
        let mut a = App::new(true, false, "install", "", 1280, 800);
        a.begin_install(true);
        assert_eq!(a.install.state, "running");
        a.install_event(r#"{"event":"step","id":"check","state":"done"}"#);
        a.install_event(r#"{"event":"step","id":"prepare","state":"active"}"#);
        a.install_event(
            r#"{"event":"progress","value":0.5,"detail":"Copying Asima OS · 2.0 of 5.0 GB"}"#,
        );
        assert!((a.install.progress - 0.5).abs() < 0.001);
        assert_eq!(
            a.install
                .steps
                .iter()
                .find(|s| s.id == "prepare")
                .unwrap()
                .state,
            "active"
        );
        assert_eq!(
            a.install
                .steps
                .iter()
                .find(|s| s.id == "prepare")
                .unwrap()
                .detail,
            "Copying Asima OS · 2.0 of 5.0 GB"
        );
        a.install_event(r#"{"event":"recovery-key","key":"abcd-efgh"}"#);
        assert_eq!(a.install.recovery_key, "abcd-efgh");
        let done = a.install_event(r#"{"event":"done","message":"ok"}"#);
        assert!(done);
        assert_eq!(a.install.state, "done");
        assert_eq!(a.install.progress, 1.0);
        a.install_exit(0);
        assert_eq!(a.install.state, "done");
        let mut b = App::new(true, false, "install", "", 1280, 800);
        b.begin_install(true);
        b.install_event(r#"{"event":"error","message":"disk full"}"#);
        assert_eq!(b.install.state, "error");
        assert_eq!(b.install.error, "disk full");
    }

    #[test]
    fn repair_events_drive_the_probe_and_run() {
        let mut a = App::new(true, false, "repair-disk", "", 1280, 800);
        a.repair.phase = "disks".into();
        a.repair.state = "working".into();
        a.repair_event(r#"{"event":"disks","disks":[{"path":"/dev/nvme0n1","size":"953.9G","model":"SSD","encrypted":true}],"stick":"2027.01.03"}"#);
        assert_eq!(a.repair.state, "ok");
        assert_eq!(a.repair.disks.len(), 1);
        assert_eq!(a.repair.stick, "2027.01.03");
        assert_eq!(a.repair_disk, "/dev/nvme0n1");
        a.repair.phase = "probe".into();
        a.repair.state = "working".into();
        a.repair_event(r#"{"event":"probe","versions":["2027.01.03"],"stick":"2027.01.03","settings":"2027.01.03","snapshot":"2026-11-24-0300","encrypted":true}"#);
        assert_eq!(a.repair.state, "ok");
        assert_eq!(
            a.repair.probe.as_ref().unwrap().versions,
            vec!["2027.01.03"]
        );
        a.repair.phase = "run".into();
        a.repair.state = "working".into();
        a.repair.steps = repair_steps(true, true, false, "2027.01.03");
        a.repair_event(r#"{"event":"step","id":"check","state":"done"}"#);
        assert_eq!(a.repair.steps[0].state, "done");
        a.repair_event(r#"{"event":"log","message":"the esp was checked"}"#);
        assert_eq!(a.repair.log, vec!["The esp was checked."]);
        a.repair_event(r#"{"event":"done","version":"2027.01.03"}"#);
        assert_eq!(a.repair.state, "ok");
        assert_eq!(a.repair.version, "2027.01.03");
        a.repair_exit(0);
        assert_eq!(a.repair.state, "ok");
    }

    #[test]
    fn repair_failure_and_exit_codes() {
        let mut a = App::new(true, false, "repair-disk", "", 1280, 800);
        a.repair.phase = "run".into();
        a.repair.state = "working".into();
        a.repair.steps = repair_steps(false, false, false, "");
        a.repair_event(r#"{"event":"error","message":"permission denied"}"#);
        assert_eq!(a.repair.state, "error");
        assert_eq!(a.repair.message, "Permission denied.");
        let mut b = App::new(true, false, "repair-disk", "", 1280, 800);
        b.repair.phase = "run".into();
        b.repair.state = "working".into();
        b.repair_exit(126);
        assert_eq!(b.repair.state, "error");
        assert_eq!(b.repair.message, "Permission to repair was not given.");
    }

    #[test]
    fn install_command_shapes() {
        let mut a = App::new(true, false, "summary", "filled", 1280, 800);
        a.dry_run = true;
        a.disk = "/dev/sda".into();
        a.keyboard = "de".into();
        let Ok(cmd) = a.install_command() else {
            // No engine installed on this machine: the shape can still be checked with a fake one.
            return;
        };
        assert!(cmd.program.ends_with("asimaos-install") || cmd.program == "pkexec");
        assert!(cmd.args.contains(&"/dev/sda".to_string()));
        assert!(cmd.args.contains(&"--encrypt".to_string()));
        assert!(cmd.args.windows(2).any(|w| w == ["--keymap", "de"]));
        assert_eq!(cmd.stdin, "Blue-Lantern-42\n");
        a.encrypt = false;
        let Ok(cmd) = a.install_command() else { return };
        assert!(cmd.args.windows(2).any(|w| w == ["--encrypt", "no"]));
        assert!(!cmd.args.contains(&"--passphrase-stdin".to_string()));
        assert!(cmd.stdin.is_empty());
    }
}
