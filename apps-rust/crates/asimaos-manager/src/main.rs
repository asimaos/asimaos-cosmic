//! Asima OS Manager for Asima OS Cosmic (D69, D87): this computer and its system in one app,
//! with the device pages (power, display, sign-in, hardware, Shield), the system pages (health,
//! versions, snapshots, changes, security, reset) and the host pages (disk use, graphics card
//! for virtual machines, ports). The same pages and service contracts as the Qt app it replaces:
//!
//!   asimaos-manager [--page PAGE] [--demo] [--theme system|light|dark] [--state DEMO]
//!                   [--trouble VERSION] [--size WxH] [--screenshot FILE] [--delay MS]

mod engines;
mod model;
mod service;
mod sys;
mod view;

use iced::window;
use iced::{Size, Subscription, Task};
use model::{App, ConfirmAction, Page};
use std::path::Path;
use std::time::{Duration, Instant};
use view::Message;

struct Args {
    demo: bool,
    theme: String,
    page: String,
    state: String,
    trouble: Option<String>,
    size: Option<(f32, f32)>,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        page: "home".into(),
        state: String::new(),
        trouble: None,
        size: None,
        screenshot: None,
        delay: 1800,
    };
    let mut i = 0;
    let value = |args: &[String], i: &mut usize| -> String {
        *i += 1;
        args.get(*i).cloned().unwrap_or_default()
    };
    while i < args.len() {
        match args[i].as_str() {
            "--demo" => a.demo = true,
            "--theme" => a.theme = value(&args, &mut i),
            "--page" => a.page = value(&args, &mut i),
            "--state" => a.state = value(&args, &mut i),
            "--trouble" => {
                let v = value(&args, &mut i);
                if !v.is_empty() {
                    a.trouble = Some(v);
                }
            }
            "--size" => {
                let s = value(&args, &mut i);
                if let Some((w, h)) = s.split_once('x') {
                    if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                        a.size = Some((w, h));
                    }
                }
            }
            "--screenshot" => {
                let s = value(&args, &mut i);
                if !s.is_empty() {
                    a.screenshot = Some(std::path::PathBuf::from(s));
                }
            }
            "--delay" => a.delay = value(&args, &mut i).parse().unwrap_or(1800),
            "--version" => {
                println!("asimaos-manager {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima OS Manager: this computer and its system in one app.\n\
                     Usage: asimaos-manager [--page PAGE] [--demo] [--theme system|light|dark]\n\
                     \x20                      [--state DEMO] [--trouble VERSION] [--size WxH]\n\
                     \x20                      [--screenshot FILE] [--delay MS]\n\
                     Pages: home, overview, health, versions, snapshots, changes, power, display,\n\
                     hardware, storage, security, biometrics, shield, ports, reset, about"
                );
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }
    a
}

fn is_dark(theme: &str) -> bool {
    match theme {
        "dark" => true,
        "light" => false,
        _ => std::env::var("XDG_CURRENT_DESKTOP")
            .map(|d| d.to_lowercase().contains("cosmic") || d.to_lowercase().contains("kde"))
            .unwrap_or(false),
    }
}

fn theme(app: &App) -> iced::Theme {
    app.palette().theme()
}

fn subscription(app: &App) -> Subscription<Message> {
    let mut subs: Vec<Subscription<Message>> = vec![
        iced::time::every(Duration::from_millis(120)).map(|_| Message::Tick),
        window::close_requests().map(Message::CloseRequested),
    ];
    if app.screenshot.is_some() && !app.screenshot_done {
        subs.push(iced::time::every(Duration::from_millis(150)).map(|_| Message::ScreenshotTick));
    }
    if app.toast.is_some() {
        subs.push(iced::time::every(Duration::from_millis(3800)).map(|_| Message::DismissToast));
    }
    Subscription::batch(subs)
}

fn screenshot_tick(app: &mut App, path: Option<std::path::PathBuf>) -> Task<Message> {
    if path.is_none() || app.screenshot_done {
        return Task::none();
    }
    if (app.started.elapsed().as_millis() as u64) < app.delay_ms {
        return Task::none();
    }
    app.screenshot_done = true;
    let path = path.unwrap();
    iced::window::oldest().and_then(move |id| {
        let path = path.clone();
        iced::window::screenshot(id).then(move |shot| {
            let (w, h) = (shot.size.width, shot.size.height);
            if let Some(img) = image::RgbaImage::from_raw(w, h, shot.rgba.to_vec()) {
                let _ = img.save(&path);
            }
            Task::done(Message::ScreenshotSaved)
        })
    })
}

fn pick_file() -> Option<String> {
    let probes: [(&str, &[&str]); 3] = [
        ("zenity", &["--file-selection"]),
        ("kdialog", &["--getopenfilename"]),
        ("qarma", &["--file-selection"]),
    ];
    for (prog, args) in probes {
        if let Ok(out) = std::process::Command::new(prog).args(args).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
            return None;
        }
    }
    None
}

fn navigate(app: &mut App, key: &str) {
    app.page = Page::from_key(key);
    app.on_page_entered();
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Tick => {
            app.on_tick();
            if app.quit {
                return iced::exit();
            }
            Task::none()
        }
        Message::Navigate(key) => {
            navigate(app, key);
            Task::none()
        }
        Message::OpenSettings(module) => {
            app.open_settings(module);
            Task::none()
        }
        Message::OpenApp(command) => {
            app.open_app(command);
            Task::none()
        }
        Message::PowerProfile(p) => {
            app.set_power_profile(p);
            Task::none()
        }
        Message::ShieldZone(zone, for_network) => {
            let current = app
                .shield
                .networks
                .iter()
                .find(|n| {
                    Some(n.uuid.as_str()) == app.pwd_inputs.get("shield-uuid").map(|s| s.as_str())
                })
                .or_else(|| app.shield.networks.first())
                .map(|n| (n.uuid.clone(), n.name.clone()));
            if zone == "open" {
                let (uuid, name) = match (&current, for_network) {
                    (Some((u, n)), true) if app.pwd_inputs.contains_key("shield-uuid") => {
                        (u.clone(), n.clone())
                    }
                    _ => (String::new(), String::new()),
                };
                if for_network {
                    app.pwd_inputs.insert("shield-uuid", uuid);
                } else {
                    app.pwd_inputs.remove("shield-uuid");
                }
                let text = if for_network && !name.is_empty() {
                    format!("Every device on {name} can then reach every service on this computer, including ones you didn't mean to share.")
                } else {
                    "Every device on a network without its own zone can then reach every service on this computer.".into()
                };
                app.ask(
                    ConfirmAction::ShieldZone("open".into()),
                    "Stop nothing on this network?",
                    &text,
                    "Stop nothing",
                    "warn",
                );
            } else if for_network {
                let uuid = current.map(|(u, _)| u).unwrap_or_default();
                app.pwd_inputs.insert("shield-uuid", uuid);
                app.set_shield(
                    "networkZone",
                    &format!("{} {zone}", app.pwd_inputs["shield-uuid"]),
                );
            } else {
                app.pwd_inputs.remove("shield-uuid");
                app.set_shield("zone", zone);
            }
            Task::none()
        }
        Message::ChooseShieldNetwork(uuid) => {
            app.pwd_inputs.insert("shield-uuid", uuid);
            Task::none()
        }
        Message::ForgetNetwork(uuid) => {
            app.set_shield("forget", &uuid);
            Task::none()
        }
        Message::KillSwitch(on) => {
            app.set_shield("killSwitch", if on { "true" } else { "false" });
            Task::none()
        }
        Message::KbdLight(level) => {
            app.set_keyboard_light(level);
            Task::none()
        }
        Message::MonitorBrightness(name, value) => {
            app.set_monitor_brightness(&name, value);
            Task::none()
        }
        Message::BioToggle(key, on) => {
            app.set_biometrics(key, on);
            Task::none()
        }
        Message::StartFanControl => {
            app.start_fan_control();
            Task::none()
        }
        Message::OpenFanControl => {
            app.open_fan_control();
            Task::none()
        }
        Message::CopyReport => {
            app.copy_report();
            let text = app.clipboard_text();
            iced::clipboard::write(text)
        }
        Message::ReadPorts => {
            app.read_ports();
            Task::none()
        }
        Message::HostOpenUrl(url) => {
            app.host_open_url(&url);
            Task::none()
        }
        Message::SetStorageLimit(area, gb) => {
            app.set_storage_limit(&area, gb);
            Task::none()
        }
        Message::FreeUpHost => {
            app.free_up_space_host();
            Task::none()
        }
        Message::KeepGpu(address) => {
            let name = app
                .passthrough
                .gpus
                .iter()
                .find(|g| g.address == address)
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "this graphics card".into());
            app.ask(
                ConfirmAction::KeepGpu(address),
                &format!("Keep {name} for virtual machines?"),
                "From the next start Asima OS leaves this card alone, and virtual machines can have it (in Virtual Machine Manager: Add Hardware, PCI Host Device). Monitors connected to it go dark until a virtual machine uses it. The IOMMU is switched on with a signed boot add-on.",
                "Keep it",
                "accent",
            );
            Task::none()
        }
        Message::ReleaseGpu(_address, slot) => {
            app.passthrough.kept = slot;
            app.release_gpu();
            Task::none()
        }
        Message::FingerChoice(id) => {
            app.finger_choice = id;
            Task::none()
        }
        Message::FingerEnroll => {
            let enrolled = app.finger.enrolled.clone();
            let finger = if !app.finger_choice.is_empty() && !enrolled.contains(&app.finger_choice)
            {
                app.finger_choice.clone()
            } else {
                engines::FINGERS
                    .iter()
                    .find(|(id, _)| !enrolled.contains(&id.to_string()))
                    .map(|(id, _)| (*id).to_string())
                    .unwrap_or_else(|| "right-index-finger".into())
            };
            app.finger_enroll(&finger);
            Task::none()
        }
        Message::FingerCancel => {
            app.finger_cancel();
            Task::none()
        }
        Message::FingerRemoveAll => {
            app.ask(
                ConfirmAction::FingerprintRemoveAll,
                "Remove all fingerprints?",
                "You'll sign in with your password until you add a finger again.",
                "Remove",
                "error",
            );
            Task::none()
        }
        Message::FaceEnroll => {
            app.face_enroll();
            Task::none()
        }
        Message::FaceCancel => {
            app.face_cancel();
            Task::none()
        }
        Message::FaceRemoveAll => {
            app.ask(
                ConfirmAction::FaceRemoveAll,
                "Remove face sign-in?",
                "Your face models are deleted from this device. You can set it up again any time.",
                "Remove",
                "error",
            );
            Task::none()
        }
        Message::RunHealthCheck => {
            app.run_health_check();
            Task::none()
        }
        Message::ClearCrashes => {
            app.ask(
                ConfirmAction::ClearCrashes,
                "Clear the record of failed starts and crashes?",
                "They are forgotten here and in the problem report. Nothing else changes; a new failure is recorded again.",
                "Clear",
                "warn",
            );
            Task::none()
        }
        Message::MakeReport => {
            app.make_report();
            Task::none()
        }
        Message::SaveReport(path) => {
            app.save_report(&path);
            Task::none()
        }
        Message::CopyText(text) => {
            app.copy_text(&text);
            iced::clipboard::write(text)
        }
        Message::RevertChange(path) => {
            app.ask(
                ConfirmAction::RevertChange(path.clone()),
                &format!("Restore {path}?"),
                "Your change to this file is undone. Asima OS applies it at the next start, so nothing breaks while you work.",
                "Restore",
                "accent",
            );
            Task::none()
        }
        Message::SelectChange(path) => {
            app.pwd_inputs.insert("change-selected", path.clone());
            if let Some(c) = app.changes.iter().find(|c| c.path == path) {
                if !c.secret && c.diff.is_empty() && !app.demo {
                    engines::request_etc_diff(app.tx_clone(), path);
                }
            }
            Task::none()
        }
        Message::ResetSettings => {
            app.ask(
                ConfirmAction::ResetSettings,
                "Reset settings and restart?",
                "The computer restarts now and comes back with the default settings; your desktop's settings are reset for you only. Your old settings are kept in a folder, so nothing is lost. Save your work first.",
                "Reset and restart",
                "warn",
            );
            Task::none()
        }
        Message::SnapshotNow => {
            app.snapshot_now();
            Task::none()
        }
        Message::DeleteSnapshot(id) => {
            let (kind, when) = app
                .snapshots
                .iter()
                .find(|s| s.id == id)
                .map(|s| (s.kind.clone(), s.when.clone()))
                .unwrap_or_default();
            let text = if kind == "update" {
                format!(
                    "The snapshot from before the update to {} is deleted for good. Your files and the system stay as they are now.",
                    id.split('/').nth(1).unwrap_or("")
                )
            } else {
                format!(
                    "The snapshot of {when} is deleted for good, with the settings kept with it. Your files stay as they are now."
                )
            };
            app.ask(
                ConfirmAction::DeleteSnapshot(id),
                "Delete this snapshot?",
                &text,
                "Delete",
                "warn",
            );
            Task::none()
        }
        Message::CleanUpSnapshots => {
            app.ask(
                ConfirmAction::CleanUpSnapshots,
                "Delete the old snapshots?",
                "Only the newest snapshot of your files and the one from before the newest update stay. The others are deleted for good, and the space they hold is free again.",
                "Clean up",
                "warn",
            );
            Task::none()
        }
        Message::OpenSnapshots => {
            app.open_snapshots();
            Task::none()
        }
        Message::RestoreFiles(folder) => {
            if folder.is_empty() {
                return Task::none();
            }
            if let Some(picked) = pick_file() {
                app.restore_snapshot(vec![format!("{folder}/{picked}")]);
            }
            Task::none()
        }
        Message::SnapshotSchedule(s) => {
            app.set_snapshot_schedule(s);
            Task::none()
        }
        Message::MaintenanceWindow(w) => {
            app.set_maintenance_window(w);
            Task::none()
        }
        Message::StartVersionOnce(v) => {
            app.start_version_once(&v);
            Task::none()
        }
        Message::MakeVersionCurrent(v) => {
            app.ask(
                ConfirmAction::MakeVersionCurrent(v.clone()),
                &format!("Go back to {v}?"),
                &format!(
                    "{v} becomes the current version and starts from the next start. Restart afterwards."
                ),
                "Go back",
                "accent",
            );
            Task::none()
        }
        Message::TryVersionAgain(v) => {
            app.ask(
                ConfirmAction::TryVersionAgain(v.clone()),
                &format!("Try {v} again?"),
                &format!(
                    "It gets five new tries from the next start. If it doesn't finish starting again, your computer starts {} by itself.",
                    model::display_version_pub(
                        app.start_menu["running"].as_str().unwrap_or("")
                    )
                ),
                "Try again",
                "accent",
            );
            Task::none()
        }
        Message::SetStartMenuShown(shown) => {
            app.set_start_menu_shown(shown);
            Task::none()
        }
        Message::MoveStartOrder(place, delta) => {
            let mut order: Vec<String> = app.start_menu["order"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .filter(|v: &Vec<String>| !v.is_empty())
                .unwrap_or_else(|| vec!["current".into(), "backup".into(), "rescue".into()]);
            if let Some(pos) = order.iter().position(|p| p == &place) {
                let target = pos as i32 + delta;
                if target >= 0 && (target as usize) < order.len() {
                    order.swap(pos, target as usize);
                    app.set_start_order(order);
                }
            }
            Task::none()
        }
        Message::ShareUpdate(_path) => {
            if app.demo {
                app.share_update("");
            } else if let Some(path) = pick_file() {
                app.share_update(&path);
            }
            Task::none()
        }
        Message::StopSharing => {
            app.stop_sharing();
            Task::none()
        }
        Message::FindOnNetwork => {
            app.find_on_network();
            Task::none()
        }
        Message::GetFromNetwork(url, file) => {
            app.get_from_network(&url, &file);
            Task::none()
        }
        Message::FindRescueSticks => {
            app.find_rescue_sticks();
            Task::none()
        }
        Message::MakeRescueStick(device) => {
            let name = device.clone();
            app.ask(
                ConfirmAction::MakeRescueStick(device),
                &format!("Erase {name}?"),
                "Everything on this USB stick is deleted, then Asima Rescue is put on it. This takes a minute or two.",
                "Erase and make",
                "warn",
            );
            Task::none()
        }
        Message::RestartNow => {
            app.ask(
                ConfirmAction::RestartNow,
                "Restart now?",
                "Save your work first. The computer restarts and comes back as usual.",
                "Restart",
                "accent",
            );
            Task::none()
        }
        Message::RestartFirmware => {
            app.ask(
                ConfirmAction::RestartFirmware,
                "Restart into the firmware settings?",
                "Look for “Secure Boot” (often under Boot or Security), set it to Enabled, then save and exit.",
                "Restart",
                "accent",
            );
            Task::none()
        }
        Message::CancelKeyApproval => {
            app.cancel_key_approval();
            Task::none()
        }
        Message::CancelRetireKeys => {
            app.cancel_retire_keys();
            Task::none()
        }
        Message::CancelKeyChanges => {
            app.cancel_key_changes();
            Task::none()
        }
        Message::KeysResultSeen => {
            app.keys_result_seen();
            Task::none()
        }
        Message::ApproveKey => {
            app.approve_key();
            Task::none()
        }
        Message::EnrollTpm => {
            app.ask_with_secret(
                ConfirmAction::EnrollTpm,
                "Set up automatic unlock",
                "Type your disk passphrase once. It is set up at the next start (type the passphrase then); from the start after, this computer unlocks the disk by itself.",
                "Set up",
                "accent",
                "Disk passphrase or recovery key",
                false,
                4,
                false,
            );
            Task::none()
        }
        Message::EnrollTpmPin => {
            app.ask_with_secret(
                ConfirmAction::EnrollTpmPin,
                "Use a PIN at every start?",
                "It is set up at the next start (type the passphrase then); from the start after, you type this PIN instead of the passphrase. Any characters work; digits are easiest. After a few wrong PINs the chip waits a while before it tries again; your passphrase and recovery key always work.",
                "Set up",
                "accent",
                "Disk passphrase or recovery key",
                true,
                4,
                false,
            );
            Task::none()
        }
        Message::RemoveTpm => {
            app.ask(
                ConfirmAction::RemoveTpm,
                "Turn off automatic unlock?",
                "The disk will ask for your passphrase at every start.",
                "Turn off",
                "accent",
            );
            Task::none()
        }
        Message::ChangePassphrase => {
            app.ask_with_secret(
                ConfirmAction::ChangePassphrase,
                "Change the disk passphrase",
                "It is made at the next start, before anything else runs: type the old one then, the new one from the start after. Both are typed with this computer's start-up keyboard layout. Choosing a keyboard switches this session's keyboard to it now, so the new passphrase is typed the way it will be at every start. Your recovery key keeps working.",
                "Change",
                "accent",
                "Current passphrase or recovery key",
                true,
                8,
                true,
            );
            Task::none()
        }
        Message::NewRecoveryKey => {
            app.ask_with_secret(
                ConfirmAction::NewRecoveryKey,
                "Make a new recovery key?",
                "The new key is shown once: write it down. It opens the disk from the next start, when the old one stops working.",
                "Make a new key",
                "accent",
                "Disk passphrase",
                false,
                4,
                false,
            );
            Task::none()
        }
        Message::DoneKeyWritten => {
            app.demo_new_key.clear();
            app.confirm_new_secret.clear();
            Task::none()
        }
        Message::PrepareOwnKeys => {
            app.ask(
                ConfirmAction::OwnKeysPrepare,
                "Use own Secure Boot keys?",
                "Asima OS saves the firmware's certificates and makes this computer's keys (they never leave it). Then you put the firmware into Setup Mode in its settings, and come back here to write the keys.",
                "Continue",
                "accent",
            );
            Task::none()
        }
        Message::ToggleOwnDrop(id, dropped) => {
            if dropped {
                app.own_dropped.insert(id, true);
            } else {
                app.own_dropped.remove(&id);
            }
            Task::none()
        }
        Message::EnrollOwnKeys => {
            let drop: Vec<String> = app
                .own_dropped
                .iter()
                .filter(|(_, dropped)| **dropped)
                .map(|(id, _)| id.clone())
                .collect();
            app.ask(
                ConfirmAction::OwnKeysEnroll(drop),
                "Write the keys into the firmware?",
                "The kept certificates, the Asima OS key and this computer's own keys are written. Afterwards switch Secure Boot on in the firmware settings if it is off.",
                "Write",
                "accent",
            );
            Task::none()
        }
        Message::ToggleRetire(id, chosen) => {
            app.retire_chosen.insert(id, chosen);
            Task::none()
        }
        Message::RetireChosen => {
            let ids: Vec<String> = app
                .retire_chosen
                .iter()
                .filter(|(_, chosen)| **chosen)
                .map(|(id, _)| id.clone())
                .collect();
            if ids.is_empty() {
                return Task::none();
            }
            app.ask(
                ConfirmAction::RetireKeys(ids),
                &format!("Retire {} key(s)?", app.retire_chosen.values().filter(|v| **v).count()),
                "At the next start the blue key screen asks twice: to delete the keys, then to block them. A system that still needs one of them (another Linux on this computer) would no longer start with Secure Boot on.",
                "Retire",
                "warn",
            );
            Task::none()
        }
        Message::CancelFactoryReset => {
            app.cancel_factory_reset();
            Task::none()
        }
        Message::PrepareReset => {
            if app.maint["security"]["encrypted"]
                .as_bool()
                .unwrap_or(false)
            {
                app.ask_with_secret(
                    ConfirmAction::PrepareReset,
                    "Set the fresh system's disk passphrase",
                    "Type the current disk passphrase or recovery key to allow the reset, and choose the new passphrase the fresh system will use. Its recovery key is shown next.",
                    "Continue",
                    "accent",
                    "Current disk passphrase or recovery key",
                    true,
                    8,
                    true,
                );
            } else {
                let fresh = serde_json::json!({ "keyboard": app.startup_keyboard });
                app.prepare_factory_reset(fresh);
            }
            Task::none()
        }
        Message::ConfirmFactoryReset => {
            app.ask(
                ConfirmAction::ResetFactory,
                "Reset this computer now?",
                "Everything on this computer will be deleted and it will restart as a fresh installation. This cannot be undone.",
                "Reset and restart",
                "error",
            );
            Task::none()
        }
        Message::ToggleResetSaved => {
            let cur = app
                .pwd_inputs
                .get("reset-saved")
                .map(|s| s == "true")
                .unwrap_or(false);
            app.pwd_inputs
                .insert("reset-saved", if cur { "false" } else { "true" }.into());
            Task::none()
        }
        Message::ConfirmWord(v) => {
            app.confirm_word = v;
            Task::none()
        }
        Message::ConfirmSecret(v) => {
            app.confirm_secret = v;
            Task::none()
        }
        Message::ConfirmNewSecret(v) => {
            app.confirm_new_secret = v;
            Task::none()
        }
        Message::KeyboardPicked(k) => {
            if app.confirm.is_some() {
                app.confirm_keyboard = k.clone();
            } else {
                app.startup_keyboard = k.clone();
            }
            if !app.demo {
                app.set_typing_layout(&k);
            }
            Task::none()
        }
        Message::ConfirmCancel => {
            app.confirm = None;
            app.confirm_secret.clear();
            app.confirm_new_secret.clear();
            app.confirm_word.clear();
            Task::none()
        }
        Message::ConfirmYes => {
            app.confirm_yes();
            Task::none()
        }
        Message::DismissToast => {
            app.toast = None;
            Task::none()
        }
        Message::ScreenshotTick => {
            let path = app.screenshot.clone();
            screenshot_tick(app, path)
        }
        Message::ScreenshotSaved => iced::exit(),
        Message::CloseRequested(_id) => iced::exit(),
    }
}

#[derive(Clone)]
struct Boot {
    demo: bool,
    dark: bool,
    page: String,
    state: String,
    trouble: Option<String>,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn main() -> iced::Result {
    let a = parse_args();
    let demo = a.demo
        || (!Path::new("/run/initramfs/slots").exists()
            && std::env::var_os("ASIMAOS_SERVICES_BUS").is_none());
    let dark = is_dark(&a.theme);
    let size = a.size.unwrap_or((1320.0, 860.0));
    let boot = Boot {
        demo,
        dark,
        page: a.page.clone(),
        state: a.state.clone(),
        trouble: a.trouble.clone(),
        screenshot: a.screenshot.clone(),
        delay: a.delay,
    };
    let settings = window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(1024.0, 680.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    };
    iced::application(
        move || {
            let b = boot.clone();
            let mut app = App::new(b.demo, b.dark, &b.page, &b.state, b.trouble.clone());
            app.screenshot = b.screenshot.clone();
            app.delay_ms = b.delay;
            app.started = Instant::now();
            app.on_page_entered();
            app
        },
        update,
        view::view,
    )
    .theme(theme)
    .subscription(subscription)
    .window(settings)
    .title(|_app: &App| "Asima OS Manager".to_string())
    .exit_on_close_request(false)
    .run()
}
