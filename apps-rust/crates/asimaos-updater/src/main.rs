//! Asima Updater: installs Asima OS update files and nothing else (D2, D69; Rust app for Asima OS
//! Cosmic, D87). The same pages, words, service contract (apps/DESIGN.md: io.github.asimaos.Updater1)
//! and command line as the Qt app it replaces:
//!
//!   asimaos-updater [--demo] [--theme system|light|dark] [--page updates|about]
//!                   [--state update-ready|update-installing|update-done|update-error]
//!                   [--size WxH] [--screenshot FILE] [--delay MS] [FILE.aosupd]
//!
//! `asimaos-updater FILE` checks the file straight away; `--autotest-update FILE` verifies and
//! installs it through the service.

mod dbus;
mod model;
mod view;

use futures::StreamExt as _;
use iced::window;
use iced::{Size, Subscription, Task};
use model::{App, Page, UpdateState};
use std::path::PathBuf;
use std::time::Duration;
use view::Message;

struct Args {
    demo: bool,
    theme: String,
    page: String,
    state: String,
    size: (f32, f32),
    screenshot: Option<PathBuf>,
    delay: u64,
    autotest_update: Option<PathBuf>,
    file: Option<PathBuf>,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        page: "updates".into(),
        state: String::new(),
        size: (1280.0, 820.0),
        screenshot: None,
        delay: 1800,
        autotest_update: None,
        file: None,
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
            "--size" => {
                let s = value(&args, &mut i);
                if let Some((w, h)) = s.split_once('x') {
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
            "--autotest-update" => {
                let s = value(&args, &mut i);
                if !s.is_empty() {
                    a.autotest_update = Some(PathBuf::from(s));
                }
            }
            "--version" => {
                println!("asimaos-updater {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima Updater: installs Asima OS update files.\n\
                     Usage: asimaos-updater [--demo] [--theme system|light|dark] [--page updates|about]\n\
                     \x20                    [--state update-ready|update-installing|update-done|update-error]\n\
                     \x20                    [--size WxH] [--screenshot FILE] [--delay MS]\n\
                     \x20                    [--autotest-update FILE] [FILE.aosupd]"
                );
                std::process::exit(0);
            }
            s if !s.starts_with('-') => a.file = Some(PathBuf::from(s)),
            _ => {}
        }
        i += 1;
    }
    a
}

/// Outside Asima OS there is nothing real to show, so fall back to the demo (the Qt app does; a
/// private test bus with ASIMAOS_SERVICES_BUS=session counts as a real system).
fn on_asima() -> bool {
    PathBuf::from("/run/initramfs/slots").exists()
        || std::env::var_os("ASIMAOS_SERVICES_BUS").is_some()
}

fn is_dark(theme: &str) -> bool {
    match theme {
        "dark" => true,
        "light" => false,
        _ => {
            std::env::var("XDG_CURRENT_DESKTOP")
                .map(|d| d.to_lowercase().contains("cosmic"))
                .unwrap_or(false)
                || std::env::var("QT_QPA_PLATFORMTHEME")
                    .map(|v| v.to_lowercase().contains("cosmic"))
                    .unwrap_or(false)
        }
    }
}

fn theme(app: &App) -> iced::Theme {
    app.palette().theme()
}

fn subscription(app: &App) -> Subscription<Message> {
    let mut subs: Vec<Subscription<Message>> =
        vec![window::events().map(|(_, event)| match event {
            window::Event::FileDropped(path) => Message::FileDropped(path),
            window::Event::Focused => Message::Refresh,
            _ => Message::Tick,
        })];
    if !app.demo {
        subs.push(Subscription::run(service_events));
    }
    if app.demo && app.update.state == UpdateState::Installing {
        subs.push(iced::time::every(Duration::from_millis(90)).map(|_| Message::DemoTick));
    }
    if app.screenshot.is_some() && !app.screenshot_done {
        subs.push(iced::time::every(Duration::from_millis(200)).map(|_| Message::ScreenshotTick));
    }
    if app.toast.is_some() {
        subs.push(iced::time::every(Duration::from_millis(3800)).map(|_| Message::DismissToast));
    }
    Subscription::batch(subs)
}

/// JobProgress and JobFinished signals from asimaos-updaterd, as one stream. Every reconnection
/// re-subscribes, so a service started later still reports.
fn service_events() -> impl futures::Stream<Item = Message> {
    futures::stream::unfold((), |_| async {
        let Some(proxy) = dbus::connect().await else {
            tokio::time::sleep(Duration::from_secs(2)).await;
            return Some((Message::ServiceUnavailable, ()));
        };
        let (Ok(mut progress), Ok(mut finished)) = (
            proxy.receive_job_progress().await,
            proxy.receive_job_finished().await,
        ) else {
            tokio::time::sleep(Duration::from_secs(2)).await;
            return Some((Message::ServiceUnavailable, ()));
        };
        loop {
            tokio::select! {
                Some(msg) = progress.next() => {
                    if let Ok(args) = msg.args() {
                        return Some((Message::JobProgress(args.job.to_string(), args.progress, args.step.to_string(), args.detail.to_string()), ()));
                    }
                }
                Some(msg) = finished.next() => {
                    if let Ok(args) = msg.args() {
                        return Some((Message::JobFinished(args.job.to_string(), args.ok, args.message.to_string()), ()));
                    }
                }
                else => return None,
            }
        }
    })
}

async fn refresh_service() -> Option<serde_json::Value> {
    let proxy = dbus::connect().await?;
    dbus::status(&proxy).await
}

async fn start_verify(path: PathBuf) -> Message {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = std::fs::metadata(&path)
        .map(|m| m.len() as f64)
        .unwrap_or(0.0);
    let Some(proxy) = dbus::connect().await else {
        return Message::ServiceUnavailable;
    };
    match dbus::verify_update(&proxy, &path).await {
        Some(report) => Message::VerifyDone(path, name, size, report),
        None => Message::ServiceUnavailable,
    }
}

async fn install_file(path: PathBuf, reinstall: bool) -> Message {
    let Some(proxy) = dbus::connect().await else {
        return Message::InstallStarted(Err(
            "The Asima Updater service isn't available on this computer.".into(),
        ));
    };
    Message::InstallStarted(dbus::install(&proxy, &path, reinstall).await)
}

async fn choose_file() -> Option<PathBuf> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title("Choose an Asima OS update file")
        .add_filter("Asima OS updates", &["aosupd"])
        .add_filter("All files", &["*"]);
    let dialog = match std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| h.join("Downloads"))
    {
        Some(d) if d.is_dir() => dialog.set_directory(d),
        _ => dialog,
    };
    dialog.pick_file().await.map(|f| f.path().to_path_buf())
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::ScreenshotTick => {
            if app.screenshot.is_none() || app.screenshot_done {
                return Task::none();
            }
            let elapsed = app.started.elapsed().as_millis() as u64;
            if elapsed < app.delay_ms {
                return Task::none();
            }
            app.screenshot_done = true;
            let Some(path) = app.screenshot.clone() else {
                return Task::none();
            };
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
        Message::ScreenshotSaved => iced::exit(),
        Message::Tick => Task::none(),
        Message::DismissToast => {
            app.toast = None;
            Task::none()
        }
        Message::Page(p) => {
            app.page = p;
            Task::none()
        }
        Message::Refresh => Task::perform(refresh_service(), |s| {
            Message::StatusUpdate(s.unwrap_or(serde_json::Value::Null))
        }),
        Message::StatusUpdate(s) => {
            if !s.is_null() {
                app.apply_status(&s);
            }
            Task::none()
        }
        Message::ServiceUnavailable => {
            app.service_available = false;
            Task::none()
        }
        Message::RestartNow => {
            if app.demo {
                app.toast = Some(model::Toast {
                    message: "Demo mode: the computer would restart into the new version now."
                        .into(),
                    tone: "info".into(),
                });
            } else {
                let _ = std::process::Command::new("systemctl")
                    .arg("reboot")
                    .spawn();
            }
            Task::none()
        }
        Message::ChooseFile => Task::perform(choose_file(), Message::FileChosen),
        Message::FileChosen(Some(path)) | Message::FileDropped(path) => start_verify_ui(app, path),
        Message::FileChosen(None) => Task::none(),
        Message::VerifyDone(path, name, size, report) => {
            let autotest = app.autotest;
            app.apply_verify(path, name, size, &report);
            if autotest && report["ok"].as_bool().unwrap_or(false) {
                Task::done(Message::InstallDirect)
            } else {
                Task::none()
            }
        }
        Message::ConfirmInstall => {
            app.confirm = Some(app.confirm_install());
            Task::none()
        }
        Message::CancelConfirm => {
            app.confirm = None;
            Task::none()
        }
        Message::Install | Message::InstallDirect => {
            app.confirm = None;
            if app.demo {
                app.begin_installing();
                app.demo_tick = 0.0;
                return Task::none();
            }
            if !app.service_available {
                app.needs_service("Installing an update");
                return Task::none();
            }
            let Some(path) = app.update.path.clone() else {
                app.toast = Some(model::Toast {
                    message: "The update file is gone. Choose it again.".into(),
                    tone: "warn".into(),
                });
                return Task::none();
            };
            let reinstall = app.update.reinstall;
            app.begin_installing();
            Task::perform(install_file(path, reinstall), |m| m)
        }
        Message::InstallStarted(Ok(job)) => {
            app.job = job;
            app.service_available = true;
            Task::none()
        }
        Message::InstallStarted(Err(e)) => {
            app.update.state = UpdateState::Error;
            app.update.error_title = "The update was not installed".into();
            app.update.error_text = format!("{e} Nothing was changed.");
            app.job.clear();
            Task::none()
        }
        Message::JobProgress(job, progress, step, detail) => {
            app.on_job_progress(&job, progress, &step, &detail);
            Task::none()
        }
        Message::JobFinished(job, ok, message) => {
            app.on_job_finished(&job, ok, &message);
            Task::perform(refresh_service(), |s| {
                Message::StatusUpdate(s.unwrap_or(serde_json::Value::Null))
            })
        }
        Message::ClearUpdate => {
            app.job.clear();
            app.update = Default::default();
            Task::none()
        }
        Message::OpenVersions => {
            if !app.demo {
                let _ = std::process::Command::new("asimaos-manager")
                    .args(["--page", "versions"])
                    .spawn();
            }
            Task::none()
        }
        Message::DemoTick => {
            app.demo_tick = (app.demo_tick + 0.011).min(1.0);
            app.apply_demo_progress();
            if app.demo_tick >= 1.0 {
                app.toast = Some(model::Toast {
                    message: "Asima OS 2026.11.29.1 is ready. Restart to start using it.".into(),
                    tone: "ok".into(),
                });
            }
            Task::none()
        }
    }
}

fn start_verify_ui(app: &mut App, path: PathBuf) -> Task<Message> {
    if app.demo {
        app.set_demo_state("update-ready");
        return Task::none();
    }
    if !app.service_available && std::env::var_os("ASIMAOS_SERVICES_BUS").is_none() {
        app.needs_service("Checking an update file");
        return Task::none();
    }
    app.page = Page::Updates;
    app.toast = None;
    app.update.path = Some(path.clone());
    Task::perform(start_verify(path), |m| m)
}

/// The start-up options (the command line is read once; the closure below gets a copy).
#[derive(Clone)]
struct Boot {
    autotest_update: Option<PathBuf>,
    file: Option<PathBuf>,
    state: String,
    about: bool,
    dark: bool,
    demo: bool,
    screenshot: Option<PathBuf>,
    delay_ms: u64,
}

fn boot(b: Boot) -> (App, Task<Message>) {
    let page = if b.about { Page::About } else { Page::Updates };
    let mut app = App::new(b.demo, page, b.dark);
    app.autotest = b.autotest_update.is_some();
    app.screenshot = b.screenshot;
    app.delay_ms = b.delay_ms;
    let initial = b.autotest_update.or(b.file);
    if !b.state.is_empty() {
        app.set_demo_state(&b.state);
        return (app, Task::none());
    }
    match initial {
        Some(path) if !app.demo => {
            app.update.path = Some(path.clone());
            (app, Task::perform(start_verify(path), |m| m))
        }
        _ => {
            let refresh = if app.demo {
                Task::none()
            } else {
                Task::perform(refresh_service(), |s| {
                    Message::StatusUpdate(s.unwrap_or(serde_json::Value::Null))
                })
            };
            (app, refresh)
        }
    }
}

fn main() -> iced::Result {
    let a = parse_args();
    let demo = a.demo || !on_asima();
    let dark = is_dark(&a.theme);
    let page_is_about = a.page == "about";
    let window = window::Settings {
        size: Size::new(a.size.0, a.size.1),
        min_size: Some(Size::new(980.0, 640.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    };
    let options = Boot {
        autotest_update: a.autotest_update.clone(),
        file: a.file.clone(),
        state: a.state.clone(),
        about: page_is_about,
        dark,
        demo,
        screenshot: a.screenshot.clone(),
        delay_ms: a.delay,
    };
    iced::application(move || boot(options.clone()), update, view::view)
        .theme(theme)
        .subscription(subscription)
        .window(window)
        .title(|_app: &App| "Asima Updater".to_string())
        .run()
}
