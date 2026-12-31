//! Initial Setup for Asima OS Cosmic (`asimaos-setup`, D59, D87): the first start after an
//! installation or a factory reset. Language, keyboard, time zone, computer name and account; it
//! can't be skipped or closed, and it ends with asimaos-setup-done.service. The same command line
//! and pages as the Qt app it replaces:
//!
//!   asimaos-setup [--demo] [--theme system|light|dark] [--page language|account|finish]
//!                 [--size WxH] [--screenshot FILE] [--delay MS]

mod model;
mod tz;
mod view;

use iced::window;
use iced::{Size, Subscription, Task};
use model::{App, Page, ProgressState};
use std::path::PathBuf;
use std::time::Duration;
use view::Message;

struct Args {
    demo: bool,
    theme: String,
    page: String,
    size: Option<(f32, f32)>,
    screenshot: Option<PathBuf>,
    delay: u64,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        page: "language".into(),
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
            "--version" => {
                println!("asimaos-setup {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Initial Setup: the first start after installation or factory reset.\n\
                     Usage: asimaos-setup [--demo] [--theme system|light|dark] [--page language|account|finish]\n\
                     \x20                    [--size WxH] [--screenshot FILE] [--delay MS]"
                );
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }
    a
}

/// Only the set-up account changes the system; anyone else (a developer) sees the demo.
fn on_setup_account() -> bool {
    std::env::var("USER")
        .map(|u| u == "asimaos-setup")
        .unwrap_or(false)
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
    let mut subs: Vec<Subscription<Message>> = Vec::new();
    if app.screenshot.is_some() && !app.screenshot_done {
        subs.push(iced::time::every(Duration::from_millis(150)).map(|_| Message::ScreenshotTick));
    }
    if app.progress.state == ProgressState::Done && !app.demo {
        subs.push(iced::time::every(Duration::from_millis(2500)).map(|_| Message::QuitNow));
    }
    Subscription::batch(subs)
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::LanguageSearch(v) => {
            app.language_search = v;
            Task::none()
        }
        Message::PickLanguage(id) => {
            app.set_language(&id);
            Task::none()
        }
        Message::KeyboardPicked(title) => {
            if let Some(k) = app.keyboards.iter().find(|k| k.title == title) {
                app.keyboard = k.id.clone();
                app.keyboard_touched = true;
            }
            Task::none()
        }
        Message::TimezoneSearch(v) => {
            app.timezone_search = v;
            Task::none()
        }
        Message::PickTimezone(id) => {
            app.timezone = id;
            app.timezone_touched = true;
            Task::none()
        }
        Message::FullName(v) => {
            app.full_name = v;
            if !app.username_touched {
                app.username = app.suggest_username(&app.full_name);
            }
            if !app.hostname_touched {
                app.hostname = app.suggest_hostname(&app.username);
            }
            Task::none()
        }
        Message::Username(v) => {
            app.username = v;
            app.username_touched = true;
            if !app.hostname_touched {
                app.hostname = app.suggest_hostname(&app.username);
            }
            Task::none()
        }
        Message::Hostname(v) => {
            app.hostname = v;
            app.hostname_touched = true;
            Task::none()
        }
        Message::Password(v) => {
            app.password = v;
            Task::none()
        }
        Message::PasswordRepeat(v) => {
            app.password_repeat = v;
            Task::none()
        }
        Message::Next => {
            app.page = match app.page {
                Page::Language => Page::Account,
                Page::Account => Page::Finish,
                Page::Finish => Page::Finish,
            };
            Task::none()
        }
        Message::Back => {
            app.page = match app.page {
                Page::Account => Page::Language,
                Page::Finish => Page::Account,
                Page::Language => Page::Language,
            };
            Task::none()
        }
        Message::Finish => {
            if app.progress.state == ProgressState::Working {
                return Task::none();
            }
            app.progress.state = ProgressState::Working;
            app.progress.step = "Language and keyboard".into();
            app.progress.message.clear();
            let demo = app.demo;
            let choices = app.choices();
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            tokio::spawn(async move {
                model::finish(demo, choices, tx).await;
            });
            Task::run(
                futures::stream::unfold(
                    rx,
                    |mut rx| async move { rx.recv().await.map(|m| (m, rx)) },
                ),
                |(state, step, message)| Message::Progress(state, step, message),
            )
        }
        Message::Progress(state, step, message) => {
            app.progress.state = match state {
                "working" => ProgressState::Working,
                "done" => ProgressState::Done,
                "error" => ProgressState::Error,
                _ => ProgressState::Idle,
            };
            if !step.is_empty() {
                app.progress.step = step;
            }
            if !message.is_empty() {
                app.progress.message = message;
            }
            if app.progress.state == ProgressState::Done {
                app.password.clear();
                app.password_repeat.clear();
            }
            Task::none()
        }
        Message::QuitNow => iced::exit(),
        Message::ScreenshotTick => screenshot_tick(app, app.screenshot.clone()),
        Message::ScreenshotSaved => iced::exit(),
        Message::Tick => Task::none(),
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

fn boot(demo: bool, dark: bool, page: String, screenshot: Option<PathBuf>, delay_ms: u64) -> App {
    let mut app = App::new(demo, dark, &page);
    app.screenshot = screenshot;
    app.screenshot_done = false;
    app.delay_ms = delay_ms;
    app.started = std::time::Instant::now();
    app
}

fn main() -> iced::Result {
    let a = parse_args();
    let demo = a.demo || !on_setup_account();
    let dark = is_dark(&a.theme);
    let mut settings = window::Settings {
        size: a
            .size
            .map(|(w, h)| Size::new(w, h))
            .unwrap_or_else(|| Size::new(1280.0, 800.0)),
        min_size: Some(Size::new(1024.0, 680.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    };
    // The whole screen unless a size or a screenshot was asked for (as the Qt app).
    settings.fullscreen = a.size.is_none() && a.screenshot.is_none();
    let options = (demo, dark, a.page.clone(), a.screenshot.clone(), a.delay);
    iced::application(
        move || {
            boot(
                options.0,
                options.1,
                options.2.clone(),
                options.3.clone(),
                options.4,
            )
        },
        update,
        view::view,
    )
    .theme(theme)
    .subscription(subscription)
    .window(settings)
    .title(|_app: &App| "Initial Setup".to_string())
    .exit_on_close_request(false)
    .run()
}
