//! Asima Gaming's state (D69, D87): the device and its live readings, power mode, CPU scheduler,
//! game mode, controllers and tester, handheld controls, the game library and profiles, and the
//! `asimaos-gamingd` calls. Mirrors apps/asimaos-gaming's GamingEngine, ControllerTester and
//! GameLibrary.

use crate::library::{self, GameLibrary, Profile};
use crate::service::{self, ServiceValue};
use crate::sys::{self, Battery, Controller, Device, PowerState, Thermals, Unclaimed};
use crate::tester::Tester;
use serde_json::Value;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

pub const PRESET_WATTS: [(&str, i32); 4] =
    [("silent", 10), ("balanced", 17), ("turbo", 25), ("max", 35)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Gaming,
    Games,
    Controllers,
    Handheld,
    About,
}

impl Page {
    pub fn key(&self) -> &'static str {
        match self {
            Page::Gaming => "gaming",
            Page::Games => "games",
            Page::Controllers => "controllers",
            Page::Handheld => "handheld",
            Page::About => "about",
        }
    }
    pub fn from_key(k: &str) -> Page {
        match k {
            "games" => Page::Games,
            "controllers" => Page::Controllers,
            "handheld" => Page::Handheld,
            "about" => Page::About,
            _ => Page::Gaming,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Dongle {
    pub product: String,
    pub driver: bool,
    pub firmware: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GamingState {
    pub gamemode: bool,
    pub gamemode_clients: i32,
    pub ntsync: bool,
    pub scheduler: String,
    pub scheduler_available: bool,
    pub hybrid: bool,
    pub shader_cache: f64,
    pub steam: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ControllerOptions {
    pub desktop_controls: bool,
    pub rumble: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Handheld {
    pub supported: bool,
    #[allow(dead_code)]
    pub family: String,
    pub preset: String,
    pub tdp: i32,
    pub tdp_min: i32,
    pub tdp_max: i32,
    pub fan: String,
    pub fan_modes: Vec<String>,
    pub refresh: i32,
    pub refresh_options: Vec<i32>,
    pub fsr: bool,
    pub desktop_controls: bool,
    pub rotation_sensor: bool,
    pub controller_name: String,
    pub controller: String,
    pub controller_default: String,
    pub game_mode: bool,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    SwitchGameMode,
    GameModeOn,
    DongleFirmware(String),
}

#[derive(Debug, Clone)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub confirm_text: String,
    pub tone: &'static str,
    pub action: ConfirmAction,
}

#[derive(Debug)]
pub enum ServiceEvent {
    Status(Value),
    Unavailable,
    Failed(String),
    Toast(String, String),
    Library(GameLibrary),
}

pub struct App {
    pub demo: bool,
    pub dark: bool,
    pub page: Page,
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: Instant,
    pub device: Device,
    pub battery: Battery,
    pub thermals: Thermals,
    pub power: PowerState,
    pub gaming: GamingState,
    pub controllers: Vec<Controller>,
    pub unclaimed: Vec<Unclaimed>,
    pub dongles: Vec<Dongle>,
    pub controller_options: ControllerOptions,
    pub handheld: Handheld,
    pub library: GameLibrary,
    pub library_loaded: bool,
    pub library_loading: bool,
    pub selected_controller: String,
    pub editing_game: String,
    pub edit_power: String,
    pub edit_scheduler: String,
    pub confirm: Option<Confirm>,
    pub toast: Option<(String, String)>,
    pub tester: Tester,
    pub service_available: bool,
    status_pending: bool,
    service_tx: Sender<ServiceEvent>,
    service_rx: Receiver<ServiceEvent>,
    live_timer: Instant,
}

impl App {
    pub fn new(demo: bool, dark: bool, page: &str, state: &str) -> Self {
        let (service_tx, service_rx) = channel();
        let mut app = Self {
            demo,
            dark,
            page: Page::from_key(page),
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: Instant::now(),
            device: Device::default(),
            battery: Battery::default(),
            thermals: Thermals::default(),
            power: PowerState::default(),
            gaming: GamingState::default(),
            controllers: Vec::new(),
            unclaimed: Vec::new(),
            dongles: Vec::new(),
            controller_options: ControllerOptions::default(),
            handheld: Handheld::default(),
            library: GameLibrary::default(),
            library_loaded: false,
            library_loading: false,
            selected_controller: String::new(),
            editing_game: String::new(),
            edit_power: String::new(),
            edit_scheduler: String::new(),
            confirm: None,
            toast: None,
            tester: Tester::new(demo),
            service_available: false,
            status_pending: false,
            service_tx,
            service_rx,
            live_timer: Instant::now(),
        };
        if demo {
            app.load_demo();
            if state.split('-').any(|s| s == "laptop") {
                app.set_demo_device("laptop");
            }
            app.library = library::demo();
            app.library_loaded = true;
        } else {
            app.load_system();
            app.spawn_status_query();
            if app.page == Page::Games {
                app.read_library();
            }
        }
        if app.page == Page::Controllers {
            app.on_page_entered();
        }
        app
    }

    pub fn game_mode_available(&self) -> bool {
        self.demo || std::path::Path::new("/usr/lib/asimaos/asimaos-game-session").exists()
    }

    pub fn palette(&self) -> asimaos_ui::Palette {
        if self.dark {
            asimaos_ui::Palette::dark()
        } else {
            asimaos_ui::Palette::light()
        }
    }

    // ─────────────────────────────────────────────────────────────── demo

    fn load_demo(&mut self) {
        self.device = Device {
            model: "ASUS ROG Ally X".into(),
            kind: "handheld".into(),
            type_label: "Handheld".into(),
            handheld_family: "ally".into(),
            vendor: "ASUSTeK".into(),
            cpu: "AMD Ryzen Z1 Extreme".into(),
            cores: 8,
            threads: 16,
            memory: 25_769_803_776.0,
            gpus: vec![sys::Gpu {
                name: "AMD Radeon 780M".into(),
                vendor: "".into(),
                driver: "amdgpu".into(),
                primary: true,
            }],
            bios: "RC72LA.309".into(),
            os: "Asima OS 2026.11.15.1".into(),
            kernel: "Linux 7.3.4-arch1-1".into(),
        };
        self.battery = Battery {
            present: true,
            percent: 78,
            status: "Discharging".into(),
            time_text: "3 h 10 min left".into(),
            power_w: 14.2,
            health: 96,
            cycles: 142.0,
            design_wh: 80.0,
            full_wh: 76.8,
        };
        self.thermals = Thermals {
            cpu: 61.0,
            gpu: 58.0,
            ssd: 44.0,
            battery: 33.0,
            fans: vec![
                sys::Fan {
                    label: "Left fan".into(),
                    rpm: 3150.0,
                },
                sys::Fan {
                    label: "Right fan".into(),
                    rpm: 3020.0,
                },
            ],
        };
        self.power = PowerState {
            available: true,
            profile: "balanced".into(),
            service: String::new(),
            path: String::new(),
        };
        self.gaming = GamingState {
            gamemode: true,
            gamemode_clients: 1,
            ntsync: true,
            scheduler: "lavd".into(),
            scheduler_available: true,
            hybrid: false,
            shader_cache: 3.1e9,
            steam: true,
        };
        self.controllers = vec![
            Controller {
                path: "/dev/input/event12".into(),
                name: "ROG Ally X built-in controls".into(),
                kind: "builtin".into(),
                bus: "builtin".into(),
                ..Default::default()
            },
            Controller {
                path: "/dev/input/event21".into(),
                name: "DualSense Wireless Controller".into(),
                kind: "playstation".into(),
                bus: "bluetooth".into(),
                battery: 64,
                charging: false,
                ..Default::default()
            },
            Controller {
                path: "/dev/input/event23".into(),
                name: "Xbox Wireless Controller".into(),
                kind: "xbox".into(),
                bus: "bluetooth".into(),
                battery: 90,
                charging: false,
                ..Default::default()
            },
        ];
        self.controller_options = ControllerOptions {
            desktop_controls: true,
            rumble: 80,
        };
        self.handheld = Handheld {
            supported: true,
            family: "ally".into(),
            preset: "balanced".into(),
            tdp: 17,
            tdp_min: 7,
            tdp_max: 35,
            fan: "auto".into(),
            fan_modes: vec!["auto".into(), "max".into()],
            refresh: 120,
            refresh_options: vec![60, 120],
            fsr: false,
            desktop_controls: true,
            rotation_sensor: true,
            controller_name: "ASUS ROG Ally X".into(),
            controller: "deck".into(),
            controller_default: "xbox-elite".into(),
            game_mode: false,
        };
    }

    fn set_demo_device(&mut self, kind: &str) {
        if !self.demo || kind != "laptop" {
            return;
        }
        self.device = Device {
            model: "Lenovo ThinkPad X1 Carbon Gen 13".into(),
            kind: "laptop".into(),
            type_label: "Laptop".into(),
            handheld_family: String::new(),
            vendor: "LENOVO".into(),
            cpu: "Intel Core Ultra 7 258V".into(),
            cores: 8,
            threads: 8,
            memory: 34_359_738_368.0,
            gpus: vec![sys::Gpu {
                name: "Intel Arc 140V".into(),
                vendor: "".into(),
                driver: "xe".into(),
                primary: true,
            }],
            bios: "N4AET52W".into(),
            os: "Asima OS 2026.11.15.1".into(),
            kernel: "Linux 7.3.4-arch1-1".into(),
        };
        self.battery = Battery {
            present: true,
            percent: 64,
            status: "Discharging".into(),
            time_text: "9 h 40 min left".into(),
            power_w: 5.1,
            health: 98,
            cycles: 61.0,
            design_wh: 57.0,
            full_wh: 55.9,
        };
        self.thermals = Thermals {
            cpu: 47.0,
            gpu: 0.0,
            ssd: 38.0,
            battery: 31.0,
            fans: vec![sys::Fan {
                label: "Fan".into(),
                rpm: 2400.0,
            }],
        };
        self.gaming.gamemode_clients = 0;
        self.gaming.scheduler = "bpfland".into();
        self.controllers = vec![Controller {
            path: "/dev/input/event23".into(),
            name: "Xbox Wireless Controller".into(),
            kind: "xbox".into(),
            bus: "bluetooth".into(),
            battery: 90,
            charging: false,
            ..Default::default()
        }];
        self.handheld = Handheld::default();
        self.selected_controller.clear();
        self.tester.stop();
    }

    // ─────────────────────────────────────────────────────────────── this computer

    fn load_system(&mut self) {
        self.device = sys::device();
        self.battery = sys::battery();
        self.thermals = sys::thermals();
        self.controllers = sys::controllers();
        self.unclaimed = sys::unclaimed_gamepads();
        let (scheduler, scheduler_available) = sys::scx_state();
        let (gamemode, gamemode_clients) = sys::gamemode_clients();
        self.gaming = GamingState {
            gamemode,
            gamemode_clients,
            ntsync: std::path::Path::new("/dev/ntsync").exists(),
            scheduler,
            scheduler_available,
            hybrid: sys::hybrid_gpu(),
            shader_cache: -1.0,
            steam: sys::steam_installed(),
        };
        let desktop_controls = sys::desktop_controls_enabled();
        self.controller_options = ControllerOptions {
            desktop_controls,
            rumble: 80,
        };
        let panel = sys::built_in_panel();
        let rotation_sensor = std::fs::read_dir("/sys/bus/iio/devices")
            .map(|rd| {
                rd.flatten()
                    .any(|e| e.file_name().to_string_lossy().starts_with("iio:device"))
            })
            .unwrap_or(false);
        self.handheld = Handheld {
            supported: self.device.kind == "handheld",
            family: self.device.handheld_family.clone(),
            preset: String::new(),
            tdp: 15,
            tdp_min: 5,
            tdp_max: 30,
            fan: "auto".into(),
            fan_modes: Vec::new(),
            refresh: panel.current,
            refresh_options: panel.rates,
            fsr: sys::flatpak_fsr_enabled(),
            desktop_controls,
            rotation_sensor,
            controller_name: String::new(),
            controller: String::new(),
            controller_default: String::new(),
            game_mode: false,
        };
        self.power = sys::power_read();
    }

    fn read_live(&mut self) {
        if self.demo {
            return;
        }
        self.battery = sys::battery();
        self.thermals = sys::thermals();
        let before = self.selected_controller.clone();
        self.controllers = sys::controllers();
        self.unclaimed = sys::unclaimed_gamepads();
        if self.page == Page::Controllers
            && !self.tester.active
            && (!before.is_empty() && !self.controllers.iter().any(|c| c.path == before))
        {
            self.selected_controller.clear();
            self.ensure_selected_controller();
        }
    }

    fn spawn_status_query(&mut self) {
        if self.status_pending {
            return;
        }
        self.status_pending = true;
        let tx = self.service_tx.clone();
        std::thread::spawn(move || match service::status() {
            Ok(v) => {
                let _ = tx.send(ServiceEvent::Status(v));
            }
            Err(_) => {
                let _ = tx.send(ServiceEvent::Unavailable);
            }
        });
    }

    fn apply_service_status(&mut self, s: &Value) {
        self.service_available = true;
        self.status_pending = false;
        let dev = &s["device"];
        if let Some(tdp) = dev["tdp"].as_object() {
            if !tdp.is_empty() {
                if let Some(v) = tdp.get("min").and_then(|v| v.as_i64()) {
                    self.handheld.tdp_min = v as i32;
                }
                if let Some(v) = tdp.get("max").and_then(|v| v.as_i64()) {
                    self.handheld.tdp_max = v as i32;
                }
                if let Some(v) = tdp.get("current").and_then(|v| v.as_i64()) {
                    self.handheld.tdp = v as i32;
                }
            }
        }
        let fan = &dev["fan"];
        self.handheld.fan_modes = fan["modes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(o) = fan.as_object() {
            if !o.is_empty() {
                if let Some(cur) = o.get("current").and_then(|v| v.as_str()) {
                    self.handheld.fan = cur.to_string();
                }
            }
        }
        let user = std::env::var("USER").unwrap_or_default();
        self.handheld.game_mode = dev["gameMode"].as_str() == Some(user.as_str());
        if let Some(n) = dev["rumble"].as_i64() {
            self.controller_options.rumble = n as i32;
        }
        self.dongles = s["dongles"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|d| Dongle {
                        product: d["product"].as_str().unwrap_or("").to_string(),
                        driver: d["driver"].as_bool().unwrap_or(false),
                        firmware: d["firmware"].as_bool().unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let controller = &s["controller"];
        if let Some(o) = controller.as_object() {
            self.handheld.controller_name = o["name"].as_str().unwrap_or("").to_string();
            self.handheld.controller = o["controller"].as_str().unwrap_or("").to_string();
            self.handheld.controller_default = o["default"].as_str().unwrap_or("").to_string();
        } else {
            self.handheld.controller_name.clear();
            self.handheld.controller.clear();
            self.handheld.controller_default.clear();
        }
    }

    pub fn drain_service_events(&mut self) {
        let mut events = Vec::new();
        while let Ok(ev) = self.service_rx.try_recv() {
            events.push(ev);
        }
        for ev in events {
            match ev {
                ServiceEvent::Status(v) => self.apply_service_status(&v),
                ServiceEvent::Unavailable => {
                    self.service_available = false;
                    self.status_pending = false;
                }
                ServiceEvent::Failed(message) => {
                    self.status_pending = false;
                    self.toast = Some((message, "warn".into()));
                }
                ServiceEvent::Toast(message, tone) => {
                    self.toast = Some((message, tone));
                }
                ServiceEvent::Library(lib) => {
                    self.library = lib;
                    self.library_ready();
                }
            }
        }
    }

    fn library_ready(&mut self) {
        self.library_loaded = true;
        self.library_loading = false;
    }

    fn needs_service(&mut self, what: &str) {
        self.toast = Some((
            format!(
                "{what} needs the Asima Gaming service (asimaos-gamingd), which isn't available on this computer."
            ),
            "info".into(),
        ));
    }

    fn service_set_async(&self, area: &str, key: &str, value: ServiceValue) {
        let tx = self.service_tx.clone();
        let area = area.to_string();
        let key = key.to_string();
        std::thread::spawn(move || {
            let result = service::set(&area, &key, &value);
            if let Err(e) = result {
                let _ = tx.send(ServiceEvent::Failed(e));
            }
            if let Ok(v) = service::status() {
                let _ = tx.send(ServiceEvent::Status(v));
            }
        });
    }

    // ─────────────────────────────────────────────────────────────── actions

    pub fn set_power_profile(&mut self, profile: &str) {
        if self.demo {
            self.power.profile = profile.to_string();
            return;
        }
        if let Err(error) = sys::power_set(&self.power, profile) {
            self.toast = Some((error, "warn".into()));
        }
        self.power = sys::power_read();
    }

    pub fn set(&mut self, area: &str, key: &str, value: ServiceValue) {
        if !matches!(area, "handheld" | "gaming" | "controllers") {
            return;
        }
        if !self.demo {
            if key == "fsr" {
                let on = matches!(value, ServiceValue::Bool(true));
                if !sys::set_flatpak_fsr(on) {
                    self.toast = Some((
                        "Couldn't change the FSR setting for Steam.".into(),
                        "error".into(),
                    ));
                    return;
                }
            } else if key == "refresh" {
                let rate = match &value {
                    ServiceValue::Int(n) => *n,
                    ServiceValue::Str(s) => s.parse().unwrap_or(0),
                    _ => 0,
                };
                if !sys::set_refresh(rate) {
                    self.toast = Some(("Couldn't change the refresh rate.".into(), "error".into()));
                    return;
                }
            } else if area == "controllers" && key == "dongleFirmware" {
                let ServiceValue::Str(pid) = value.clone() else {
                    return;
                };
                if !self.service_available {
                    self.needs_service("Changing this setting");
                    return;
                }
                self.toast = Some((
                    "Downloading the adapter's firmware from Microsoft…".into(),
                    "info".into(),
                ));
                let tx = self.service_tx.clone();
                std::thread::spawn(move || {
                    match service::set("controllers", "dongleFirmware", &ServiceValue::Str(pid)) {
                        Ok(_) => {
                            let _ = tx.send(ServiceEvent::Toast(
                                "The adapter has its firmware. Turn your controller on to pair it."
                                    .into(),
                                "ok".into(),
                            ));
                        }
                        Err(e) => {
                            let _ = tx.send(ServiceEvent::Failed(e));
                        }
                    }
                    if let Ok(v) = service::status() {
                        let _ = tx.send(ServiceEvent::Status(v));
                    }
                });
                return;
            } else if area == "handheld" && key == "controller" {
                if !self.service_available {
                    self.needs_service("Changing this setting");
                    return;
                }
                self.service_set_async(area, key, value.clone());
            } else if key == "gameMode" {
                if !self.service_available {
                    self.needs_service("Changing this setting");
                    return;
                }
                let on = matches!(value, ServiceValue::Bool(true));
                self.service_set_async("gaming", "gameMode", ServiceValue::Bool(on));
            } else if key == "fan" || (area == "controllers" && key == "rumble") {
                if !self.service_available {
                    self.needs_service("Changing this setting");
                    return;
                }
                if key == "fan" {
                    let ServiceValue::Str(mode) = value.clone() else {
                        return;
                    };
                    self.service_set_async(area, key, ServiceValue::Str(mode));
                } else {
                    let ServiceValue::Int(pct) = value.clone() else {
                        return;
                    };
                    self.service_set_async(area, key, ServiceValue::Int(pct));
                }
            } else if area == "handheld" && (key == "tdp" || key == "preset") {
                if !self.service_available {
                    self.needs_service("Changing this setting");
                    return;
                }
                let raw = if key == "tdp" {
                    let ServiceValue::Int(n) = value.clone() else {
                        return;
                    };
                    n
                } else {
                    let ServiceValue::Str(name) = value.clone() else {
                        return;
                    };
                    PRESET_WATTS
                        .iter()
                        .find(|(id, _)| *id == name)
                        .map(|(_, w)| *w)
                        .unwrap_or(17)
                };
                let lo = self.handheld.tdp_min;
                let hi = self.handheld.tdp_max.max(lo);
                let w = raw.clamp(lo, hi);
                self.service_set_async("handheld", "tdp", ServiceValue::Int(w));
            } else if key == "desktopControls" {
                let on = matches!(value, ServiceValue::Bool(true));
                if !sys::set_desktop_controls(on) {
                    self.toast = Some((
                        "Couldn't change the controller setting.".into(),
                        "error".into(),
                    ));
                    return;
                }
                self.controller_options.desktop_controls = on;
                self.handheld.desktop_controls = on;
            } else if area == "gaming" && key == "scheduler" {
                if !self.service_available {
                    self.needs_service("Changing this setting");
                    return;
                }
                let ServiceValue::Str(name) = value.clone() else {
                    return;
                };
                self.service_set_async(area, key, ServiceValue::Str(name));
            } else {
                self.needs_service("Changing this setting");
                return;
            }
        }
        match (area, key) {
            ("gaming", "scheduler") => {
                if let ServiceValue::Str(s) = &value {
                    self.gaming.scheduler = s.clone();
                }
            }
            ("handheld", "gameMode") => {
                if let ServiceValue::Bool(b) = value {
                    self.handheld.game_mode = b;
                }
            }
            ("handheld", "controller") => {
                if let ServiceValue::Str(s) = value {
                    self.handheld.controller = s;
                }
            }
            ("handheld", "fan") => {
                if let ServiceValue::Str(s) = value {
                    self.handheld.fan = s;
                }
            }
            ("handheld", "fsr") => {
                if let ServiceValue::Bool(b) = value {
                    self.handheld.fsr = b;
                }
            }
            ("handheld", "refresh") => {
                if let ServiceValue::Int(n) = value {
                    self.handheld.refresh = n;
                }
            }
            ("handheld", "desktopControls") | ("controllers", "desktopControls") => {
                if let ServiceValue::Bool(b) = value {
                    self.controller_options.desktop_controls = b;
                    self.handheld.desktop_controls = b;
                }
            }
            ("controllers", "rumble") => {
                if let ServiceValue::Int(n) = value {
                    self.controller_options.rumble = n;
                }
            }
            ("handheld", "preset") => {
                if let ServiceValue::Str(s) = value {
                    let watts = PRESET_WATTS
                        .iter()
                        .find(|(id, _)| *id == s)
                        .map(|(_, w)| *w)
                        .unwrap_or(self.handheld.tdp);
                    self.handheld.preset = s;
                    self.handheld.tdp = watts;
                }
            }
            ("handheld", "tdp") => {
                if let ServiceValue::Int(n) = value {
                    self.handheld.tdp = n;
                    self.handheld.preset.clear();
                }
            }
            _ => {}
        }
    }

    pub fn switch_to_game_mode(&mut self) {
        if self.demo {
            self.toast = Some((
                "Signs out, then starts Steam in game mode.".into(),
                "info".into(),
            ));
            return;
        }
        if !self.service_available {
            self.needs_service("Game mode");
            return;
        }
        let tx = self.service_tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = service::set("gaming", "switchToGameMode", &ServiceValue::Bool(true)) {
                let _ = tx.send(ServiceEvent::Failed(e));
                if let Ok(v) = service::status() {
                    let _ = tx.send(ServiceEvent::Status(v));
                }
                return;
            }
            if !sys::logout() {
                let _ = tx.send(ServiceEvent::Toast(
                    "Game mode is ready: sign out to start it.".into(),
                    "info".into(),
                ));
            }
            if let Ok(v) = service::status() {
                let _ = tx.send(ServiceEvent::Status(v));
            }
        });
    }

    pub fn open_display_settings(&mut self) {
        if self.demo || !sys::open_settings("displays") {
            self.toast = Some(("Opens the display settings.".into(), "info".into()));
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
        let opened = !self.demo
            && !parts.is_empty()
            && Command::new(parts[0]).args(&parts[1..]).spawn().is_ok();
        if !opened {
            self.toast = Some((format!("Opens {first}."), "info".into()));
        }
    }

    pub fn read_library(&mut self) {
        if self.demo {
            self.library = library::demo();
            self.library_ready();
            return;
        }
        if self.library_loading {
            return;
        }
        self.library_loading = true;
        let tx = self.service_tx.clone();
        std::thread::spawn(move || {
            let lib = library::read();
            let _ = tx.send(ServiceEvent::Library(lib));
        });
    }

    pub fn set_game_profile(&mut self, id: &str, name: &str, power: &str, scheduler: &str) {
        if !self.demo && !library::save_profile(id, name, power, scheduler) {
            self.toast = Some(("The profile couldn't be saved.".into(), "warn".into()));
            return;
        }
        if !self.demo {
            let _ = Command::new("systemctl")
                .args(["--user", "start", "asimaos-game-profiles.service"])
                .spawn();
        }
        for g in &mut self.library.games {
            if g.id == id {
                g.profile = if power.is_empty() && scheduler.is_empty() {
                    Profile::default()
                } else {
                    Profile {
                        power: power.to_string(),
                        scheduler: scheduler.to_string(),
                    }
                };
            }
        }
        self.toast = Some((
            format!("Saved. It applies from the next time {name} starts."),
            "ok".into(),
        ));
    }

    // ─────────────────────────────────────────────────────────────── pages

    pub fn on_page_entered(&mut self) {
        if self.page == Page::Games {
            self.read_library();
        }
        if self.page == Page::Controllers {
            self.ensure_selected_controller();
            if self.demo && !self.tester.active {
                if let Some(c) = self.current_controller().cloned() {
                    let _ = self.tester.start(&c.path, &c.kind);
                }
            }
        }
    }

    pub fn go(&mut self, page: Page) {
        if self.page == Page::Controllers && page != Page::Controllers {
            self.tester.stop();
        }
        self.page = page;
        self.on_page_entered();
    }

    fn ensure_selected_controller(&mut self) {
        if self.controllers.is_empty() {
            self.selected_controller.clear();
            return;
        }
        if self.selected_controller.is_empty()
            || !self
                .controllers
                .iter()
                .any(|c| c.path == self.selected_controller)
        {
            self.selected_controller = self.controllers[0].path.clone();
        }
    }

    pub fn current_controller(&self) -> Option<&Controller> {
        self.controllers
            .iter()
            .find(|c| c.path == self.selected_controller)
    }

    pub fn select_controller(&mut self, path: &str) {
        self.selected_controller = path.to_string();
        if self.tester.active {
            if let Some(c) = self.current_controller().cloned() {
                if let Err(e) = self.tester.start(&c.path, &c.kind) {
                    self.toast = Some((e, "warn".into()));
                }
            }
        }
    }

    pub fn start_test(&mut self) {
        let Some(c) = self.current_controller().cloned() else {
            return;
        };
        if let Err(e) = self.tester.start(&c.path, &c.kind) {
            self.toast = Some((e, "warn".into()));
        }
    }

    pub fn stop_test(&mut self) {
        self.tester.stop();
    }

    pub fn rumble(&mut self, path: &str, milliseconds: i32) {
        match self.tester.rumble(path, milliseconds) {
            Ok(true) => {
                self.toast = Some((
                    if self.demo {
                        "Demo: the controller would rumble now.".into()
                    } else {
                        "Rumbling for half a second.".into()
                    },
                    "info".into(),
                ));
            }
            Ok(false) => {}
            Err(msg) => self.toast = Some((msg, "warn".into())),
        }
    }

    // ─────────────────────────────────────────────────────────────── confirms

    pub fn ask_switch_game_mode(&mut self) {
        self.confirm = Some(Confirm {
            title: "Switch to game mode?".into(),
            text: "You are signed out of the desktop, then Steam starts on the whole screen. Save your work first: open apps close.".into(),
            confirm_text: "Switch to game mode".into(),
            tone: "accent",
            action: ConfirmAction::SwitchGameMode,
        });
    }

    pub fn ask_game_mode_on(&mut self) {
        self.confirm = Some(Confirm {
            title: "Start in game mode?".into(),
            text: "This device then signs you in by itself, straight into Steam. Anyone who turns it on can play and use your Steam account.".into(),
            confirm_text: "Start in game mode".into(),
            tone: "warn",
            action: ConfirmAction::GameModeOn,
        });
    }

    pub fn ask_dongle_firmware(&mut self, product: &str) {
        self.confirm = Some(Confirm {
            title: "Download the adapter's firmware?".into(),
            text: "It comes from Microsoft's Windows Update, under Microsoft's terms of use (microsoft.com/legal/terms-of-use). Asima Gaming checks it, then starts the adapter again.".into(),
            confirm_text: "Download".into(),
            tone: "accent",
            action: ConfirmAction::DongleFirmware(product.to_string()),
        });
    }

    pub fn confirm_yes(&mut self) {
        let Some(c) = self.confirm.take() else {
            return;
        };
        match c.action {
            ConfirmAction::SwitchGameMode => self.switch_to_game_mode(),
            ConfirmAction::GameModeOn => self.set("handheld", "gameMode", ServiceValue::Bool(true)),
            ConfirmAction::DongleFirmware(product) => {
                self.set("controllers", "dongleFirmware", ServiceValue::Str(product))
            }
        }
    }

    // ─────────────────────────────────────────────────────────────── tick

    pub fn on_tick(&mut self) {
        self.drain_service_events();
        if self.live_timer.elapsed() >= Duration::from_millis(3000) {
            self.live_timer = Instant::now();
            if !self.demo {
                self.read_live();
                if self.service_available && !self.status_pending {
                    self.spawn_status_query();
                }
            }
        }
        if let Some(err) = self.tester.poll() {
            if !err.is_empty() {
                self.toast = Some((err, "warn".into()));
            }
        }
    }
}

#[allow(dead_code)]
fn _assert_send(_: &Sender<ServiceEvent>, _: &Receiver<ServiceEvent>) {}
