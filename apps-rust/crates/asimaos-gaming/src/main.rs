//! Asima Gaming for Asima OS Cosmic (D69, D87): power mode, CPU scheduler, game mode, controllers
//! and handheld controls. The same command line, pages and service contract as the Qt app it
//! replaces:
//!
//!   asimaos-gaming [--demo] [--theme system|light|dark] [--page PAGE] [--state DEMO]
//!                  [--size WxH] [--screenshot FILE] [--delay MS]

mod library;
mod model;
mod service;
mod sys;
mod tester;
mod view;

use iced::window;
use iced::{Size, Subscription, Task};
use model::App;
use std::path::Path;
use std::time::{Duration, Instant};
use view::{Message, SetVal};

struct Args {
    demo: bool,
    theme: String,
    page: String,
    state: String,
    size: Option<(f32, f32)>,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        page: "gaming".into(),
        state: String::new(),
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
                println!("asimaos-gaming {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima Gaming: power and scheduling for games, controllers and handheld controls.\n\
                     Usage: asimaos-gaming [--demo] [--theme system|light|dark] [--page gaming|games|controllers|handheld|about]\n\
                     \x20                    [--state laptop] [--size WxH] [--screenshot FILE] [--delay MS]"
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

/// Outside Asima OS the sample device makes more sense than a half-empty view. Tests that run the
/// services on a private bus (ASIMAOS_SERVICES_BUS=session) count as a real system.
fn on_asima_os() -> bool {
    Path::new("/run/initramfs/slots").exists() || std::env::var_os("ASIMAOS_SERVICES_BUS").is_some()
}

fn theme(app: &App) -> iced::Theme {
    app.palette().theme()
}

fn subscription(app: &App) -> Subscription<Message> {
    let mut subs: Vec<Subscription<Message>> =
        vec![iced::time::every(Duration::from_millis(60)).map(|_| Message::Tick)];
    if app.screenshot.is_some() && !app.screenshot_done {
        subs.push(iced::time::every(Duration::from_millis(150)).map(|_| Message::ScreenshotTick));
    }
    if app.toast.is_some() {
        subs.push(iced::time::every(Duration::from_millis(3800)).map(|_| Message::DismissToast));
    }
    Subscription::batch(subs)
}

fn to_service_value(v: SetVal) -> service::ServiceValue {
    match v {
        SetVal::Bool(b) => service::ServiceValue::Bool(b),
        SetVal::Int(n) => service::ServiceValue::Int(n),
        SetVal::Str(s) => service::ServiceValue::Str(s),
    }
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
            Task::none()
        }
        Message::Go(page) => {
            app.confirm = None;
            app.go(page);
            Task::none()
        }
        Message::PowerProfile(profile) => {
            app.set_power_profile(&profile);
            Task::none()
        }
        Message::Set(area, key, value) => {
            app.set(area, key, to_service_value(value));
            Task::none()
        }
        Message::GameMode(on) => {
            if on {
                app.ask_game_mode_on();
            } else {
                app.set("handheld", "gameMode", service::ServiceValue::Bool(false));
            }
            Task::none()
        }
        Message::SwitchGameMode => {
            app.ask_switch_game_mode();
            Task::none()
        }
        Message::Dongle(product) => {
            app.ask_dongle_firmware(&product);
            Task::none()
        }
        Message::SelectController(path) => {
            app.select_controller(&path);
            Task::none()
        }
        Message::ToggleTest => {
            if app.tester.active {
                app.stop_test();
            } else {
                app.start_test();
            }
            Task::none()
        }
        Message::StopTest => {
            app.stop_test();
            Task::none()
        }
        Message::Rumble => {
            let path = app.selected_controller.clone();
            if !path.is_empty() {
                app.rumble(&path, 500);
            }
            Task::none()
        }
        Message::PairController => {
            app.open_settings("kcm_bluetooth");
            Task::none()
        }
        Message::EditGame(id) => {
            if app.editing_game == id {
                app.editing_game.clear();
            } else {
                app.editing_game = id.clone();
                if let Some(g) = app.library.games.iter().find(|g| g.id == id) {
                    app.edit_power = g.profile.power.clone();
                    app.edit_scheduler = g.profile.scheduler.clone();
                } else {
                    app.edit_power.clear();
                    app.edit_scheduler.clear();
                }
            }
            Task::none()
        }
        Message::EditPower(v) => {
            app.edit_power = v;
            Task::none()
        }
        Message::EditScheduler(v) => {
            app.edit_scheduler = v;
            Task::none()
        }
        Message::SaveProfile => {
            let id = app.editing_game.clone();
            if let Some(name) = app
                .library
                .games
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.name.clone())
            {
                let power = app.edit_power.clone();
                let scheduler = app.edit_scheduler.clone();
                app.set_game_profile(&id, &name, &power, &scheduler);
                app.editing_game.clear();
            }
            Task::none()
        }
        Message::RemoveProfile => {
            let id = app.editing_game.clone();
            if let Some(name) = app
                .library
                .games
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.name.clone())
            {
                app.set_game_profile(&id, &name, "", "");
                app.editing_game.clear();
            }
            Task::none()
        }
        Message::OpenDisplaySettings => {
            app.open_display_settings();
            Task::none()
        }
        Message::OpenApp(command) => {
            app.open_app(command);
            Task::none()
        }
        Message::ConfirmCancel => {
            app.confirm = None;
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
    }
}

#[derive(Clone)]
struct Boot {
    demo: bool,
    dark: bool,
    page: String,
    state: String,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn main() -> iced::Result {
    let a = parse_args();
    let demo = a.demo || !on_asima_os();
    let dark = is_dark(&a.theme);
    let size = a.size.unwrap_or((1320.0, 860.0));
    let boot = Boot {
        demo,
        dark,
        page: a.page,
        state: a.state,
        screenshot: a.screenshot,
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
            let mut app = App::new(b.demo, b.dark, &b.page, &b.state);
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
    .title(|_app: &App| "Asima Gaming".to_string())
    .run()
}
