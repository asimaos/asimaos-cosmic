//! Asima Rescue for Asima OS Cosmic (D70, D87): the repair system in RAM, on the firmware
//! framebuffer (`/dev/fb0`) with evdev input — no X11, no Wayland. The engine is
//! `asimaos-rescue-engine` (Rust); this app draws the Asima UI and asks.
//!
//!   asimaos-rescue [--demo] [--theme system|light|dark] [--page PAGE] [--state DEMO]
//!                  [--fullscreen] [--size WxH] [--screenshot FILE] [--delay MS]

mod model;
mod view;

use asimaos_fb::{evdev_to_iced, Cache, Framebuffer, Input, InputState};
use model::{App, Page};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use view::Message;

struct Args {
    demo: bool,
    theme: String,
    page: String,
    state: String,
    size: (u32, u32),
    screenshot: Option<PathBuf>,
    delay: u64,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "dark".into(),
        page: "home".into(),
        state: String::new(),
        size: (1280, 800),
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
            "--fullscreen" => {}
            "--theme" => a.theme = value(&args, &mut i),
            "--page" => a.page = value(&args, &mut i),
            "--state" => a.state = value(&args, &mut i),
            "--size" => {
                let v = value(&args, &mut i);
                if let Some((w, h)) = v.split_once('x') {
                    if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                        a.size = (w, h);
                    }
                }
            }
            "--screenshot" => {
                let s = value(&args, &mut i);
                if !s.is_empty() {
                    a.screenshot = Some(PathBuf::from(s));
                }
            }
            "--delay" => a.delay = value(&args, &mut i).parse().unwrap_or(1800),
            "--version" => {
                println!("asimaos-rescue {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima Rescue: repairs Asima OS when it can't start, in RAM on the framebuffer.\n\
                     Usage: asimaos-rescue [--demo] [--theme system|light|dark] [--page PAGE] [--state DEMO]\n\
                     \x20                     [--fullscreen] [--screenshot FILE] [--delay MS]"
                );
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }
    a
}

/// Only the rescue system has the engine; anywhere else the sample computer makes more sense.
fn in_rescue() -> bool {
    PathBuf::from("/usr/lib/asimaos/asimaos-rescue-engine").exists()
        || std::env::var_os("ASIMAOS_RESCUE_ENGINE").is_some()
}

fn is_dark(theme: &str) -> bool {
    !matches!(theme, "light")
}

fn confirm_for(app: &App, action: &str) -> model::Confirm {
    let mut c = model::Confirm {
        action: action.into(),
        tone: "accent".into(),
        ..Default::default()
    };
    match action {
        "restart" => {
            c.title = "Restart this computer?".into();
            c.text = "It starts Asima OS again.".into();
            c.confirm_text = "Restart".into();
        }
        "start-previous" | "use-previous" => {
            c.title = format!("Start Asima OS {}?", app.status.previous_version);
            c.text = "Once: the computer starts it this time only. From now on: it becomes the current version, as in Asima OS Manager's Versions page. Nothing is deleted.".into();
            c.confirm_text = "From now on".into();
            c.other_text = "Once".into();
        }
        "check" => {
            c.title = "Check the disk?".into();
            c.text = "The file system, both Asima OS versions, the boot files and the free space are checked. Takes a few minutes; nothing is changed.".into();
            c.confirm_text = "Check the disk".into();
        }
        "repair" => {
            c.title = "Repair the file system?".into();
            c.text = "Use this when the check found errors. Repairs can't always save every file."
                .into();
            c.tone = "warn".into();
            c.confirm_text = "Repair".into();
        }
        "free-space" => {
            c.title = "Free the emergency space?".into();
            c.text = "Asima OS keeps space aside for exactly this moment. Releasing it lets the system start; delete some files afterwards.".into();
            c.confirm_text = "Release".into();
        }
        "restore" => {
            c.title = format!(
                "Restore your files from {}?",
                snapshot_title(app, &app.chosen_snapshot, true)
            );
            c.text = "Your home folder goes back to that moment. Your files as they are now are saved as a snapshot first.".into();
            c.confirm_text = "Restore".into();
        }
        "restore-settings" => {
            c.title = format!(
                "Bring back the settings and accounts from {}?",
                snapshot_title(app, &app.chosen_settings, false)
            );
            c.text = "Every setting and account goes back to that moment, so a password changed since then is the old one again. Your files don't change. Today's settings are saved as a snapshot first.".into();
            c.confirm_text = "Bring them back".into();
        }
        "reinstall" => {
            let f = app.update_files.iter().find(|f| f.path == app.chosen_file);
            let version = f.map(|f| f.version.clone()).unwrap_or_default();
            let untrusted = f
                .map(|f| f.unsigned || !f.foreign.is_empty())
                .unwrap_or(false);
            let older = f.map(|f| f.older).unwrap_or(false);
            let switch = f.map(|f| f.flavour_change).unwrap_or(false);
            c.title = if switch {
                format!("Switch to {version}?")
            } else if older {
                format!("Go back to Asima OS {version}?")
            } else if untrusted {
                format!("Install an unsigned update for Asima OS {version}?")
            } else {
                format!("Install Asima OS {version}?")
            };
            c.text = if switch {
                format!("The system files are replaced with Asima OS {version} from the other flavour. Your settings are reset on the first start and the old version is removed; your files, apps and accounts stay.")
            } else if older {
                "The system files are replaced with this older copy. Your files and apps are not touched; settings made by the newer version may not all work.".into()
            } else if untrusted {
                "This file has no signature or key. The system files are replaced with this copy. Your files, apps and settings stay.".into()
            } else {
                "The system files are replaced with this copy. Your files, apps and settings stay."
                    .into()
            };
            c.tone = if switch || older || untrusted {
                "warn".into()
            } else {
                "accent".into()
            };
            c.confirm_text = if switch {
                "Switch flavour".into()
            } else if older {
                "Install older version".into()
            } else {
                "Install".into()
            };
        }
        "approve-key" => {
            c.title = "Approve the Asima OS key?".into();
            c.text = "You get a code to type on the blue screen at the next start.".into();
            c.confirm_text = "Approve the key".into();
        }
        "remove-tpm" => {
            c.title = "Turn off automatic unlock?".into();
            c.text = "You'll type your passphrase at every start until you set it up again in Asima OS Manager → Security.".into();
            c.tone = "warn".into();
            c.confirm_text = "Turn off".into();
        }
        "factory-reset" => {
            c.title = "Reset this computer?".into();
            c.text = "Everything on this computer is deleted, except a fresh Asima OS, which starts with its set-up.".into();
            c.tone = "error".into();
            c.confirm_text = "Reset".into();
            c.required_word = "RESET".into();
        }
        "wipe" => {
            let tail = app.status.serial_tail();
            c.title = format!("Erase {}?", app.status.disk_model);
            c.text = format!(
                "Everything on this disk is erased, Asima OS included. To confirm it's the right disk, type the last four characters of its serial number: {tail}"
            );
            c.tone = "error".into();
            c.confirm_text = "Erase everything".into();
            c.required_word = tail;
        }
        _ => {
            c.title = model::action_title(action).to_string();
            c.text = "Continue?".into();
            c.confirm_text = "Continue".into();
        }
    }
    c
}

fn snapshot_title(app: &App, id: &str, settings: bool) -> String {
    let list = if settings {
        &app.settings_snapshots
    } else {
        &app.snapshots
    };
    list.iter()
        .find(|s| s.id == id)
        .map(|s| s.title.clone())
        .unwrap_or_default()
}

fn draw_and_update(
    fb: &mut Framebuffer,
    cache: &mut Cache,
    renderer: &mut iced_tiny_skia::Renderer,
    app: &mut App,
    input_events: &[iced::Event],
) {
    let theme = if app.dark {
        iced::Theme::Dark
    } else {
        iced::Theme::Light
    };
    let messages = asimaos_fb::present(
        fb,
        cache,
        renderer,
        &theme,
        || view::view(app),
        input_events,
        iced_core::mouse::Cursor::Unavailable,
    );
    for message in messages {
        handle_message(app, message);
    }
}

fn handle_message(app: &mut App, message: Message) {
    match message {
        Message::Back => app.back(),
        Message::PowerOff => {
            if !app.demo {
                let _ = std::process::Command::new("systemctl")
                    .arg("poweroff")
                    .spawn();
            }
        }
        Message::Restart => app.confirm = Some(confirm_for(app, "restart")),
        Message::Activate(key) => match key {
            "disk" | "restore" | "settings" | "reinstall" | "keys" | "reset" | "wipe" => {
                app.open(key)
            }
            "restart" | "previous" => {
                let action = if key == "previous" {
                    "use-previous"
                } else {
                    "restart"
                };
                app.confirm = Some(confirm_for(app, action));
            }
            action => app.confirm = Some(confirm_for(app, action)),
        },
        Message::CloseConfirm => app.confirm = None,
        Message::ConfirmYes => {
            let Some(c) = app.confirm.clone() else { return };
            if !app.confirm_word_ok() {
                return;
            }
            app.confirm = None;
            app.confirm_word.clear();
            run_action(app, &c.action);
        }
        Message::ConfirmOther => {
            let Some(c) = app.confirm.clone() else { return };
            app.confirm = None;
            if c.other_text == "Once" {
                run_action(app, "start-previous");
            }
        }
        Message::UnlockInput(v) => app.unlock_secret = v,
        Message::UnlockSubmit => {
            if app.unlock_secret.is_empty() || app.unlock_busy {
                return;
            }
            app.unlock_busy = true;
            app.unlock_problem.clear();
            if app.demo {
                let ok = app.unlock_secret.chars().count() >= 8;
                app.unlock_busy = false;
                if ok {
                    app.status.unlocked = true;
                    app.unlock_secret.clear();
                    app.page = app.after_unlock.take().unwrap_or(Page::Home);
                } else {
                    app.unlock_problem = format!(
                        "That didn't unlock the disk. Check the keyboard layout ({}) and try again.",
                        app.keyboard_label()
                    );
                }
                return;
            }
            let secret = app.unlock_secret.clone();
            let kb = app.keyboard_label();
            let (ok, message) = futures_block_on(model::run_unlock(secret, kb));
            app.unlock_busy = false;
            app.unlock_secret.clear();
            if ok {
                app.status.unlocked = true;
                app.reload_status();
                app.page = app.after_unlock.take().unwrap_or(Page::Home);
            } else {
                app.unlock_problem = message;
            }
        }
        Message::Snapshot(id) => app.chosen_snapshot = id,
        Message::SettingsSnapshot(id) => app.chosen_settings = id,
        Message::UpdateFile(p) => {
            app.chosen_file = p;
            app.trust_checked = false;
        }
        Message::Trust(v) => app.trust_checked = v,
        Message::AdminName(v) => app.admin_name = v,
        Message::AdminPassword(v) => app.admin_password = v,
        Message::ResetPass(v) => app.reset_pass = v,
        Message::ResetRepeat(v) => app.reset_repeat = v,
        Message::ConfirmWord(v) => app.confirm_word = v,
    }
}

/// Runs one job: demo ticks on the thread that draws; the real engine as a child process whose
/// lines are applied as they arrive.
fn run_action(app: &mut App, action: &str) {
    if action.is_empty() {
        return;
    }
    if action == "restart" {
        if !app.demo {
            let _ = std::process::Command::new("systemctl")
                .arg("reboot")
                .spawn();
        }
        return;
    }
    if app.job.state == "running" {
        return;
    }
    app.begin_job(action);
    if app.demo {
        return;
    }
    let (cli, input) = app.job_command(action);
    let engine = App::engine();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let _ = run_engine_blocking(&engine, &cli, &input, tx);
    });
    // Read events until the job ends (the UI is not redrawn while the engine's own job blocks the
    // screen; progress is applied after each line and a redraw is forced by the loop's timer).
    let started = Instant::now();
    for line in rx {
        let ended = app.handle_event(&line);
        if ended {
            break;
        }
        if started.elapsed() > Duration::from_secs(60 * 60) {
            break;
        }
    }
    if !app.demo {
        app.reload_status();
    }
}

fn run_engine_blocking(
    engine: &str,
    cli: &[String],
    input: &str,
    tx: std::sync::mpsc::Sender<String>,
) -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let mut child = Command::new(engine)
        .args(cli)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let stdout = child.stdout.take().expect("stdout");
    let mut ended = false;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        if line.contains("\"event\":\"error\"") || line.contains("\"event\":\"done\"") {
            ended = true;
        }
        let _ = tx.send(line);
    }
    let status = child.wait();
    if !ended {
        let code = status.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
        let _ = tx.send(
            serde_json::json!({ "event": "error", "message": format!("The rescue engine stopped unexpectedly (code {code}).") })
                .to_string(),
        );
    }
    Ok(())
}

/// Minimal blocking executor for the unlock call (one short child process).
fn futures_block_on<F: std::future::Future>(f: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio");
    rt.block_on(f)
}

fn main() {
    let args = parse_args();
    let demo =
        args.demo || std::env::var("USER").map(|u| u != "root").unwrap_or(true) || !in_rescue();
    let screenshot = args.screenshot.clone();
    let mut fb = if screenshot.is_some() {
        Framebuffer::memory(args.size.0, args.size.1)
    } else {
        Framebuffer::open()
    };
    let dark = is_dark(&args.theme);
    let mut app = App::new(demo, dark, &args.page, &args.state, fb.width(), fb.height());
    let mut renderer = iced_tiny_skia::Renderer::new(asimaos_ui::font(), iced::Pixels(14.0));
    let mut cache = Cache::new();

    if let Some(path) = screenshot {
        // Draw once after a short settle, save the PNG, exit (screenshots and tests).
        std::thread::sleep(Duration::from_millis(args.delay.min(400)));
        draw_and_update(&mut fb, &mut cache, &mut renderer, &mut app, &[]);
        let _ = fb.save_png(&path);
        return;
    }

    let mut input = Input::open();
    let mut input_state = InputState::default();
    let mut last_demo = Instant::now();
    loop {
        if app.quit {
            break;
        }
        if app.demo
            && app.job.state == "running"
            && last_demo.elapsed() >= Duration::from_millis(40)
        {
            last_demo = Instant::now();
            let p = (app.job.progress + 0.012).min(1.0);
            app.demo_tick(p);
            if p >= 1.0 {
                app.demo_finish();
            }
        }
        let mut iced_events = Vec::new();
        let bounds = iced::Size::new(fb.width() as f32, fb.height() as f32);
        for ev in input.poll() {
            if let Some(e) = evdev_to_iced(&ev, &mut input_state, bounds) {
                iced_events.push(e);
            }
        }
        draw_and_update(&mut fb, &mut cache, &mut renderer, &mut app, &iced_events);
        asimaos_fb::idle_sleep();
    }
}
