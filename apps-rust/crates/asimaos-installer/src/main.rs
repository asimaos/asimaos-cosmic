//! Asima OS Installer for Cosmic (D59, D87): installs Asima OS from the live USB stick onto a
//! whole disk, and repairs an installed Asima OS (D55). The same command line, pages and engine
//! protocol as the Qt app it replaces:
//!
//!   asimaos-installer [--demo] [--dry-run] [--fullscreen] [--theme system|light|dark]
//!                     [--page PAGE] [--state DEMO] [--size WxH] [--screenshot FILE]
//!                     [--delay MS] [--autotest-target TARGET]

mod keyboards;
mod model;
mod view;

use iced::window;
use iced::{Size, Subscription, Task};
use model::{App, EngineCmd, Page};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use view::Message;

struct Args {
    demo: bool,
    dry_run: bool,
    fullscreen: bool,
    theme: String,
    page: String,
    state: String,
    size: Option<(f32, f32)>,
    screenshot: Option<PathBuf>,
    delay: u64,
    autotest_target: String,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        dry_run: false,
        fullscreen: false,
        theme: "system".into(),
        page: "welcome".into(),
        state: String::new(),
        size: None,
        screenshot: None,
        delay: 1800,
        autotest_target: String::new(),
    };
    let mut i = 0;
    let value = |args: &[String], i: &mut usize| -> String {
        *i += 1;
        args.get(*i).cloned().unwrap_or_default()
    };
    while i < args.len() {
        match args[i].as_str() {
            "--demo" => a.demo = true,
            "--dry-run" => a.dry_run = true,
            "--fullscreen" => a.fullscreen = true,
            "--theme" => a.theme = value(&args, &mut i),
            "--page" => a.page = value(&args, &mut i),
            "--state" => a.state = value(&args, &mut i),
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
                    a.screenshot = Some(PathBuf::from(s));
                }
            }
            "--delay" => a.delay = value(&args, &mut i).parse().unwrap_or(1800),
            "--autotest-target" => a.autotest_target = value(&args, &mut i),
            "--version" => {
                println!("asimaos-installer {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima OS Installer: installs Asima OS from the live USB stick onto a whole disk.\n\
                     Usage: asimaos-installer [--demo] [--dry-run] [--fullscreen] [--theme system|light|dark]\n\
                     \x20                        [--page PAGE] [--state DEMO] [--size WxH]\n\
                     \x20                        [--screenshot FILE] [--delay MS] [--autotest-target TARGET]"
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
            .map(|d| d.to_lowercase().contains("cosmic"))
            .unwrap_or(false),
    }
}

/// Away from the live USB stick there is nothing to install from, so fall back to the demo.
fn on_live() -> bool {
    Path::new("/run/initramfs/live/asimaos").exists()
        || std::env::var("ASIMAOS_INSTALL_ENGINE")
            .map(|v| !v.is_empty())
            .unwrap_or(false)
}

fn theme(app: &App) -> iced::Theme {
    app.palette().theme()
}

fn subscription(app: &App) -> Subscription<Message> {
    let mut subs: Vec<Subscription<Message>> =
        vec![iced::time::every(Duration::from_millis(70)).map(|_| Message::Tick)];
    if app.screenshot.is_some() && !app.screenshot_done {
        subs.push(iced::time::every(Duration::from_millis(150)).map(|_| Message::ScreenshotTick));
    }
    if app.toast.is_some() {
        subs.push(iced::time::every(Duration::from_millis(3800)).map(|_| Message::DismissToast));
    }
    Subscription::batch(subs)
}

/// Runs the install or repair engine: one JSON line per stdout line, then its exit code.
fn run_engine(cmd: EngineCmd, repair: bool) -> Task<Message> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};
        let mut child = match Command::new(&cmd.program)
            .args(&cmd.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(format!("__spawn_error__{e}"));
                return;
            }
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cmd.stdin.as_bytes());
        }
        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let line = line.trim().to_string();
                if !line.is_empty() {
                    let _ = tx.send(line);
                }
            }
        }
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        let _ = tx.send(format!("__exit__{code}"));
    });
    Task::run(
        futures::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|m| (m, rx)) }),
        move |line| {
            if let Some(rest) = line.strip_prefix("__exit__") {
                Message::EngineExit(repair, rest.parse().unwrap_or(-1))
            } else if let Some(err) = line.strip_prefix("__spawn_error__") {
                Message::EngineSpawnError(repair, err.to_string())
            } else {
                Message::EngineLine(repair, line)
            }
        },
    )
}

fn confirm_install(app: &App) -> model::Confirm {
    let d = app.chosen_disk();
    let word = app.serial_tail();
    let size = asimaos_ui::bytes(d.size);
    let text = if word == "ERASE" {
        format!("Everything on this {} disk will be erased.", size)
    } else {
        format!(
            "Everything on this {} disk will be erased. To confirm it's the right disk, type the last four characters of its serial number: {}",
            size, word
        )
    };
    model::Confirm {
        title: format!("Erase {}?", d.model),
        text,
        confirm_text: "Erase and install".into(),
        required_word: word,
        tone: "error",
        action: "install",
    }
}

fn confirm_repair(app: &App) -> model::Confirm {
    let stick = app
        .repair
        .probe
        .as_ref()
        .map(|p| p.stick.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| app.repair.stick.clone());
    let text = if app.repair_install_stick {
        format!(
            "The start-up is put back and Asima OS {} from this USB stick is installed. Your files stay.",
            model::display_version_of(&stick)
        )
    } else {
        "The start-up is put back. Your files stay.".into()
    };
    model::Confirm {
        title: format!("Repair Asima OS on {}?", app.repair_disk),
        text,
        confirm_text: "Repair".into(),
        required_word: String::new(),
        tone: "accent",
        action: "repair",
    }
}

fn after_repair(app: &mut App) {
    if app.repair.phase == "disks"
        && app.repair.state == "ok"
        && app.repair.disks.len() == 1
        && app.repair_disk.is_empty()
    {
        app.repair_disk = app.repair.disks[0].path.clone();
    }
    if app.repair.phase == "probe" && app.repair.state == "ok" {
        if app
            .repair
            .probe
            .as_ref()
            .map(|p| p.versions.is_empty())
            .unwrap_or(false)
        {
            app.repair_install_stick = true;
        }
        if app.page != Page::RepairChoice {
            app.page = Page::RepairChoice;
        }
    }
}

fn start_install(app: &mut App) -> Task<Message> {
    let encrypt = app.encrypt;
    app.begin_install(encrypt);
    app.page = Page::Install;
    if app.demo {
        return Task::none();
    }
    match app.install_command() {
        Ok(cmd) => {
            app.passphrase.clear();
            app.passphrase_repeat.clear();
            run_engine(cmd, false)
        }
        Err(msg) => {
            app.fail_install(&msg);
            Task::none()
        }
    }
}

fn start_repair(app: &mut App) -> Task<Message> {
    let disk = app.repair_disk.clone();
    let pass = app.repair_passphrase.clone();
    let stick = app.repair_install_stick;
    let account = app.repair_restore_account;
    let cmd = app.start_repair(&disk, &pass, stick, account);
    app.repair_passphrase.clear();
    app.page = Page::RepairRun;
    match cmd {
        Some(c) => run_engine(c, true),
        None => {
            after_repair(app);
            Task::none()
        }
    }
}

fn restart(app: &mut App) -> Task<Message> {
    if app.demo || app.dry_run {
        app.toast = Some((
            "Demo: the computer would restart now.".into(),
            "info".into(),
        ));
        return Task::none();
    }
    let _ = std::process::Command::new("systemctl")
        .arg("reboot")
        .spawn();
    Task::none()
}

fn next(app: &mut App) -> Task<Message> {
    match app.page {
        Page::Welcome => {
            if app.welcome_can_continue() {
                app.page = Page::Disk;
            }
            Task::none()
        }
        Page::Disk => {
            if app.chosen_disk().usable {
                app.page = Page::Encryption;
            }
            Task::none()
        }
        Page::Encryption => {
            if app.encryption_ready() {
                app.page = Page::Summary;
            }
            Task::none()
        }
        Page::Summary => {
            if app.chosen_disk().usable && app.encryption_ready() {
                app.confirm_word.clear();
                app.confirm = Some(confirm_install(app));
            }
            Task::none()
        }
        Page::Install => {
            if app.install.state == "error" {
                app.page = Page::Encryption;
            }
            Task::none()
        }
        Page::Done => restart(app),
        Page::RepairDisk => {
            let Some(chosen) = app
                .repair
                .disks
                .iter()
                .find(|d| d.path == app.repair_disk)
                .cloned()
            else {
                return Task::none();
            };
            if chosen.encrypted && app.repair_passphrase.is_empty() {
                return Task::none();
            }
            let pass = app.repair_passphrase.clone();
            let cmd = app.probe_repair(&chosen.path, &pass);
            match cmd {
                Some(c) => run_engine(c, true),
                None => {
                    after_repair(app);
                    Task::none()
                }
            }
        }
        Page::RepairChoice => {
            app.confirm_word.clear();
            app.confirm = Some(confirm_repair(app));
            Task::none()
        }
        Page::RepairRun => {
            if app.repair.state == "error" {
                app.page = Page::RepairDisk;
                app.repair_passphrase.clear();
            }
            Task::none()
        }
    }
}

fn confirm_yes(app: &mut App) -> Task<Message> {
    let Some(c) = app.confirm.clone() else {
        return Task::none();
    };
    let ok = c.required_word.is_empty() || app.confirm_word == c.required_word;
    if !ok {
        return Task::none();
    }
    app.confirm = None;
    app.confirm_word.clear();
    match c.action {
        "install" => start_install(app),
        "repair" => start_repair(app),
        _ => Task::none(),
    }
}

fn screenshot_tick(app: &mut App, path: Option<PathBuf>) -> Task<Message> {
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

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Tick => {
            if !app.autotest_target.is_empty() {
                let target = std::mem::take(&mut app.autotest_target);
                if app.dry_run {
                    app.disk = target;
                    app.encrypt = true;
                    app.passphrase = "integration-test-passphrase".into();
                    app.passphrase_repeat = app.passphrase.clone();
                    return start_install(app);
                }
            }
            app.on_tick();
            if app.page == Page::Install && app.install.state == "done" && !app.done_scheduled {
                app.done_scheduled = true;
                return Task::perform(tokio::time::sleep(Duration::from_millis(900)), |_| {
                    Message::ShowDone
                });
            }
            Task::none()
        }
        Message::ShowDone => {
            if app.page == Page::Install && app.install.state == "done" {
                app.page = Page::Done;
            }
            Task::none()
        }
        Message::Next => next(app),
        Message::Back => {
            match app.page {
                Page::Welcome => {}
                Page::RepairDisk => app.page = Page::Welcome,
                Page::RepairChoice => app.page = Page::RepairDisk,
                Page::RepairRun => app.page = Page::RepairChoice,
                Page::Install => app.page = Page::Summary,
                other => app.page = other.back(),
            }
            Task::none()
        }
        Message::Go(page) => {
            app.page = page;
            Task::none()
        }
        Message::Quit => iced::exit(),
        Message::OpenRepair => {
            app.page = Page::RepairDisk;
            app.repair_passphrase.clear();
            match app.find_repair_disks() {
                Some(cmd) => run_engine(cmd, true),
                None => {
                    after_repair(app);
                    Task::none()
                }
            }
        }
        Message::FindRepairDisks => match app.find_repair_disks() {
            Some(cmd) => run_engine(cmd, true),
            None => {
                after_repair(app);
                Task::none()
            }
        },
        Message::PickDisk(path) => {
            app.disk = path;
            Task::none()
        }
        Message::RefreshDisks => {
            app.refresh_disks();
            Task::none()
        }
        Message::Encrypt(on) => {
            app.encrypt = on;
            Task::none()
        }
        Message::KeyboardPicked(title) => {
            if let Some((id, _)) = app.keyboards.iter().find(|(_, t)| t == &title) {
                app.keyboard = id.clone();
                app.set_typing_layout(id);
            }
            Task::none()
        }
        Message::Passphrase(v) => {
            app.passphrase = v;
            Task::none()
        }
        Message::PassphraseRepeat(v) => {
            app.passphrase_repeat = v;
            Task::none()
        }
        Message::PickRepairDisk(p) => {
            app.repair_disk = p;
            Task::none()
        }
        Message::RepairPassphrase(v) => {
            app.repair_passphrase = v;
            Task::none()
        }
        Message::PickRepairStick => {
            let must = app
                .repair
                .probe
                .as_ref()
                .map(|p| p.versions.is_empty())
                .unwrap_or(false);
            if !must {
                app.repair_install_stick = !app.repair_install_stick;
            }
            Task::none()
        }
        Message::PickRepairAccount => {
            let no_snapshot = app
                .repair
                .probe
                .as_ref()
                .map(|p| p.snapshot.is_empty())
                .unwrap_or(true);
            if !no_snapshot {
                app.repair_restore_account = !app.repair_restore_account;
            }
            Task::none()
        }
        Message::ConfirmWord(v) => {
            app.confirm_word = v;
            Task::none()
        }
        Message::ConfirmCancel => {
            app.confirm = None;
            app.confirm_word.clear();
            Task::none()
        }
        Message::ConfirmYes => confirm_yes(app),
        Message::CopyKey => {
            let key = app.install.recovery_key.clone();
            if key.is_empty() {
                return Task::none();
            }
            app.toast = Some((
                "Copied. Paste it somewhere safe, away from this computer.".into(),
                "ok".into(),
            ));
            iced::clipboard::write(key)
        }
        Message::SaveKey => {
            if app.install.recovery_key.is_empty() {
                return Task::none();
            }
            Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Save the recovery key")
                        .set_file_name("asimaos-recovery-key.txt")
                        .add_filter("Text files", &["txt"])
                        .save_file()
                        .await
                        .map(|f| f.path().to_path_buf())
                },
                Message::SaveKeyChosen,
            )
        }
        Message::SaveKeyChosen(path) => {
            if let Some(mut path) = path {
                if path.extension().is_none() {
                    path.set_extension("txt");
                }
                let content = format!(
                    "Asima OS recovery key\n\n{}\n\nIt unlocks your disk if you forget the passphrase. Keep it away from the computer.\n",
                    app.install.recovery_key
                );
                match std::fs::write(&path, content) {
                    Ok(_) => {
                        app.toast = Some((format!("Saved to {}", path.display()), "ok".into()))
                    }
                    Err(e) => app.toast = Some((format!("Could not save: {e}"), "error".into())),
                }
            }
            Task::none()
        }
        Message::Saved(v) => {
            app.saved_key = v;
            Task::none()
        }
        Message::Restart => restart(app),
        Message::DismissToast => {
            app.toast = None;
            Task::none()
        }
        Message::EngineLine(repair, line) => {
            if repair {
                app.repair_event(&line);
                after_repair(app);
            } else {
                let _ = app.install_event(&line);
            }
            Task::none()
        }
        Message::EngineExit(repair, code) => {
            if repair {
                app.repair_exit(code);
                after_repair(app);
            } else {
                app.install_exit(code);
            }
            Task::none()
        }
        Message::EngineSpawnError(repair, msg) => {
            if repair {
                app.repair_failed(&format!("The repair tool could not be started: {msg}"));
            } else {
                app.fail_install(&format!("The installer engine could not be started: {msg}"));
            }
            Task::none()
        }
        Message::ScreenshotTick => {
            let path = app.screenshot.clone();
            screenshot_tick(app, path)
        }
        Message::ScreenshotSaved => iced::exit(),
    }
}

#[derive(Clone)]
struct Boot {
    demo: bool,
    dry_run: bool,
    page: String,
    state: String,
    size: (f32, f32),
    dark: bool,
    screenshot: Option<PathBuf>,
    delay: u64,
    autotest_target: String,
}

fn main() -> iced::Result {
    let a = parse_args();
    let demo = a.demo || (!on_live() && !a.dry_run);
    let dark = is_dark(&a.theme);
    let size = a.size.unwrap_or((1320.0, 860.0));
    let has_size = a.size.is_some();
    let has_screenshot = a.screenshot.is_some();
    let fullscreen = a.fullscreen || (!has_size && !has_screenshot);
    let boot = Boot {
        demo,
        dry_run: a.dry_run,
        page: a.page,
        state: a.state,
        size,
        dark,
        screenshot: a.screenshot,
        delay: a.delay,
        autotest_target: if a.dry_run {
            a.autotest_target
        } else {
            String::new()
        },
    };
    let mut settings = window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(1024.0, 680.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    };
    settings.fullscreen = fullscreen;
    iced::application(
        move || {
            let b = boot.clone();
            let mut app = App::new(
                b.demo,
                b.dry_run,
                &b.page,
                &b.state,
                b.size.0 as u32,
                b.size.1 as u32,
            );
            app.dark = b.dark;
            app.screenshot = b.screenshot.clone();
            app.delay_ms = b.delay;
            app.started = Instant::now();
            app.autotest_target = b.autotest_target.clone();
            app
        },
        update,
        view::view,
    )
    .theme(theme)
    .subscription(subscription)
    .window(settings)
    .title(|app: &App| {
        if app.page.repairing() {
            "Repair this computer".to_string()
        } else {
            "Install Asima OS".to_string()
        }
    })
    .run()
}
