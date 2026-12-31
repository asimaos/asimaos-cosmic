//! Asima Setup for Asima OS Cosmic (D69, D87): Windows programs, Android apps, developer tools,
//! containers, virtual machines, maintenance apps and Asima Hub. The same command line, pages and
//! shared App Center engine as the Qt app it replaces:
//!
//!   asimaos-setup-asima [--demo] [--theme system|light|dark] [--page PAGE] [--set-up KIND]
//!                       [--autostart] [--size WxH] [--screenshot FILE] [--delay MS]

mod model;
mod view;

use iced::window;
use iced::{Size, Subscription, Task};
use model::{page_for, welcome_here, App};
use std::path::Path;
use std::time::{Duration, Instant};
use view::Message;

struct Args {
    demo: bool,
    theme: String,
    page: String,
    set_up: String,
    autostart: bool,
    size: Option<(f32, f32)>,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        page: "start".into(),
        set_up: String::new(),
        autostart: false,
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
            "--set-up" => a.set_up = value(&args, &mut i),
            "--autostart" => a.autostart = true,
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
                println!("asimaos-setup-asima {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima Setup: Windows programs, Android apps, developer tools, containers and virtual machines.\n\
                     Usage: asimaos-setup-asima [--demo] [--theme system|light|dark] [--page PAGE] [--set-up KIND]\n\
                     \x20                          [--autostart] [--size WxH] [--screenshot FILE] [--delay MS]"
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

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Tick => {
            app.on_tick();
            if app.quit {
                return iced::exit();
            }
            Task::none()
        }
        Message::Go(page) => {
            app.page = page.to_string();
            Task::none()
        }
        Message::GetApp(id) => {
            app.get_app(&id);
            Task::none()
        }
        Message::OpenApp(id) => {
            app.open_app(&id);
            Task::none()
        }
        Message::SetUp(kind) => {
            app.set_up(kind);
            Task::none()
        }
        Message::Tool(kind, tool) => {
            app.tool(kind, tool);
            Task::none()
        }
        Message::CancelJob => {
            app.cancel_job(0);
            Task::none()
        }
        Message::CancelPending(key) => {
            app.cancel_pending(&key);
            Task::none()
        }
        Message::CreateContainer(id) => {
            app.create_container(&id);
            Task::none()
        }
        Message::OpenContainer(name) => {
            app.open_container(&name);
            Task::none()
        }
        Message::OpenSettings(area) => {
            app.open_settings(area);
            Task::none()
        }
        Message::OpenManager(page) => {
            app.open_manager(page);
            Task::none()
        }
        Message::OpenAppCenter(page) => {
            app.open_app_center(page);
            Task::none()
        }
        Message::GetHub => {
            app.get_hub();
            Task::none()
        }
        Message::OpenHub => {
            app.open_hub();
            Task::none()
        }
        Message::InstallPack(id) => {
            app.install_device_pack(&id);
            Task::none()
        }
        Message::RemovePack(id) => {
            app.remove_device_pack(&id);
            Task::none()
        }
        Message::ShowAtSignIn(on) => {
            app.set_show_at_sign_in(on);
            Task::none()
        }
        Message::DontShowAgain => {
            app.set_show_at_sign_in(false);
            app.quit = true;
            iced::exit()
        }
        Message::DismissToast => {
            app.toast = None;
            Task::none()
        }
        Message::CloseRequested(id) => {
            if app.job().busy {
                app.window_visible = false;
                window::set_mode(id, window::Mode::Hidden)
            } else {
                app.quit = true;
                iced::exit()
            }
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
    dark: bool,
    page: String,
    set_up: String,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn main() -> iced::Result {
    let a = parse_args();
    if a.autostart && !welcome_here() {
        return Ok(());
    }
    let demo = a.demo || !Path::new("/run/initramfs/slots").exists();
    let dark = is_dark(&a.theme);
    let mut page = a.page.clone();
    if !a.set_up.is_empty() {
        page = page_for(&a.set_up).to_string();
    }
    let size = a.size.unwrap_or((1240.0, 820.0));
    let boot = Boot {
        demo,
        dark,
        page,
        set_up: a.set_up,
        screenshot: a.screenshot,
        delay: a.delay,
    };
    let settings = window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(980.0, 640.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    };
    iced::application(
        move || {
            let b = boot.clone();
            let mut app = App::new(b.demo, b.dark, &b.page, &b.set_up, "");
            app.screenshot = b.screenshot.clone();
            app.delay_ms = b.delay;
            app.started = Instant::now();
            app
        },
        update,
        view::view,
    )
    .theme(theme)
    .subscription(subscription)
    .window(settings)
    .title(|_app: &App| "Asima Setup".to_string())
    .exit_on_close_request(false)
    .run()
}
