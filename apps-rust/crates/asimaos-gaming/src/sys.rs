//! Hardware and desktop facts for Asima Gaming (port of apps/sysinfo, apps/common/devicestate,
//! powerprofiles and desktop): readings that need no root, power profiles, the built-in panel and
//! the desktop's own settings windows.

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct Gpu {
    pub name: String,
    pub vendor: String,
    pub driver: String,
    pub primary: bool,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct Device {
    pub model: String,
    pub kind: String,
    pub type_label: String,
    pub handheld_family: String,
    pub vendor: String,
    pub cpu: String,
    pub cores: i32,
    pub threads: i32,
    pub memory: f64,
    pub gpus: Vec<Gpu>,
    pub bios: String,
    pub os: String,
    pub kernel: String,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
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
#[allow(dead_code)]
pub struct Fan {
    pub label: String,
    pub rpm: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Thermals {
    pub cpu: f64,
    pub gpu: f64,
    pub ssd: f64,
    pub battery: f64,
    pub fans: Vec<Fan>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Controller {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub bus: String,
    pub input: String,
    pub driver: String,
    pub vendor: String,
    pub product: String,
    pub hid: String,
    pub battery: i32,
    pub charging: bool,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            path: String::new(),
            name: String::new(),
            kind: String::new(),
            bus: String::new(),
            input: String::new(),
            driver: String::new(),
            vendor: String::new(),
            product: String::new(),
            hid: String::new(),
            battery: -1,
            charging: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Unclaimed {
    pub name: String,
    pub vendor: String,
    pub product: String,
    pub kind: String,
    pub interface: String,
    pub maker: String,
}

#[derive(Debug, Clone, Default)]
pub struct PowerState {
    pub available: bool,
    pub profile: String,
    pub service: String,
    pub path: String,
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
            if in_vendor && line.len() > 6 && !line[1..].starts_with('\t') {
                let code = &line[1..5];
                if code.eq_ignore_ascii_case(&d) {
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
            vendor,
            driver,
            primary: read_trimmed(&format!("{base}boot_vga")) == "1",
        });
    }
    out
}

pub fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .find_map(|line| {
            if line.starts_with("model name") {
                line.split_once(':').map(|(_, v)| {
                    let s = v.trim().replace("(R)", "").replace("(TM)", "");
                    s.split_whitespace().collect::<Vec<_>>().join(" ")
                })
            } else {
                None
            }
        })
        .unwrap_or_default()
}

pub fn cpu_threads() -> i32 {
    std::fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("processor"))
        .count() as i32
}

pub fn cpu_cores() -> i32 {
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

pub fn memory_bytes() -> f64 {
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

#[derive(Debug, Clone, Default)]
pub struct Dmi {
    pub vendor: String,
    pub product: String,
    pub family: String,
    pub board: String,
    pub chassis: i32,
    pub bios: String,
}

pub fn dmi() -> Dmi {
    let d = "/sys/class/dmi/id/";
    Dmi {
        vendor: read_trimmed(&format!("{d}sys_vendor")),
        product: read_trimmed(&format!("{d}product_name")),
        family: read_trimmed(&format!("{d}product_family")),
        board: read_trimmed(&format!("{d}board_name")),
        chassis: read_trimmed(&format!("{d}chassis_type"))
            .parse()
            .unwrap_or(0),
        bios: read_trimmed(&format!("{d}bios_version")),
    }
}

fn device_type() -> (String, String, String, String) {
    let d = dmi();
    let all = format!("{} {} {} {}", d.vendor, d.product, d.family, d.board).to_lowercase();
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
    let kind = match d.chassis {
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
        d.vendor,
        if d.family.is_empty() || d.family.contains("To be filled") {
            &d.product
        } else {
            &d.family
        }
    );
    model = model.split_whitespace().collect::<Vec<_>>().join(" ");
    if model.is_empty() || model.contains("To be filled") {
        model = "This computer".into();
    }
    (kind.into(), label.into(), model, String::new())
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
    let kernel = format!("Linux {}", uname_release());
    Device {
        model,
        kind,
        type_label: label,
        handheld_family,
        vendor: dmi().vendor,
        cpu: cpu_model(),
        cores: cpu_cores(),
        threads: cpu_threads(),
        memory: memory_bytes(),
        gpus: gpus(),
        bios: dmi().bios,
        os,
        kernel,
    }
}

fn uname_release() -> String {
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
    hid: String,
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
        let hid = std::fs::canonicalize(format!("{b}device"))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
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
            hid,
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

#[derive(Debug, Clone)]
struct Temp {
    kind: String,
    label: String,
    celsius: f64,
}

fn temperatures() -> Vec<Temp> {
    let root = "/sys/class/hwmon/";
    let mut out = Vec::new();
    for h in entries(root) {
        let b = format!("{root}{h}/");
        let name = read_trimmed(&format!("{b}name"));
        let kind = if ["k10temp", "coretemp", "zenpower", "cpu_thermal"].contains(&name.as_str()) {
            "cpu"
        } else if ["amdgpu", "nouveau", "i915", "xe", "radeon"].contains(&name.as_str()) {
            "gpu"
        } else if name == "nvme" {
            "ssd"
        } else if name.starts_with("BAT") {
            "battery"
        } else {
            "board"
        };
        for t in entries(&b) {
            if !(t.starts_with("temp") && t.ends_with("_input")) {
                continue;
            }
            let milli = number(&format!("{b}{t}"));
            if milli <= 0.0 {
                continue;
            }
            let label_path = format!("{b}{}", t.replace("_input", "_label"));
            let mut label = read_trimmed(&label_path);
            if label.is_empty() {
                label = name.clone();
            }
            out.push(Temp {
                kind: kind.into(),
                label,
                celsius: milli / 1000.0,
            });
        }
    }
    out
}

fn fans() -> Vec<Fan> {
    let root = "/sys/class/hwmon/";
    let mut out = Vec::new();
    for h in entries(root) {
        let b = format!("{root}{h}/");
        for f in entries(&b) {
            if !(f.starts_with("fan") && f.ends_with("_input")) {
                continue;
            }
            let label_path = format!("{b}{}", f.replace("_input", "_label"));
            let mut label = read_trimmed(&label_path);
            if label.is_empty() {
                label = read_trimmed(&format!("{b}name"));
            }
            out.push(Fan {
                label,
                rpm: number(&format!("{b}{f}")),
            });
        }
    }
    out
}

pub fn thermals() -> Thermals {
    let mut t = Thermals {
        cpu: -1.0,
        gpu: -1.0,
        ssd: -1.0,
        battery: -1.0,
        fans: Vec::new(),
    };
    let mut have = HashSet::new();
    for s in temperatures() {
        let preferred = ["Tctl", "Package id 0", "edge", "Composite"].contains(&s.label.as_str());
        if !have.contains(&s.kind) || preferred {
            have.insert(s.kind.clone());
            let v = s.celsius.round();
            match s.kind.as_str() {
                "cpu" => t.cpu = v,
                "gpu" => t.gpu = v,
                "ssd" => t.ssd = v,
                "battery" => t.battery = v,
                _ => {}
            }
        }
    }
    t.fans = fans();
    t
}

fn bit_set(words: &str, bit: u32) -> bool {
    let list: Vec<&str> = words.split_whitespace().collect();
    let index = (bit / 64) as usize;
    if list.len() <= index {
        return false;
    }
    let word = u64::from_str_radix(list[list.len() - 1 - index], 16).unwrap_or(0);
    (word & (1u64 << (bit % 64))) != 0
}

fn gamepads() -> Vec<Controller> {
    let root = "/sys/class/input/";
    let mut out = Vec::new();
    for ev in entries(root) {
        if !ev.starts_with("event") {
            continue;
        }
        let dev = format!("{root}{ev}/device/");
        let keys = read_trimmed(&format!("{dev}capabilities/key"));
        let gamepad = bit_set(&keys, 0x130);
        let joystick = bit_set(&keys, 0x120);
        let abs = read_trimmed(&format!("{dev}capabilities/abs"));
        if !(gamepad || joystick) || abs.is_empty() || abs == "0" {
            continue;
        }
        let vendor = read_trimmed(&format!("{dev}id/vendor"));
        let bus = read_trimmed(&format!("{dev}id/bustype"));
        let driver = std::fs::canonicalize(format!("{dev}device/driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let kind = if ["xpad", "xpadneo", "hid-xpadneo", "microsoft"].contains(&driver.as_str())
            || driver.starts_with("xone")
            || vendor == "045e"
        {
            "xbox"
        } else if ["playstation", "sony"].contains(&driver.as_str()) || vendor == "054c" {
            "playstation"
        } else if driver == "nintendo" || vendor == "057e" {
            "nintendo"
        } else if vendor == "2dc8" {
            "8bitdo"
        } else if ["28de", "0b05", "17ef", "1ee9", "2f24"].contains(&vendor.as_str()) {
            "builtin"
        } else {
            "generic"
        };
        let connection = match bus.as_str() {
            "0005" => "bluetooth",
            "0003" => "usb",
            "0006" => "wireless",
            _ => "builtin",
        };
        let hid = std::fs::canonicalize(format!("{dev}device"))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push(Controller {
            path: format!("/dev/input/{ev}"),
            name: read_trimmed(&format!("{dev}name")),
            kind: kind.into(),
            bus: connection.into(),
            input: if gamepad { "xinput" } else { "dinput" }.into(),
            driver,
            vendor,
            product: read_trimmed(&format!("{dev}id/product")),
            hid,
            battery: -1,
            charging: false,
        });
    }
    out
}

pub fn controllers() -> Vec<Controller> {
    let batteries = supplies(true);
    let mut pads = gamepads();
    for pad in &mut pads {
        pad.battery = -1;
        for b in &batteries {
            if !pad.hid.is_empty()
                && !b.hid.is_empty()
                && (b.hid.starts_with(&pad.hid) || pad.hid.starts_with(&b.hid))
            {
                pad.battery = b.capacity as i32;
                pad.charging = b.status == "Charging";
            }
        }
    }
    pads
}

pub fn unclaimed_gamepads() -> Vec<Unclaimed> {
    let root = "/sys/bus/usb/devices/";
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for intf in entries(root) {
        if !intf.contains(':') {
            continue;
        }
        let dir = format!("{root}{intf}/");
        if read_trimmed(&format!("{dir}bInterfaceClass")) != "ff"
            || Path::new(&format!("{dir}driver")).exists()
        {
            continue;
        }
        let sub = read_trimmed(&format!("{dir}bInterfaceSubClass"));
        let proto = read_trimmed(&format!("{dir}bInterfaceProtocol"));
        let gip = sub == "47" && proto == "d0";
        let xinput = sub == "5d" && matches!(proto.as_str(), "01" | "03" | "81");
        let device_name = intf.split(':').next().unwrap_or("").to_string();
        let device = format!("{root}{device_name}/");
        if !(gip || xinput) || !seen.insert(device.clone()) {
            continue;
        }
        let vendor = read_trimmed(&format!("{device}idVendor"));
        let product = read_trimmed(&format!("{device}idProduct"));
        let mut name = read_trimmed(&format!("{device}product"));
        if name.is_empty() {
            name = format!("{vendor}:{product}");
        }
        out.push(Unclaimed {
            name,
            vendor,
            product,
            kind: if gip { "gip" } else { "xinput" }.into(),
            interface: format!("ff/{sub}/{proto}"),
            maker: read_trimmed(&format!("{device}manufacturer")),
        });
    }
    out
}

// ─────────────────────────────────────────────────────────────── D-Bus client helpers

pub fn bus_connection() -> Option<zbus::blocking::Connection> {
    let session = std::env::var("ASIMAOS_SERVICES_BUS")
        .map(|v| v == "session")
        .unwrap_or(false);
    let builder = if session {
        zbus::blocking::connection::Builder::session().ok()?
    } else {
        zbus::blocking::connection::Builder::system().ok()?
    };
    builder
        .method_timeout(std::time::Duration::from_secs(600))
        .build()
        .ok()
}

fn system_connection() -> Option<zbus::blocking::Connection> {
    zbus::blocking::connection::Builder::system()
        .ok()?
        .method_timeout(std::time::Duration::from_secs(30))
        .build()
        .ok()
}

fn session_connection() -> Option<zbus::blocking::Connection> {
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

pub fn gamemode_clients() -> (bool, i32) {
    let Some(conn) = session_connection() else {
        return (false, 0);
    };
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &conn,
        "com.feralinteractive.GameMode",
        "/com/feralinteractive/GameMode",
        "com.feralinteractive.GameMode",
    ) else {
        return (false, 0);
    };
    match proxy.get_property::<i32>("ClientCount") {
        Ok(n) => (true, n),
        Err(_) => (false, 0),
    }
}

pub fn hybrid_gpu() -> bool {
    let Some(conn) = system_connection() else {
        return false;
    };
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &conn,
        "net.hadess.SwitcherooControl",
        "/net/hadess/SwitcherooControl",
        "net.hadess.SwitcherooControl",
    ) else {
        return false;
    };
    proxy.get_property::<bool>("HasDualGpu").unwrap_or(false)
}

pub fn steam_installed() -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    Path::new("/var/lib/flatpak/app/com.valvesoftware.Steam").exists()
        || Path::new(&format!(
            "{home}/.local/share/flatpak/app/com.valvesoftware.Steam"
        ))
        .exists()
}

pub fn has_program(name: &str) -> bool {
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .any(|d| {
            let p = Path::new(d).join(name);
            p.is_file()
        })
}

pub fn scx_state() -> (String, bool) {
    let state = read_trimmed("/sys/kernel/sched_ext/state");
    let ops = read_trimmed("/sys/kernel/sched_ext/root/ops");
    let scheduler = if state == "enabled" {
        ops.split('_').next().unwrap_or("default").to_string()
    } else {
        "default".into()
    };
    let available = has_program("scx_lavd") || has_program("scx_bpfland");
    (scheduler, available)
}

pub fn desktop_controls_enabled() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-enabled", "asimaos-controller-mouse.service"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled")
        .unwrap_or(false)
}

pub fn set_desktop_controls(on: bool) -> bool {
    Command::new("systemctl")
        .args([
            "--user",
            if on { "enable" } else { "disable" },
            "--now",
            "asimaos-controller-mouse.service",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[derive(Debug, Clone, Default)]
pub struct Panel {
    pub name: String,
    pub rates: Vec<i32>,
    pub current: i32,
    pub modes: HashMap<i32, String>,
}

fn built_in_name(name: &str) -> bool {
    name.starts_with("eDP") || name.starts_with("DSI") || name.starts_with("LVDS")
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

fn run_output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn cosmic_panel() -> Panel {
    let mut p = Panel::default();
    let text = run_output("cosmic-randr", &["list", "--kdl"]);
    #[derive(Clone, Copy)]
    struct Mode {
        w: i32,
        h: i32,
        mhz: i32,
        current: bool,
    }
    let mut name = String::new();
    let mut enabled = false;
    let mut modes: Vec<Mode> = Vec::new();
    let finish = |p: &mut Panel, name: &str, enabled: bool, modes: &[Mode]| {
        if !p.name.is_empty() || name.is_empty() || !enabled || !built_in_name(name) {
            return;
        }
        let Some(cur) = modes.iter().find(|m| m.current) else {
            return;
        };
        p.name = name.to_string();
        p.current = (cur.mhz as f64 / 1000.0).round() as i32;
        for m in modes {
            let rate = (m.mhz as f64 / 1000.0).round() as i32;
            if m.w == cur.w && m.h == cur.h {
                p.modes
                    .entry(rate)
                    .or_insert_with(|| format!("{} {} {:.3}", m.w, m.h, m.mhz as f64 / 1000.0));
            }
        }
        let mut keys: Vec<i32> = p.modes.keys().copied().collect();
        keys.sort();
        p.rates = keys;
    };
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("output \"") {
            finish(&mut p, &name, enabled, &modes);
            if let Some((n, tail)) = rest.split_once('"') {
                name = n.to_string();
                enabled = tail.contains("enabled=#true") || tail.contains("enabled=true");
                modes.clear();
            }
        } else if let Some(rest) = line.strip_prefix("mode ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() >= 3 {
                if let (Ok(w), Ok(h), Ok(mhz)) = (
                    parts[0].parse::<i32>(),
                    parts[1].parse::<i32>(),
                    parts[2].parse::<i32>(),
                ) {
                    modes.push(Mode {
                        w,
                        h,
                        mhz,
                        current: rest.contains("current=#true") || rest.contains("current=true"),
                    });
                }
            }
        }
    }
    finish(&mut p, &name, enabled, &modes);
    p
}

fn kde_panel() -> Panel {
    let mut p = Panel::default();
    let json: Value =
        serde_json::from_str(&run_output("kscreen-doctor", &["-j"])).unwrap_or(Value::Null);
    for o in json["outputs"].as_array().into_iter().flatten() {
        let name = o["name"].as_str().unwrap_or("").to_string();
        let is_panel = o["type"].as_str().unwrap_or("").contains("Panel") || built_in_name(&name);
        if !is_panel || !o["enabled"].as_bool().unwrap_or(false) {
            continue;
        }
        let current_id = o["currentModeId"].as_str().unwrap_or("");
        let modes = o["modes"].as_array().cloned().unwrap_or_default();
        let mut cur_size: Option<(f64, f64)> = None;
        let mut cur_rate = 0.0;
        for m in &modes {
            if m["id"].as_str() == Some(current_id) {
                cur_size = Some((
                    m["size"]["width"].as_f64().unwrap_or(0.0),
                    m["size"]["height"].as_f64().unwrap_or(0.0),
                ));
                cur_rate = m["refreshRate"].as_f64().unwrap_or(0.0);
            }
        }
        for m in &modes {
            let size = (
                m["size"]["width"].as_f64().unwrap_or(0.0),
                m["size"]["height"].as_f64().unwrap_or(0.0),
            );
            let rate = m["refreshRate"].as_f64().unwrap_or(0.0).round() as i32;
            if Some(size) == cur_size && !p.modes.contains_key(&rate) {
                p.modes
                    .insert(rate, m["id"].as_str().unwrap_or("").to_string());
            }
        }
        let mut keys: Vec<i32> = p.modes.keys().copied().collect();
        keys.sort();
        p.rates = keys;
        p.current = cur_rate.round() as i32;
        p.name = name;
        break;
    }
    p
}

pub fn built_in_panel() -> Panel {
    if desktop_kind() != "kde" {
        cosmic_panel()
    } else {
        kde_panel()
    }
}

pub fn set_refresh(rate: i32) -> bool {
    let panel = built_in_panel();
    let Some(mode) = panel.modes.get(&rate) else {
        return false;
    };
    if desktop_kind() == "kde" {
        let arg = format!("output.{}.mode.{}", panel.name, mode);
        Command::new("kscreen-doctor")
            .arg(arg)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        let wh: Vec<&str> = mode.split(' ').collect();
        if wh.len() != 3 {
            return false;
        }
        Command::new("cosmic-randr")
            .args([
                "mode",
                panel.name.as_str(),
                wh[0],
                wh[1],
                "--refresh",
                wh[2],
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

pub fn flatpak_fsr_enabled() -> bool {
    if !has_program("flatpak") {
        return false;
    }
    run_output(
        "flatpak",
        &["override", "--user", "--show", "com.valvesoftware.Steam"],
    )
    .contains("WINE_FULLSCREEN_FSR=1")
}

pub fn set_flatpak_fsr(on: bool) -> bool {
    let arg = if on {
        "--env=WINE_FULLSCREEN_FSR=1"
    } else {
        "--unset-env=WINE_FULLSCREEN_FSR"
    };
    Command::new("flatpak")
        .args(["override", "--user", arg, "com.valvesoftware.Steam"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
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
        if area == "flatpak" {
            let home = std::env::var("HOME").unwrap_or_default();
            let flatseal = "com.github.tchx84.Flatseal";
            let installed = Path::new(&format!("/var/lib/flatpak/app/{flatseal}")).exists()
                || Path::new(&format!("{home}/.local/share/flatpak/app/{flatseal}")).exists();
            return installed
                && Command::new("flatpak")
                    .args(["run", flatseal])
                    .spawn()
                    .is_ok();
        }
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

pub fn logout() -> bool {
    if desktop_kind() == "kde" {
        if let Some(conn) = session_connection() {
            if conn
                .call_method(
                    Some("org.kde.Shutdown"),
                    "/Shutdown",
                    Some("org.kde.Shutdown"),
                    "logout",
                    &(),
                )
                .is_ok()
            {
                return true;
            }
        }
    }
    if let Some(conn) = system_connection() {
        return conn
            .call_method(
                Some("org.freedesktop.login1"),
                "/org/freedesktop/login1/session/auto",
                Some("org.freedesktop.login1.Session"),
                "Terminate",
                &(),
            )
            .is_ok();
    }
    false
}
