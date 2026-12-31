//! System facts, power profiles and desktop helpers for Asima OS Manager.

use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Default)]
pub struct Gpu {
    pub name: String,
    pub driver: String,
    #[allow(dead_code)]
    pub primary: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Device {
    pub model: String,
    pub kind: String,
    pub type_label: String,
    #[allow(dead_code)]
    pub handheld_family: String,
    #[allow(dead_code)]
    pub vendor: String,
    pub cpu: String,
    pub cores: i32,
    pub threads: i32,
    pub memory: f64,
    pub gpus: Vec<Gpu>,
    pub bios: String,
    pub os: String,
    pub kernel: String,
    pub storage: String,
    pub screen: String,
    pub wireless: String,
}

#[derive(Debug, Clone, Default)]
pub struct Battery {
    pub present: bool,
    pub percent: i32,
    pub status: String,
    pub time_text: String,
    pub power_w: f64,
    pub health: i32,
    pub cycles: f64,
    pub design_wh: f64,
    pub full_wh: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PowerState {
    pub available: bool,
    pub profile: String,
    pub service: String,
    pub path: String,
    pub wake: Vec<WakeEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct WakeEntry {
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct Monitor {
    pub name: String,
    pub label: String,
    pub internal: bool,
    pub brightness: i32,
    pub max: i32,
}

#[derive(Debug, Clone, Default)]
pub struct DisplayState {
    pub rgb_lights: i32,
    pub kbd_available: bool,
    pub kbd_level: i32,
    pub kbd_max: i32,
    pub monitors: Vec<Monitor>,
    pub searching: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Biometrics {
    pub use_login: bool,
    pub use_unlock: bool,
    pub use_webcam: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ShieldNetwork {
    pub uuid: String,
    pub name: String,
    #[allow(dead_code)]
    pub kind: String,
    #[allow(dead_code)]
    pub device: String,
    pub zone: String,
    pub own: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Remembered {
    pub uuid: String,
    pub name: String,
    pub zone: String,
}

#[derive(Debug, Clone, Default)]
pub struct ShieldState {
    pub managed: bool,
    pub zone: String,
    pub kill_switch: bool,
    pub available: bool,
    pub networks: Vec<ShieldNetwork>,
    pub remembered: Vec<Remembered>,
    pub vpn: Vec<String>,
    pub stopped: Option<i32>,
    pub since: f64,
}

pub fn read_trimmed(path: &str) -> String {
    std::fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn entries(dir: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn number(path: &str) -> f64 {
    read_trimmed(path).parse::<f64>().unwrap_or(-1.0)
}

fn gpu_name(vendor: &str, device: &str) -> String {
    let v = vendor.strip_prefix("0x").unwrap_or(vendor).to_lowercase();
    let d = device.strip_prefix("0x").unwrap_or(device).to_lowercase();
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

pub fn gpus() -> Vec<Gpu> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for card in entries("/sys/class/drm") {
        let digits = card.strip_prefix("card").unwrap_or("");
        if card == "card" || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let base = format!("/sys/class/drm/{card}/device/");
        let vendor = read_trimmed(&format!("{base}vendor"));
        if vendor.is_empty() {
            continue;
        }
        let pci = std::fs::canonicalize(&base)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !seen.insert(pci) {
            continue;
        }
        let driver = std::fs::read_link(format!("{base}driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        out.push(Gpu {
            name: gpu_name(&vendor, &read_trimmed(&format!("{base}device"))),
            driver,
            primary: read_trimmed(&format!("{base}boot_vga")) == "1",
        });
    }
    out
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .find_map(|line| {
            if line.starts_with("model name") {
                line.split_once(':').map(|(_, v)| {
                    v.trim()
                        .replace("(R)", "")
                        .replace("(TM)", "")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                })
            } else {
                None
            }
        })
        .unwrap_or_default()
}

fn cpu_threads() -> i32 {
    std::fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("processor"))
        .count() as i32
}

fn cpu_cores() -> i32 {
    let mut cores = HashSet::new();
    for cpu in entries("/sys/devices/system/cpu") {
        if !cpu.starts_with("cpu") || !cpu[3..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let base = format!("/sys/devices/system/cpu/{cpu}/topology/");
        cores.insert(format!(
            "{}:{}",
            read_trimmed(&format!("{base}physical_package_id")),
            read_trimmed(&format!("{base}core_id"))
        ));
    }
    cores.len() as i32
}

fn memory_bytes() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .unwrap_or_default()
        .lines()
        .find_map(|line| {
            line.strip_prefix("MemTotal:").and_then(|rest| {
                rest.split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<f64>().ok())
                    .map(|kb| kb * 1024.0)
            })
        })
        .unwrap_or(0.0)
}

fn dmi_field(name: &str) -> String {
    read_trimmed(&format!("/sys/class/dmi/id/{name}"))
}

fn device_type() -> (String, String, String, String) {
    let vendor = dmi_field("sys_vendor");
    let product = dmi_field("product_name");
    let family = dmi_field("product_family");
    let board = dmi_field("board_name");
    let all = format!("{vendor} {product} {family} {board}").to_lowercase();
    const KNOWN: &[(&str, &str, &str)] = &[
        ("jupiter", "Steam Deck", "deck"),
        ("galileo", "Steam Deck OLED", "deck"),
        ("rc72la", "ASUS ROG Ally X", "ally"),
        ("rc71l", "ASUS ROG Ally", "ally"),
        ("legion go s", "Lenovo Legion Go S", "legion"),
        ("legion go", "Lenovo Legion Go", "legion"),
        ("83e1", "Lenovo Legion Go", "legion"),
        ("claw", "MSI Claw", "claw"),
        ("ayaneo", "AYANEO handheld", "ayaneo"),
        ("ayadevice", "AYANEO handheld", "ayaneo"),
        ("onexplayer", "OneXPlayer", "onexplayer"),
        ("onexfly", "OneXFly", "onexplayer"),
        ("g1618", "GPD WIN 4", "gpd"),
        ("g1617", "GPD WIN Mini", "gpd"),
    ];
    for (m, name, family) in KNOWN {
        if all.contains(m) {
            return (
                "handheld".into(),
                "Handheld".into(),
                name.to_string(),
                family.to_string(),
            );
        }
    }
    let chassis: i32 = dmi_field("chassis_type").parse().unwrap_or(0);
    let kind = match chassis {
        8 | 9 | 10 | 14 => "laptop",
        30..=32 => "tablet",
        _ => "desktop",
    };
    let label = match kind {
        "laptop" => "Laptop",
        "tablet" => "Tablet / convertible",
        _ => "Desktop",
    };
    let mut model = format!(
        "{} {}",
        vendor,
        if family.is_empty() || family.contains("To be filled") {
            &product
        } else {
            &family
        }
    );
    model = model.split_whitespace().collect::<Vec<_>>().join(" ");
    if model.is_empty() || model.contains("To be filled") {
        model = "This computer".into();
    }
    (kind.into(), label.into(), model, String::new())
}

pub fn kernel_release() -> String {
    let mut buf = [0i8; 256];
    let ok = unsafe { libc::uname(buf.as_mut_ptr() as *mut libc::utsname) } == 0;
    if ok {
        let u = unsafe { &*(buf.as_ptr() as *const libc::utsname) };
        let bytes: Vec<u8> = u
            .release
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| c as u8)
            .collect();
        return String::from_utf8_lossy(&bytes).into_owned();
    }
    String::new()
}

pub fn device() -> Device {
    let (kind, label, model, handheld_family) = device_type();
    let os = std::fs::read_to_string("/usr/lib/os-release")
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            l.strip_prefix("PRETTY_NAME=")
                .map(|v| v.trim_matches('"').to_string())
        })
        .unwrap_or_default();
    Device {
        model,
        kind,
        type_label: label,
        handheld_family,
        vendor: dmi_field("sys_vendor"),
        cpu: cpu_model(),
        cores: cpu_cores(),
        threads: cpu_threads(),
        memory: memory_bytes(),
        gpus: gpus(),
        bios: dmi_field("bios_version"),
        os,
        kernel: format!("Linux {}", kernel_release()),
        storage: String::new(),
        screen: String::new(),
        wireless: String::new(),
    }
}

pub fn storage_text() -> String {
    let out = Command::new("lsblk")
        .args(["-dn", "-o", "SIZE,MODEL"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let lines: Vec<&str> = out.lines().filter(|l| !l.trim().is_empty()).collect();
    if let Some(first) = lines.first() {
        let _ = first;
        "SSD".into()
    } else {
        String::new()
    }
}

pub fn screen_text() -> String {
    let cards = entries("/sys/class/drm");
    let mut found = None;
    for c in cards {
        if c.contains('-') || c.starts_with("card") && c.len() == 4 {
            if let Some(name) = c.strip_prefix("card") {
                if let Some(conn) = name.strip_prefix("0-") {
                    found = Some(conn.to_string());
                }
            }
        }
    }
    found.unwrap_or_default()
}

pub fn wireless_text() -> String {
    let net = "/sys/class/net";
    if let Ok(rd) = std::fs::read_dir(net) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("wl") {
                return "Wi-Fi".into();
            }
        }
    }
    String::new()
}

#[derive(Debug, Clone, Default)]
struct Supply {
    capacity: f64,
    status: String,
    health: f64,
    cycles: f64,
    power_w: f64,
    energy_wh: f64,
    full_wh: f64,
    design_wh: f64,
}

fn supplies(device_scope: bool) -> Vec<Supply> {
    let root = "/sys/class/power_supply/";
    let mut out = Vec::new();
    for s in entries(root) {
        let b = format!("{root}{s}/");
        if read_trimmed(&format!("{b}type")) != "Battery" {
            continue;
        }
        let is_device = read_trimmed(&format!("{b}scope")) == "Device";
        if is_device != device_scope {
            continue;
        }
        let mut full = number(&format!("{b}energy_full"));
        let mut design = number(&format!("{b}energy_full_design"));
        let mut now = number(&format!("{b}energy_now"));
        if full < 0.0 {
            full = number(&format!("{b}charge_full"));
            design = number(&format!("{b}charge_full_design"));
            now = number(&format!("{b}charge_now"));
        }
        out.push(Supply {
            capacity: number(&format!("{b}capacity")),
            status: read_trimmed(&format!("{b}status")),
            health: if full > 0.0 && design > 0.0 {
                100.0 * full / design
            } else {
                -1.0
            },
            cycles: number(&format!("{b}cycle_count")),
            power_w: number(&format!("{b}power_now")) / 1e6,
            energy_wh: now / 1e6,
            full_wh: full / 1e6,
            design_wh: design / 1e6,
        });
    }
    out
}

fn duration_text(hours: f64) -> String {
    if hours <= 0.0 || hours > 48.0 || !hours.is_finite() {
        return String::new();
    }
    let minutes = (hours * 60.0) as i64;
    if minutes >= 60 {
        format!("{} h {} min", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

pub fn battery() -> Battery {
    let bats = supplies(false);
    let Some(b) = bats.first() else {
        return Battery::default();
    };
    let status = b.status.clone();
    let power = b.power_w;
    let now = b.energy_wh;
    let full = b.full_wh;
    let time_text = if power > 0.5 && status == "Discharging" {
        format!("{} left", duration_text(now / power))
    } else if power > 0.5 && status == "Charging" {
        format!("Full in {}", duration_text((full - now) / power))
    } else {
        String::new()
    };
    Battery {
        present: true,
        percent: b.capacity.round() as i32,
        status,
        time_text,
        power_w: power,
        health: b.health.round() as i32,
        cycles: b.cycles,
        design_wh: b.design_wh,
        full_wh: full,
    }
}

// ─────────────────────────────────────────────────────────────── D-Bus helpers

pub fn system_connection() -> Option<zbus::blocking::Connection> {
    zbus::blocking::connection::Builder::system()
        .ok()?
        .method_timeout(std::time::Duration::from_secs(30))
        .build()
        .ok()
}

pub fn session_connection() -> Option<zbus::blocking::Connection> {
    zbus::blocking::connection::Builder::session()
        .ok()?
        .method_timeout(std::time::Duration::from_secs(30))
        .build()
        .ok()
}

pub fn power_read() -> PowerState {
    for (service, path) in [
        (
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
        ),
        ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
    ] {
        let Some(conn) = system_connection() else {
            continue;
        };
        let Ok(proxy) = zbus::blocking::Proxy::new(&conn, service, path, service) else {
            continue;
        };
        if let Ok(profile) = proxy.get_property::<String>("ActiveProfile") {
            return PowerState {
                available: true,
                profile,
                service: service.into(),
                path: path.into(),
                wake: Vec::new(),
            };
        }
    }
    PowerState::default()
}

pub fn power_set(current: &PowerState, profile: &str) -> Result<(), String> {
    if !current.available {
        return Err("Power modes are not available on this computer.".into());
    }
    let conn = system_connection().ok_or("Couldn't change the power mode: no system bus")?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        current.service.as_str(),
        current.path.as_str(),
        current.service.as_str(),
    )
    .map_err(|e| format!("Couldn't change the power mode: {e}"))?;
    proxy
        .set_property("ActiveProfile", profile)
        .map_err(|e| format!("Couldn't change the power mode: {e}"))
}

pub fn kbd_light() -> (bool, i32, i32) {
    let Some(conn) = system_connection() else {
        return (false, 0, 0);
    };
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower/KbdBacklight",
        "org.freedesktop.UPower.KbdBacklight",
    ) else {
        return (false, 0, 0);
    };
    let max = proxy
        .call_method("GetMaxBrightness", &())
        .ok()
        .and_then(|r| r.body().deserialize::<i32>().ok())
        .unwrap_or(0);
    let now = proxy
        .call_method("GetBrightness", &())
        .ok()
        .and_then(|r| r.body().deserialize::<i32>().ok())
        .unwrap_or(0);
    (max > 0, now, max)
}

pub fn kbd_light_set(level: i32) {
    if let Some(conn) = system_connection() {
        if let Ok(proxy) = zbus::blocking::Proxy::new(
            &conn,
            "org.freedesktop.UPower",
            "/org/freedesktop/UPower/KbdBacklight",
            "org.freedesktop.UPower.KbdBacklight",
        ) {
            let _ = proxy.call_method("SetBrightness", &(level,));
        }
    }
}

pub fn rgb_light_count() -> i32 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir("/sys/class/leds") {
        for e in rd.flatten() {
            let path = e.path().join("multi_index");
            if let Ok(text) = std::fs::read_to_string(path) {
                let fields: Vec<&str> = text.trim().split(' ').collect();
                if fields.contains(&"red") && fields.contains(&"green") && fields.contains(&"blue")
                {
                    n += 1;
                }
            }
        }
    }
    n
}

pub fn desktop_kind() -> &'static str {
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

pub fn backlights() -> Vec<Monitor> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/class/backlight") {
        let mut names: Vec<String> = rd
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        if let Some(name) = names.first() {
            let max: i32 = read_trimmed(&format!("/sys/class/backlight/{name}/max_brightness"))
                .parse()
                .unwrap_or(0);
            if max > 0 {
                let cur: i32 = read_trimmed(&format!("/sys/class/backlight/{name}/brightness"))
                    .parse()
                    .unwrap_or(0);
                out.push(Monitor {
                    name: format!("backlight:{name}"),
                    label: "Built-in screen".into(),
                    internal: true,
                    brightness: cur,
                    max,
                });
            }
        }
    }
    out
}

pub fn kde_monitors() -> Vec<Monitor> {
    let mut out = Vec::new();
    let Some(conn) = session_connection() else {
        return out;
    };
    let get = |path: &str, iface: &str, name: &str| -> Option<zbus::zvariant::OwnedValue> {
        let proxy = zbus::blocking::Proxy::new(
            &conn,
            "org.kde.ScreenBrightness",
            path,
            "org.freedesktop.DBus.Properties",
        )
        .ok()?;
        let reply = proxy.call_method("Get", &(iface, name)).ok()?;
        reply
            .body()
            .deserialize::<zbus::zvariant::OwnedValue>()
            .ok()
    };
    let names: Vec<String> = get(
        "/org/kde/ScreenBrightness",
        "org.kde.ScreenBrightness",
        "DisplaysDBusNames",
    )
    .and_then(|v| <Vec<String>>::try_from(v).ok())
    .unwrap_or_default();
    for name in names {
        let path = format!("/org/kde/ScreenBrightness/{name}");
        let max = get(&path, "org.kde.ScreenBrightness.Display", "MaxBrightness")
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(0);
        if max <= 0 {
            continue;
        }
        let label = get(&path, "org.kde.ScreenBrightness.Display", "Label")
            .and_then(|v| String::try_from(v).ok())
            .unwrap_or_default();
        let internal = get(&path, "org.kde.ScreenBrightness.Display", "IsInternal")
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(false);
        let brightness = get(&path, "org.kde.ScreenBrightness.Display", "Brightness")
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(0);
        out.push(Monitor {
            name,
            label,
            internal,
            brightness,
            max,
        });
    }
    out
}

pub fn monitor_set(name: &str, value: i32) {
    if let Some(rest) = name.strip_prefix("backlight:") {
        if let Some(conn) = system_connection() {
            let _ = conn.call_method(
                Some("org.freedesktop.login1"),
                "/org/freedesktop/login1/session/auto",
                Some("org.freedesktop.login1.Session"),
                "SetBrightness",
                &("backlight", rest, value as u32),
            );
        }
        return;
    }
    if let Some(conn) = session_connection() {
        let path = format!("/org/kde/ScreenBrightness/{name}");
        if let Ok(proxy) = zbus::blocking::Proxy::new(
            &conn,
            "org.kde.ScreenBrightness",
            path.clone(),
            "org.kde.ScreenBrightness.Display",
        ) {
            let _ = proxy.call_method("SetBrightness", &(value, 1u32));
        }
    }
}

pub fn open_settings(asked: &str) -> bool {
    let kind = desktop_kind();
    if kind == "kde" && asked.starts_with("kcm_") {
        return Command::new("systemsettings").arg(asked).spawn().is_ok();
    }
    let area = match asked {
        "kcm_lookandfeel" => "appearance",
        "kcm_kscreen" => "displays",
        "kcm_nightlight" => "nightlight",
        "kcm_users" => "users",
        "kcm_powerdevilprofilesconfig" => "power",
        "kcm_pulseaudio" => "sound",
        "kcm_networkmanagement" => "network",
        "kcm_bluetooth" => "bluetooth",
        "kcm_keyboard" => "keyboard",
        "kcm_mouse" => "mouse",
        "kcm_touchpad" => "touchpad",
        "kcm_about-distro" => "about",
        "kcm_flatpak" => "flatpak",
        other => other,
    };
    if kind == "cosmic" {
        let page = match area {
            "appearance" => "appearance",
            "displays" | "nightlight" => "displays",
            "users" => "users",
            "power" => "power",
            "sound" => "sound",
            "network" => "network",
            "bluetooth" => "bluetooth",
            "keyboard" => "keyboard",
            "about" => "about",
            "mouse" => "mouse",
            "touchpad" => "touchpad",
            _ => "",
        };
        let mut cmd = Command::new("cosmic-settings");
        if !page.is_empty() {
            cmd.arg(page);
        }
        return cmd.spawn().is_ok();
    }
    let module = match area {
        "appearance" => "kcm_lookandfeel",
        "displays" => "kcm_kscreen",
        "nightlight" => "kcm_nightlight",
        "users" => "kcm_users",
        "power" => "kcm_powerdevilprofilesconfig",
        "sound" => "kcm_pulseaudio",
        "network" => "kcm_networkmanagement",
        "bluetooth" => "kcm_bluetooth",
        "keyboard" => "kcm_keyboard",
        "about" => "kcm_about-distro",
        "flatpak" => "kcm_flatpak",
        "mouse" => "kcm_mouse",
        "touchpad" => "kcm_touchpad",
        _ => "",
    };
    let mut cmd = Command::new("systemsettings");
    if !module.is_empty() {
        cmd.arg(module);
    }
    cmd.spawn().is_ok()
}

pub fn read_power_from_shield() -> ShieldState {
    let mut zone = "home".to_string();
    if let Ok(text) = std::fs::read_to_string("/etc/asimaos/shield.conf") {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("ZONE=") {
                zone = v.to_string();
            }
        }
    }
    ShieldState {
        zone,
        ..Default::default()
    }
}

pub fn shield_from_json(v: &Value) -> ShieldState {
    let mut s = ShieldState {
        managed: true,
        zone: v["zone"].as_str().unwrap_or("home").to_string(),
        kill_switch: v["killSwitch"].as_bool().unwrap_or(false),
        available: v["available"].as_bool().unwrap_or(true),
        ..Default::default()
    };
    if let Some(nets) = v["networks"].as_array() {
        for n in nets {
            s.networks.push(ShieldNetwork {
                uuid: n["uuid"].as_str().unwrap_or("").into(),
                name: n["name"].as_str().unwrap_or("").into(),
                kind: n["kind"].as_str().unwrap_or("").into(),
                device: n["device"].as_str().unwrap_or("").into(),
                zone: n["zone"].as_str().unwrap_or("").into(),
                own: n["own"].as_bool().unwrap_or(false),
            });
        }
    }
    if let Some(rem) = v["remembered"].as_array() {
        for n in rem {
            s.remembered.push(Remembered {
                uuid: n["uuid"].as_str().unwrap_or("").into(),
                name: n["name"].as_str().unwrap_or("").into(),
                zone: n["zone"].as_str().unwrap_or("").into(),
            });
        }
    }
    if let Some(vpn) = v["vpn"].as_array() {
        for x in vpn {
            if let Some(t) = x.as_str() {
                s.vpn.push(t.to_string());
            }
        }
    }
    s.stopped = v["stopped"].as_i64().map(|x| x as i32);
    s.since = v["since"].as_f64().unwrap_or(0.0);
    s
}

pub fn has_program(name: &str) -> bool {
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .any(|d| Path::new(d).join(name).is_file())
}

#[allow(dead_code)]
fn _unused_marker(_: &String) {}
