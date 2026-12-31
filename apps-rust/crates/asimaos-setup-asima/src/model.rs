//! Asima Setup's state (D69, D87): the apps it offers from Flathub, the ready-made containers,
//! device-support packs, Asima Hub, the sign-in switch, and the shared App Center engine running
//! the set-ups and their queue.

use asimaos_appcenter::{Action, Engine, Item, JobPlan, JobView, KindInfo};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

pub struct AppEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub page: &'static str,
    pub desktop: &'static str,
    pub needs: &'static str,
}

pub const APPS: &[AppEntry] = &[
    AppEntry {
        id: "com.valvesoftware.Steam",
        name: "Steam",
        summary: "The biggest PC game store, with Proton for Windows games; game mode needs it",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.heroicgameslauncher.hgl",
        name: "Heroic Games Launcher",
        summary: "Your Epic, GOG and Amazon games",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "net.lutris.Lutris",
        name: "Lutris",
        summary: "Every game in one library: Windows, emulators and native",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "net.davidotek.pupgui2",
        name: "ProtonUp-Qt",
        summary: "Other Proton and Wine versions for Steam and the launchers",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.discordapp.Discord",
        name: "Discord",
        summary: "Voice, video and text chat with your friends",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.obsproject.Studio",
        name: "OBS Studio",
        summary: "Record and stream your games",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.prismlauncher.PrismLauncher",
        name: "Prism Launcher",
        summary: "Minecraft, with mods and many versions side by side",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.libretro.RetroArch",
        name: "RetroArch",
        summary: "Classic consoles' games, one app for every emulator",
        page: "gaming",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.github.Faugus.faugus-launcher",
        name: "Faugus Launcher",
        summary: "Windows programs and games, with Proton",
        page: "windows",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.visualstudio.code",
        name: "Visual Studio Code",
        summary: "Microsoft's code editor, with its extensions",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.vscodium.codium",
        name: "VSCodium",
        summary: "Visual Studio Code without Microsoft's tracking",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "dev.zed.Zed",
        name: "Zed",
        summary: "A fast code editor, for working together",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.jetbrains.IntelliJ-IDEA-Community",
        name: "IntelliJ IDEA Community",
        summary: "Java and Kotlin, by JetBrains",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.jetbrains.PyCharm-Community",
        name: "PyCharm Community",
        summary: "Python, by JetBrains",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.google.AndroidStudio",
        name: "Android Studio",
        summary: "Android apps, with Google's tools",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.github.shiftey.Desktop",
        name: "GitHub Desktop",
        summary: "Git and GitHub without the command line",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.gnome.meld",
        name: "Meld",
        summary: "Compare and merge files and folders",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.dbeaver.DBeaverCommunity",
        name: "DBeaver Community",
        summary: "Every database in one app",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.getpostman.Postman",
        name: "Postman",
        summary: "Try and test web APIs",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.podman_desktop.PodmanDesktop",
        name: "Podman Desktop",
        summary: "Containers, images and pods, in windows",
        page: "development",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.ranfdev.DistroShelf",
        name: "DistroShelf",
        summary: "Your Distrobox containers: make, open, upgrade and remove them",
        page: "containers",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.virt_manager.virt-manager",
        name: "Virtual Machine Manager",
        summary: "Virtual machines with QEMU and KVM (virt-manager)",
        page: "machines",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.jeffser.Alpaca",
        name: "Alpaca",
        summary: "Chat with AI models that run on this computer (Ollama)",
        page: "ai",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.gpt4all.gpt4all",
        name: "GPT4All",
        summary: "AI chat that runs here, and talks with your documents",
        page: "ai",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.github.qwersyk.Newelle",
        name: "Newelle",
        summary: "An AI assistant for your desktop, local models or online ones",
        page: "ai",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "net.mkiol.SpeechNote",
        name: "Speech Note",
        summary: "Speech to text, text to speech and translation, offline",
        page: "ai",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.upscayl.Upscayl",
        name: "Upscayl",
        summary: "Enlarge photos and pictures with AI",
        page: "ai",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.libreoffice.LibreOffice",
        name: "LibreOffice",
        summary: "Documents, spreadsheets and presentations; opens Microsoft Office files",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.onlyoffice.desktopeditors",
        name: "ONLYOFFICE",
        summary: "Office files that look as they do in Microsoft Office",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.mozilla.Thunderbird",
        name: "Thunderbird",
        summary: "Email, calendars and contacts",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.kde.okular",
        name: "Okular",
        summary: "PDFs and e-books: read, fill in, sign and annotate",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "md.obsidian.Obsidian",
        name: "Obsidian",
        summary: "Notes that link to each other, in plain files",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "net.cozic.joplin_desktop",
        name: "Joplin",
        summary: "Notes and to-do lists, synced the way you choose",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.github.xournalpp.xournalpp",
        name: "Xournal++",
        summary: "Handwritten notes and drawing on PDFs, with a pen",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.zotero.Zotero",
        name: "Zotero",
        summary: "Collect, cite and share your sources",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.calibre_ebook.calibre",
        name: "calibre",
        summary: "Your e-book library, and e-readers",
        page: "office",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.kde.gcompris",
        name: "GCompris",
        summary: "More than 100 learning games for children aged 2 to 10",
        page: "kids",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.tuxpaint.Tuxpaint",
        name: "Tux Paint",
        summary: "Drawing for children, with sounds and stamps",
        page: "kids",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.learningequality.Kolibri",
        name: "Kolibri",
        summary: "Free school lessons and books, offline",
        page: "kids",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.kde.ktuberling",
        name: "KTuberling",
        summary: "Dress up a potato: a game for small children",
        page: "kids",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "net.supertuxkart.SuperTuxKart",
        name: "SuperTuxKart",
        summary: "Kart racing for the whole family",
        page: "kids",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.luanti.luanti",
        name: "Luanti",
        summary: "Build worlds of blocks, alone or together (formerly Minetest)",
        page: "kids",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.gnome.World.PikaBackup",
        name: "Pika Backup",
        summary: "Backups of your files to a drive or a server, on a schedule",
        page: "maintenance",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.missioncenter.MissionCenter",
        name: "Mission Center",
        summary: "The processor, memory, disks, network and graphics, live",
        page: "maintenance",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.github.flattool.Warehouse",
        name: "Warehouse",
        summary: "Flatpak apps: their versions, leftovers and data",
        page: "maintenance",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "com.github.tchx84.Flatseal",
        name: "Flatseal",
        summary: "What each Flatpak app may reach: files, devices, the network",
        page: "maintenance",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "org.kde.filelight",
        name: "Filelight",
        summary: "What fills your disk, as rings to click through",
        page: "maintenance",
        desktop: "kde",
        needs: "",
    },
    AppEntry {
        id: "org.gnome.baobab",
        name: "Disk Usage Analyzer",
        summary: "What fills your disk, folder by folder",
        page: "maintenance",
        desktop: "cosmic",
        needs: "",
    },
    AppEntry {
        id: "org.gnome.Firmware",
        name: "Firmware",
        summary: "Firmware updates for this computer's devices (fwupd)",
        page: "maintenance",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "io.github.thetumultuousunicornofdarkness.cpu-x",
        name: "CPU-X",
        summary: "What's inside: the processor, memory, graphics and board",
        page: "maintenance",
        desktop: "",
        needs: "",
    },
    AppEntry {
        id: "hu.irl.cameractrls",
        name: "Cameractrls",
        summary: "The camera's brightness, focus and exposure",
        page: "maintenance",
        desktop: "",
        needs: "camera",
    },
    AppEntry {
        id: "org.openrgb.OpenRGB",
        name: "OpenRGB",
        summary: "The RGB lights of keyboards, mice, fans and memory",
        page: "maintenance",
        desktop: "",
        needs: "rgb",
    },
];

pub struct TemplateDef {
    pub id: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub packages: &'static str,
}

pub const TEMPLATES: &[TemplateDef] = &[
    TemplateDef { id: "python-data", title: "Python and data", detail: "Python, uv, NumPy, pandas, Matplotlib, SciPy, scikit-learn, JupyterLab", packages: "python python-pip uv python-numpy python-pandas python-matplotlib python-scipy python-scikit-learn jupyterlab" },
    TemplateDef { id: "web", title: "Web", detail: "Node.js, npm, pnpm, Yarn", packages: "nodejs npm pnpm yarn git" },
    TemplateDef { id: "cpp", title: "C and C++", detail: "GCC, Clang, CMake, Meson, Ninja, GDB, LLDB, Valgrind", packages: "base-devel gcc clang cmake meson ninja gdb lldb valgrind pkgconf git" },
    TemplateDef { id: "rust", title: "Rust", detail: "rustup (stable Rust and Cargo), the C tools crates need", packages: "rustup base-devel git" },
    TemplateDef { id: "go", title: "Go", detail: "Go, gopls, Delve", packages: "go gopls delve git" },
    TemplateDef { id: "java", title: "Java", detail: "OpenJDK, Maven, Gradle", packages: "jdk-openjdk maven gradle git" },
];

pub const ARCH_IMAGE: &str = "docker.io/library/archlinux:latest";

#[derive(Debug, Clone, Default)]
pub struct SetupApp {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub page: String,
    pub installed: bool,
    pub needs: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct Template {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub containers: Vec<String>,
    pub making: String,
    pub error: String,
}

#[derive(Debug, Clone, Default)]
pub struct DevicePack {
    pub id: String,
    pub title: String,
    pub summary: String,
    #[allow(dead_code)]
    pub size: f64,
    pub detected: bool,
    #[allow(dead_code)]
    pub device: String,
    pub installed: bool,
    pub available: bool,
}

pub enum SetupEvent {
    Container {
        template_id: String,
        name: String,
        ok: bool,
        reason: String,
    },
    Pack {
        id: String,
        add: bool,
        error: Option<String>,
    },
}

pub struct App {
    pub demo: bool,
    pub dark: bool,
    pub desktop: String,
    pub page: String,
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: Instant,
    pub ac: Engine,
    pub apps: Vec<SetupApp>,
    pub device_packs: Vec<DevicePack>,
    pub show_at_sign_in: bool,
    pub hub_installed: bool,
    pub containers: Vec<String>,
    pub making: HashMap<String, String>,
    pub errors: HashMap<String, String>,
    pub demo_installed: HashSet<String>,
    pub demo_show: bool,
    pub toast: Option<(String, String)>,
    pub quit: bool,
    pub window_visible: bool,
    pub initial_set_up: String,
    events_tx: Sender<SetupEvent>,
    events_rx: Receiver<SetupEvent>,
    last_refresh: Instant,
    pub refresh_tick: u64,
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn cache_dir() -> String {
    std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.cache", home()))
}

fn config_dir() -> String {
    std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.config", home()))
}

fn share_dir() -> String {
    std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.local/share", home()))
}

fn desktop_kind() -> &'static str {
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

fn has_program(name: &str) -> bool {
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .any(|d| std::path::Path::new(d).join(name).is_file())
}

fn hardware_reason(needs: &str, demo: bool) -> String {
    if needs.is_empty() {
        return String::new();
    }
    if demo {
        return if needs == "camera" {
            "This computer has a camera".into()
        } else {
            "RGB-lit devices are connected".into()
        };
    }
    if needs == "camera" {
        let has = std::fs::read_dir("/sys/class/video4linux")
            .map(|rd| {
                rd.flatten()
                    .any(|e| e.file_name().to_string_lossy().starts_with("video"))
            })
            .unwrap_or(false);
        return if has {
            "This computer has a camera".into()
        } else {
            String::new()
        };
    }
    if needs == "rgb" {
        let vendors = [
            "1b1c", "1532", "1038", "0b05", "1e71", "2516", "1e7d", "0951", "03f0", "1462", "048d",
            "2433",
        ];
        if let Ok(rd) = std::fs::read_dir("/sys/bus/usb/devices") {
            for e in rd.flatten() {
                if let Ok(v) = std::fs::read_to_string(e.path().join("idVendor")) {
                    if vendors.contains(&v.trim().to_lowercase().as_str()) {
                        return "RGB-lit devices are connected".into();
                    }
                }
            }
        }
        let board = std::fs::read_to_string("/sys/class/dmi/id/board_vendor")
            .unwrap_or_default()
            .to_lowercase();
        let chassis: i32 = std::fs::read_to_string("/sys/class/dmi/id/chassis_type")
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(0);
        if (3..=7).contains(&chassis)
            && ["asus", "micro-star", "gigabyte", "asrock", "nzxt"]
                .iter()
                .any(|m| board.contains(m))
        {
            return "Its board can light RGB parts".into();
        }
    }
    String::new()
}

fn autostart_file() -> String {
    format!(
        "{}/autostart/io.github.asimaos.SetupAsima.desktop",
        config_dir()
    )
}

fn last_error(log: &str) -> String {
    let Ok(text) = std::fs::read_to_string(log) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for raw in text.split(['\r', '\n']) {
        let cleaned = strip_ansi(raw).trim().to_string();
        if !cleaned.is_empty() {
            lines.push(cleaned);
        }
    }
    let bad = [
        "error",
        "failed",
        "denied",
        "cannot",
        "can't",
        "unable",
        "not found",
        "no space",
    ];
    for l in lines.iter().rev() {
        let lower = l.to_lowercase();
        if bad.iter().any(|b| lower.contains(b)) {
            return l.chars().take(220).collect();
        }
    }
    lines
        .last()
        .map(|l| l.chars().take(220).collect())
        .unwrap_or_default()
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl App {
    pub fn new(demo: bool, dark: bool, page: &str, set_up_kind: &str, state: &str) -> Self {
        let desktop = desktop_kind().to_string();
        let (events_tx, events_rx) = channel();
        let mut ac = Engine::new(demo, false);
        ac.set_set_up_here(true);
        let norm_page = normalize_page(page, &desktop);
        let mut app = Self {
            demo,
            dark,
            desktop,
            page: norm_page,
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: Instant::now(),
            ac,
            apps: Vec::new(),
            device_packs: Vec::new(),
            show_at_sign_in: true,
            hub_installed: false,
            containers: Vec::new(),
            making: HashMap::new(),
            errors: HashMap::new(),
            demo_installed: HashSet::new(),
            demo_show: true,
            toast: None,
            quit: false,
            window_visible: true,
            initial_set_up: set_up_kind.to_string(),
            events_tx,
            events_rx,
            last_refresh: Instant::now() - Duration::from_secs(5),
            refresh_tick: 0,
        };
        if !set_up_kind.is_empty() {
            app.page = page_for(set_up_kind).to_string();
        }
        if app.demo {
            app.demo_installed
                .insert("io.missioncenter.MissionCenter".into());
            app.demo_installed
                .insert("org.libreoffice.LibreOffice".into());
            app.containers = vec!["python-data".into()];
            app.device_packs = vec![
                DevicePack {
                    id: "asus".into(),
                    title: "ASUS laptops and ROG handhelds".into(),
                    summary:
                        "Fan curves, power profiles and keyboard controls (ROG Control Center)."
                            .into(),
                    size: 4_200_000.0,
                    detected: true,
                    device: "ASUSTeK COMPUTER INC.".into(),
                    installed: false,
                    available: true,
                },
                DevicePack {
                    id: "printing".into(),
                    title: "Printers and scanners".into(),
                    summary: "Drivers and tools for USB and network printers and scanners.".into(),
                    size: 86_000_000.0,
                    detected: false,
                    device: String::new(),
                    installed: false,
                    available: true,
                },
            ];
        } else {
            app.read_containers();
            app.read_device_packs();
        }
        app.refresh_apps();
        app.show_at_sign_in = app.read_show_at_sign_in();
        app.hub_installed = app.installed("io.github.asimaos.Hub");
        if state == "demo" {
            // No separate sample states in the Qt app besides data; kept for CLI parity.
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

    pub fn kind(&self, id: &str) -> Option<KindInfo> {
        self.ac.kinds().into_iter().find(|k| k.id == id)
    }

    pub fn job(&self) -> JobView {
        self.ac.job()
    }

    pub fn pending(&self) -> &HashMap<String, String> {
        &self.ac.pending
    }

    pub fn installed(&self, id: &str) -> bool {
        if self.demo {
            return self.demo_installed.contains(id);
        }
        std::path::Path::new(&format!("/var/lib/flatpak/app/{id}")).exists()
            || std::path::Path::new(&format!("{}/flatpak/app/{id}", share_dir())).exists()
    }

    pub fn refresh_apps(&mut self) {
        let demo = self.demo;
        let here = if self.desktop == "kde" {
            "kde"
        } else if self.desktop == "cosmic" {
            "cosmic"
        } else {
            "other"
        };
        let mut apps = Vec::new();
        for a in APPS {
            if !a.desktop.is_empty() && a.desktop != here {
                continue;
            }
            apps.push(SetupApp {
                id: a.id.into(),
                name: a.name.into(),
                summary: a.summary.into(),
                page: a.page.into(),
                installed: self.installed(a.id),
                needs: a.needs.into(),
                reason: hardware_reason(a.needs, demo),
            });
        }
        self.apps = apps;
        self.hub_installed = self.installed("io.github.asimaos.Hub");
    }

    pub fn templates(&self) -> Vec<Template> {
        let mut out = Vec::new();
        for t in TEMPLATES {
            let prefix = format!("{}-", t.id);
            let containers: Vec<String> = self
                .containers
                .iter()
                .filter(|c| *c == &t.id.to_string() || c.starts_with(&prefix))
                .cloned()
                .collect();
            out.push(Template {
                id: t.id.into(),
                title: t.title.into(),
                detail: t.detail.into(),
                containers,
                making: self.making.get(t.id).cloned().unwrap_or_default(),
                error: self.errors.get(t.id).cloned().unwrap_or_default(),
            });
        }
        out
    }

    pub fn containers_ready(&self) -> bool {
        self.demo || (has_program("distrobox") && has_program("podman"))
    }

    fn read_containers(&mut self) {
        self.containers = Command::new("podman")
            .args(["ps", "-a", "--format", "{{.Names}}"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| l.trim().to_string())
                    .collect()
            })
            .unwrap_or_default();
    }

    fn free_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 2;
        while self.containers.contains(&name) {
            name = format!("{base}-{n}");
            n += 1;
        }
        name
    }

    pub fn create_container(&mut self, template_id: &str) {
        let Some(t) = TEMPLATES.iter().find(|t| t.id == template_id) else {
            return;
        };
        if self.making.contains_key(template_id) {
            self.toast = Some(("It's being made already.".into(), "info".into()));
            return;
        }
        let name = self.free_name(template_id);
        if self.demo {
            self.containers.push(name.clone());
            self.toast = Some((
                format!("\"{name}\" is ready. Its tools are installed the first time you open it."),
                "ok".into(),
            ));
            return;
        }
        if !self.containers_ready() {
            self.toast = Some((
                "Distrobox or Podman is missing from this system.".into(),
                "error".into(),
            ));
            return;
        }
        self.making.insert(template_id.into(), name.clone());
        self.errors.remove(template_id);
        let dir = format!("{}/containers", cache_dir());
        let _ = std::fs::create_dir_all(&dir);
        let log = format!("{dir}/{name}.log");
        let tx = self.events_tx.clone();
        let tid = template_id.to_string();
        let name2 = name.clone();
        let log2 = log.clone();
        let packages = t.packages.to_string();
        let image = ARCH_IMAGE.to_string();
        std::thread::spawn(move || {
            let mut cmd = Command::new("distrobox");
            cmd.args([
                "create",
                "--yes",
                "--name",
                &name2,
                "--image",
                &image,
                "--additional-packages",
                &packages,
            ])
            .stdin(Stdio::null());
            if let Ok(file) = std::fs::File::create(&log2) {
                if let Ok(err) = file.try_clone() {
                    cmd.stderr(Stdio::from(err));
                }
                cmd.stdout(Stdio::from(file));
            }
            let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
            let reason = if ok { String::new() } else { last_error(&log2) };
            let _ = tx.send(SetupEvent::Container {
                template_id: tid,
                name: name2,
                ok,
                reason,
            });
        });
        self.toast = Some((
            format!(
                "Making \"{name}\"… the first container downloads Arch Linux once (about 150 MB)."
            ),
            "info".into(),
        ));
        let _ = log;
    }

    fn handle_event(&mut self, ev: SetupEvent) {
        match ev {
            SetupEvent::Container {
                template_id,
                name,
                ok,
                reason,
            } => {
                self.making.remove(&template_id);
                self.read_containers();
                if ok {
                    self.toast = Some((
                        format!(
                            "\"{name}\" is ready. Its tools are installed the first time you open it."
                        ),
                        "ok".into(),
                    ));
                } else {
                    let why = if reason.is_empty() {
                        format!(
                            "Distrobox stopped without saying why ({}/containers/{name}.log).",
                            cache_dir()
                        )
                    } else {
                        reason
                    };
                    self.errors.insert(template_id, why.clone());
                    self.toast = Some((
                        format!("\"{name}\" couldn't be made: {why}"),
                        "error".into(),
                    ));
                }
            }
            SetupEvent::Pack { id, add, error } => {
                self.read_device_packs();
                let title = self
                    .device_packs
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.title.clone())
                    .unwrap_or_else(|| id.clone());
                match error {
                    Some(e) => {
                        let msg = if add {
                            format!("{title} couldn't be added: {e}")
                        } else {
                            format!("{title} couldn't be removed: {e}")
                        };
                        self.toast = Some((msg, "error".into()));
                    }
                    None => {
                        self.toast = Some((
                            if add {
                                format!("{title} is added.")
                            } else {
                                format!("{title} is removed.")
                            },
                            "ok".into(),
                        ));
                    }
                }
            }
        }
    }

    pub fn open_container(&mut self, name: &str) {
        let opened =
            !self.demo && open_terminal(&["distrobox".into(), "enter".into(), name.into()], true);
        if !opened {
            self.toast = Some((
                format!("Opens a terminal inside \"{name}\"."),
                "info".into(),
            ));
        }
    }

    pub fn open_settings(&mut self, area: &str) {
        let opened = !self.demo && open_settings(area);
        if !opened {
            self.toast = Some(("Opens the desktop's settings.".into(), "info".into()));
        }
    }

    pub fn open_manager(&mut self, page: &str) {
        let opened = !self.demo
            && Command::new("asimaos-manager")
                .args(["--page", page])
                .spawn()
                .is_ok();
        if !opened {
            self.toast = Some(("Opens Asima OS Manager.".into(), "info".into()));
        }
    }

    pub fn open_app_center(&mut self, page: &str) {
        let opened = !self.demo
            && Command::new("asimaos-appcenter")
                .args(["--page", page])
                .spawn()
                .is_ok();
        if !opened {
            self.toast = Some(("Opens Asima App Center.".into(), "info".into()));
        }
    }

    pub fn get_app(&mut self, id: &str) {
        let Some(app) = self.apps.iter().find(|a| a.id == id).cloned() else {
            return;
        };
        if self.demo {
            self.demo_installed.insert(id.to_string());
            self.refresh_apps();
            self.toast = Some((format!("{} is installed.", app.name), "ok".into()));
            return;
        }
        let item = Item::new("flatpak", id, &app.name, &app.summary, "", "");
        self.ac.install(&item);
    }

    pub fn open_app(&mut self, id: &str) {
        let opened = !self.demo && Command::new("flatpak").args(["run", id]).spawn().is_ok();
        if !opened {
            self.toast = Some(("Opens the app.".into(), "info".into()));
        }
    }

    pub fn get_hub(&mut self) {
        if self.hub_installed {
            self.open_hub();
            return;
        }
        if self.demo {
            self.toast = Some(("Getting Asima Hub…".into(), "info".into()));
            return;
        }
        self.ac.get_asima_hub();
        self.toast = Some(("Getting Asima Hub…".into(), "info".into()));
    }

    pub fn open_hub(&mut self) {
        let opened = !self.demo
            && Command::new("flatpak")
                .args(["run", "io.github.asimaos.Hub"])
                .spawn()
                .is_ok();
        if !opened {
            self.toast = Some(("Opens Asima Hub.".into(), "info".into()));
        }
    }

    fn read_show_at_sign_in(&self) -> bool {
        if self.demo {
            return self.demo_show;
        }
        std::fs::read_to_string(autostart_file())
            .map(|s| !s.contains("Hidden=true"))
            .unwrap_or(true)
    }

    pub fn set_show_at_sign_in(&mut self, on: bool) {
        if on == self.show_at_sign_in {
            return;
        }
        if self.demo {
            self.demo_show = on;
            self.show_at_sign_in = on;
        } else if on {
            let _ = std::fs::remove_file(autostart_file());
            self.show_at_sign_in = true;
        } else {
            let path = autostart_file();
            if let Some(parent) = std::path::Path::new(&path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match std::fs::write(
                &path,
                "[Desktop Entry]\nType=Application\nName=Asima Setup\nExec=asimaos-setup-asima --autostart\nHidden=true\n",
            ) {
                Ok(_) => self.show_at_sign_in = false,
                Err(_) => {
                    self.toast = Some(("That couldn't be saved.".into(), "error".into()));
                    return;
                }
            }
        }
        self.toast = Some((
            if on {
                "Asima Setup opens at sign-in again.".into()
            } else {
                "Asima Setup won't open at sign-in. It's in the app menu whenever you need it."
                    .into()
            },
            "ok".into(),
        ));
    }

    pub fn read_device_packs(&mut self) {
        if self.demo {
            return;
        }
        let text =
            asimaos_appcenter::sysbus::call_maintenance("DevicePacks", None).unwrap_or_default();
        let mut out = Vec::new();
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            for p in v["packs"].as_array().into_iter().flatten() {
                out.push(DevicePack {
                    id: p["id"].as_str().unwrap_or("").to_string(),
                    title: p["title"].as_str().unwrap_or("").to_string(),
                    summary: p["summary"].as_str().unwrap_or("").to_string(),
                    size: p["size"].as_f64().unwrap_or(0.0),
                    detected: p["detected"].as_bool().unwrap_or(false),
                    device: p["device"].as_str().unwrap_or("").to_string(),
                    installed: p["installed"].as_bool().unwrap_or(false),
                    available: p["available"].as_bool().unwrap_or(false),
                });
            }
        }
        self.device_packs = out;
    }

    fn pack_title(&self, id: &str) -> String {
        self.device_packs
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.title.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn install_device_pack(&mut self, id: &str) {
        if self.demo {
            for p in &mut self.device_packs {
                if p.id == id {
                    p.installed = true;
                }
            }
            let title = self.pack_title(id);
            self.toast = Some((format!("{title} is added."), "ok".into()));
            return;
        }
        let title = self.pack_title(id);
        let tx = self.events_tx.clone();
        let id2 = id.to_string();
        std::thread::spawn(move || {
            let error =
                asimaos_appcenter::sysbus::call_maintenance("InstallDevicePack", Some(&id2)).err();
            let _ = tx.send(SetupEvent::Pack {
                id: id2,
                add: true,
                error,
            });
        });
        self.toast = Some((format!("Adding {title}…"), "info".into()));
    }

    pub fn remove_device_pack(&mut self, id: &str) {
        if self.demo {
            for p in &mut self.device_packs {
                if p.id == id {
                    p.installed = false;
                }
            }
            let title = self.pack_title(id);
            self.toast = Some((format!("{title} is removed."), "ok".into()));
            return;
        }
        let tx = self.events_tx.clone();
        let id2 = id.to_string();
        std::thread::spawn(move || {
            let error =
                asimaos_appcenter::sysbus::call_maintenance("RemoveDevicePack", Some(&id2)).err();
            let _ = tx.send(SetupEvent::Pack {
                id: id2,
                add: false,
                error,
            });
        });
    }

    pub fn set_up(&mut self, kind: &str) {
        self.ac.set_up(kind);
    }

    pub fn tool(&mut self, kind: &str, tool: &str) {
        self.ac.tool(kind, tool);
    }

    pub fn cancel_pending(&mut self, key: &str) {
        self.ac.cancel_pending(key);
    }

    pub fn cancel_job(&mut self, index: usize) {
        self.ac.cancel(index);
    }

    pub fn notify(&self, title: &str, message: &str) {
        if self.demo {
            return;
        }
        let _ = Command::new("notify-send")
            .args(["-a", "Asima Setup", title, message])
            .spawn();
    }

    pub fn on_tick(&mut self) {
        self.ac.poll();
        for (msg, tone) in self.ac.take_toasts() {
            self.toast = Some((msg, tone));
        }
        let finished = self.ac.take_finished();
        for (title, message, _ok) in finished {
            if !self.window_visible {
                self.notify(&title, &message);
            }
            self.read_containers();
            self.read_device_packs();
            self.refresh_apps();
        }
        if !self.window_visible && !self.job().busy {
            self.quit = true;
        }
        let mut evs = Vec::new();
        while let Ok(ev) = self.events_rx.try_recv() {
            evs.push(ev);
        }
        for ev in evs {
            self.handle_event(ev);
        }
        if self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.last_refresh = Instant::now();
            self.refresh_apps();
            self.refresh_tick += 1;
        }
        if !self.initial_set_up.is_empty() {
            let kind = std::mem::take(&mut self.initial_set_up);
            self.set_up(&kind);
        }
    }
}

pub fn page_for(kind: &str) -> &'static str {
    match kind {
        "android" => "android",
        "windows" => "windows",
        "containers" => "containers",
        _ => "tools",
    }
}

pub fn normalize_page(page: &str, desktop: &str) -> String {
    match page {
        "look" | "design" => {
            if desktop == "cosmic" {
                "start".into()
            } else {
                "design".into()
            }
        }
        "more" => "maintenance".into(),
        other => other.to_string(),
    }
}

pub fn welcome_here() -> bool {
    if let Ok(cmdline) = std::fs::read_to_string("/proc/cmdline") {
        if cmdline.split_whitespace().any(|s| s == "asimaos.live") {
            return false;
        }
    }
    let uid = unsafe { libc::getuid() };
    if uid < 1000 || std::env::var("USER").unwrap_or_default() == "asimaos-setup" {
        return false;
    }
    let session = format!(
        "{} {}",
        std::env::var("XDG_SESSION_DESKTOP").unwrap_or_default(),
        std::env::var("DESKTOP_SESSION").unwrap_or_default()
    )
    .to_lowercase();
    if session.contains("gamescope") || session.contains("game-mode") {
        return false;
    }
    desktop_kind() != "other"
}

fn open_terminal(args: &[String], keep_open: bool) -> bool {
    let cosmic = desktop_kind() == "cosmic";
    let mut order: Vec<&str> = if cosmic {
        vec!["cosmic-term", "konsole"]
    } else {
        vec!["konsole", "cosmic-term"]
    };
    order.push("xterm");
    for term in order {
        let found = std::env::var("PATH")
            .unwrap_or_default()
            .split(':')
            .any(|d| std::path::Path::new(d).join(term).is_file());
        if !found {
            continue;
        }
        let mut cmd = Command::new(term);
        if keep_open && term == "konsole" {
            cmd.arg("--noclose");
        }
        if keep_open && term != "konsole" {
            cmd.args([
                "-e",
                "sh",
                "-c",
                "\"$@\"; echo; read -r -p 'Press Enter to close. ' _",
                "sh",
            ]);
            cmd.args(args);
        } else {
            cmd.arg("-e");
            cmd.args(args);
        }
        if cmd.stdin(Stdio::null()).spawn().is_ok() {
            return true;
        }
    }
    false
}

fn open_settings(area: &str) -> bool {
    let kind = desktop_kind();
    if kind == "kde" && area.starts_with("kcm_") {
        return Command::new("systemsettings").arg(area).spawn().is_ok();
    }
    let mapped = match area {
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
        let page = match mapped {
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
    let module = match mapped {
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

#[allow(dead_code)]
fn _unused(_: &JobPlan, _: &Action) {}
