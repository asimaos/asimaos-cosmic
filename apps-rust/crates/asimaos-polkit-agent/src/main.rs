//! Asima OS password dialog for Cosmic (D37, D87): the session's polkit agent, with fingerprint
//! and face buttons. The same window and words as the Qt app; the PAM conversation runs through
//! `polkit-agent-helper-1` and the biometric buttons ask `asimaos-faced` for a one-time token.
//!
//!   asimaos-polkit-agent [--demo] [--theme system|light|dark] [--state fingerprint|error]
//!                        [--screenshot FILE] [--delay MS]

mod agent;
mod view;

use agent::{Agent, Event, State, UiCommand};
use iced::window;
use iced::{Size, Subscription, Task};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use view::Message;

struct App {
    dark: bool,
    state: State,
    password: String,
    commands: Sender<UiCommand>,
    events: Arc<Mutex<Receiver<Event>>>,
    screenshot: Option<PathBuf>,
    delay_ms: u64,
    started: Instant,
    shot_done: bool,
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

struct Args {
    demo: bool,
    theme: String,
    state: String,
    screenshot: Option<PathBuf>,
    delay: u64,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        state: String::new(),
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
            "--state" => a.state = value(&args, &mut i),
            "--page" | "--size" => {
                let _ = value(&args, &mut i);
            }
            "--screenshot" => {
                let s = value(&args, &mut i);
                if !s.is_empty() {
                    a.screenshot = Some(PathBuf::from(s));
                }
            }
            "--delay" => a.delay = value(&args, &mut i).parse().unwrap_or(1800),
            "--version" => {
                println!("asimaos-polkit-agent {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima OS password dialog (polkit agent).\n\
                     Usage: asimaos-polkit-agent [--demo] [--theme system|light|dark] [--state fingerprint|error]\n\
                     \x20                           [--screenshot FILE] [--delay MS]"
                );
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }
    a
}

fn theme(app: &App) -> iced::Theme {
    if app.dark {
        iced::Theme::Dark
    } else {
        iced::Theme::Light
    }
}

fn subscription(_app: &App) -> Subscription<Message> {
    iced::time::every(Duration::from_millis(60)).map(|_| Message::Tick)
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Password(v) => {
            app.password = v;
            Task::none()
        }
        Message::Submit => {
            if app.password.is_empty() {
                return Task::none();
            }
            let _ = app
                .commands
                .send(UiCommand::Submit(std::mem::take(&mut app.password)));
            Task::none()
        }
        Message::Cancel => {
            let _ = app.commands.send(UiCommand::Cancel);
            Task::none()
        }
        Message::Identity(index) => {
            let _ = app.commands.send(UiCommand::SetIdentity(index));
            Task::none()
        }
        Message::Biometric(kind) => {
            let _ = app.commands.send(UiCommand::Biometric(kind));
            Task::none()
        }
        Message::Tick => {
            let rx = app.events.lock().unwrap();
            while let Ok(ev) = rx.try_recv() {
                if let Event::Changed(state) = ev {
                    let had_error = !app.state.error.is_empty();
                    let new_error = !state.error.is_empty() && state.error != app.state.error;
                    app.state = state;
                    if (new_error || had_error) && app.state.waiting {
                        app.password.clear();
                    }
                }
            }
            drop(rx);
            if let Some(path) = app.screenshot.clone() {
                if !app.shot_done && app.started.elapsed().as_millis() as u64 >= app.delay_ms {
                    app.shot_done = true;
                    return iced::window::oldest().and_then(move |id| {
                        let path = path.clone();
                        iced::window::screenshot(id).then(move |shot| {
                            let (w, h) = (shot.size.width, shot.size.height);
                            if let Some(img) = image::RgbaImage::from_raw(w, h, shot.rgba.to_vec())
                            {
                                let _ = img.save(&path);
                            }
                            Task::done(Message::Quit)
                        })
                    });
                }
            }
            Task::none()
        }
        Message::Quit => iced::exit(),
    }
}

fn main() -> iced::Result {
    let a = parse_args();
    let dark = is_dark(&a.theme);
    let demo_mode = a.demo || a.screenshot.is_some();
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<UiCommand>();
    let (ev_tx, ev_rx) = std::sync::mpsc::channel::<Event>();

    let initial_state = if demo_mode {
        agent::demo_initial(&a.state)
    } else {
        let tx = ev_tx.clone();
        let cmds = cmd_rx;
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio");
            rt.block_on(async move {
                let mut agent = Agent::new(false, tx.clone());
                if let Err(e) = agent.register().await {
                    eprintln!("asimaos-polkit-agent: polkit refused the registration ({e}); starting KDE's agent instead");
                    let _ = std::process::Command::new("/usr/lib/polkit-kde-authentication-agent-1").spawn();
                    std::process::exit(1);
                }
                let _ = tx.send(Event::Changed(agent.state()));
                loop {
                    while let Ok(c) = cmds.try_recv() {
                        let is_set = matches!(c, UiCommand::SetIdentity(_));
                        agent.command(c).await;
                        if is_set {
                            agent.start_session();
                            agent.read_methods().await;
                        }
                        let _ = tx.send(Event::Changed(agent.state()));
                    }
                    tokio::time::sleep(Duration::from_millis(40)).await;
                }
            });
        });
        State {
            active: true,
            ..Default::default()
        }
    };

    let events = Arc::new(Mutex::new(if demo_mode {
        let (_tx, rx) = std::sync::mpsc::channel::<Event>();
        rx
    } else {
        ev_rx
    }));
    let options = (dark, initial_state, a.screenshot.clone(), a.delay, events);
    iced::application(
        move || App {
            dark: options.0,
            state: options.1.clone(),
            password: String::new(),
            commands: cmd_tx.clone(),
            events: options.4.clone(),
            screenshot: options.2.clone(),
            delay_ms: options.3,
            started: Instant::now(),
            shot_done: false,
        },
        update,
        view::view,
    )
    .theme(theme)
    .subscription(subscription)
    .window(window::Settings {
        size: Size::new(480.0, 400.0),
        min_size: Some(Size::new(420.0, 280.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    })
    .title(|_app: &App| "Permission needed".to_string())
    .exit_on_close_request(false)
    .run()
}
