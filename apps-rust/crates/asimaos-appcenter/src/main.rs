//! Asima App Center for Asima OS Cosmic (D56, D87): every kind of software for Linux in one
//! place. The same command line, pages and shared software engine as the Qt app it replaces:
//!
//!   asimaos-appcenter [FILE] [--demo] [--theme system|light|dark] [--page store|installed|updates|sources|about]
//!                     [--state search|busy|file|details] [--search TEXT] [--update-all]
//!                     [--set-up KIND] [--check-updates] [--service] [--size WxH]
//!                     [--screenshot FILE] [--delay MS]

mod model;
mod view;

use iced::window;
use iced::{Size, Subscription, Task};
use model::{App, Page};
use std::path::Path;
use std::time::{Duration, Instant};
use view::Message;

struct Args {
    demo: bool,
    theme: String,
    page: String,
    state: String,
    update_all: bool,
    search: Option<String>,
    set_up: Option<String>,
    check_updates: bool,
    service: bool,
    size: Option<(f32, f32)>,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
    file: Option<String>,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        demo: false,
        theme: "system".into(),
        page: "store".into(),
        state: String::new(),
        update_all: false,
        search: None,
        set_up: None,
        check_updates: false,
        service: false,
        size: None,
        screenshot: None,
        delay: 1800,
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
            "--update-all" => a.update_all = true,
            "--search" => a.search = Some(value(&args, &mut i)),
            "--set-up" => a.set_up = Some(value(&args, &mut i)),
            "--check-updates" => a.check_updates = true,
            "--service" => a.service = true,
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
                println!("asimaos-appcenter {}", env!("ASIMAOS_APPS_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Asima App Center: every kind of software for Linux in one place.\n\
                     Usage: asimaos-appcenter [FILE] [--demo] [--theme system|light|dark] [--page PAGE] [--state DEMO]\n\
                     \x20                       [--search TEXT] [--update-all] [--set-up KIND] [--size WxH]\n\
                     \x20                       [--screenshot FILE] [--delay MS]"
                );
                std::process::exit(0);
            }
            other if !other.starts_with('-') && a.file.is_none() => {
                a.file = Some(other.to_string());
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
        iced::time::every(Duration::from_millis(110)).map(|_| Message::Tick),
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
            if app.initial_page == Page::Sources && app.refresh_sources_once {
                // The Sources page asks for the remotes when it first opens.
            }
            Task::none()
        }
        Message::Navigate(key) => {
            app.navigate(key);
            Task::none()
        }
        Message::ShowCategory(id) => {
            app.show_category(&id);
            Task::none()
        }
        Message::SearchInput(v) => {
            app.search_text = v;
            Task::none()
        }
        Message::SearchSubmit => {
            app.do_search();
            Task::none()
        }
        Message::RefreshInstalled => {
            app.ac.refresh_installed();
            Task::none()
        }
        Message::Install(it) => {
            app.install(&it);
            Task::none()
        }
        Message::CancelPending(key) => {
            app.ac.cancel_pending(&key);
            Task::none()
        }
        Message::Open(it) => {
            app.open(&it);
            Task::none()
        }
        Message::Remove(it) => {
            app.remove(&it);
            Task::none()
        }
        Message::Details(it) => {
            app.show_details(&it);
            Task::none()
        }
        Message::CloseDetails => {
            app.close_details();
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
        Message::CancelJob(i) => {
            app.ac.cancel(i);
            Task::none()
        }
        Message::Tool(kind, tool) => {
            app.tool(kind, tool);
            Task::none()
        }
        Message::FreeUpSpace => {
            app.ac.free_up_space();
            Task::none()
        }
        Message::SetSourceEnabled(kind, on) => {
            app.ac.set_source_enabled(&kind, on);
            Task::none()
        }
        Message::RemoteName(v) => {
            app.remote_name = v;
            Task::none()
        }
        Message::RemoteUrl(v) => {
            app.remote_url = v;
            Task::none()
        }
        Message::AddRemote => {
            let name = app.remote_name.trim().to_string();
            let url = app.remote_url.trim().to_string();
            app.ac.add_remote(&name, &url);
            app.remote_name.clear();
            app.remote_url.clear();
            Task::none()
        }
        Message::RemoveRemote(name, inst) => {
            app.confirm = Some(model::Confirm {
                title: format!("Remove {name}?"),
                text: "Its apps and updates no longer come to this computer. Apps installed from it must be removed first.".into(),
                confirm_text: "Remove".into(),
                tone: "warn",
                action: model::ConfirmAction::RemoveRemote(name, inst),
            });
            Task::none()
        }
        Message::SetRemoteEnabled(name, inst, on) => {
            app.ac.set_remote_enabled(&name, &inst, on);
            Task::none()
        }
        Message::CatalogueEdit(id, v) => {
            app.catalogue_edit.insert(id, v);
            Task::none()
        }
        Message::SaveCatalogue(id) => {
            let v = app.catalogue_edit.get(&id).cloned().unwrap_or_default();
            app.ac.set_catalogue(&id, &v);
            app.catalogue_edit
                .insert(id, v.trim().trim_end_matches('/').to_string());
            Task::none()
        }
        Message::RemoveCatalogue(id) => {
            app.ac.set_catalogue(&id, "");
            app.catalogue_edit.insert(id, String::new());
            Task::none()
        }
        Message::SetCatalogueFirst(id, first) => {
            app.ac.set_catalogue_first(&id, first);
            Task::none()
        }
        Message::CheckUpdates => {
            app.ac.check_updates();
            Task::none()
        }
        Message::UpdateKind(kind) => {
            app.ac.update_kind(kind);
            Task::none()
        }
        Message::UpdateAll => {
            app.ac.update_all();
            Task::none()
        }
        Message::OpenFlatpakSettings => {
            app.ac.open_flatpak_settings();
            Task::none()
        }
        Message::OpenUrl(url) => {
            app.ac.open_url(&url);
            Task::none()
        }
        Message::OpenUpdater => {
            app.ac.open_updater();
            Task::none()
        }
        Message::ClearHistory => {
            app.ac.clear_history();
            Task::none()
        }
        Message::KeepPrevious(on) => {
            app.ac.set_keep_previous_app_images(on);
            Task::none()
        }
        Message::CachesInMemory(on) => {
            app.ac.set_caches_in_memory(on);
            Task::none()
        }
        Message::ToggleFileCommand(on) => {
            app.file_as_command = on;
            Task::none()
        }
        Message::InstallFile => {
            let as_command = app.file_as_command;
            app.ac.install_file(as_command);
            Task::none()
        }
        Message::OpenSetup(kind) => {
            app.ac.open_setup(kind);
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
        Message::CloseRequested(id) => {
            if app.job().busy {
                app.window_visible = false;
                window::set_mode(id, window::Mode::Hidden)
            } else {
                app.quit = true;
                iced::exit()
            }
        }
    }
}

#[derive(Clone)]
struct Boot {
    demo: bool,
    dark: bool,
    page: String,
    state: String,
    file: Option<String>,
    search: Option<String>,
    update_all: bool,
    screenshot: Option<std::path::PathBuf>,
    delay: u64,
}

fn main() -> iced::Result {
    let a = parse_args();
    if a.check_updates {
        let mut ac = asimaos_appcenter::Engine::new(false, false);
        let count = ac.check_updates_quietly();
        if count > 0 {
            let _ = std::process::Command::new("notify-send")
                .args([
                    "-a",
                    "Asima App Center",
                    &format!("{count} app update(s)"),
                    "Updates for your apps are ready to install.",
                ])
                .spawn();
        }
        return Ok(());
    }
    if let Some(kind) = &a.set_up {
        if kind == "asimahub" {
            // Install Asima Hub without a window.
            let mut ac = asimaos_appcenter::Engine::new(false, false);
            ac.set_set_up_here(true);
            ac.get_asima_hub();
            let deadline = Instant::now() + Duration::from_secs(120);
            while ac.job().busy && Instant::now() < deadline {
                ac.poll();
                std::thread::sleep(Duration::from_millis(100));
            }
            ac.poll();
            let _ = ac.take_finished();
            return Ok(());
        }
        let ok = std::process::Command::new("asimaos-setup-asima")
            .args(["--set-up", kind])
            .spawn()
            .is_ok();
        std::process::exit(if ok { 0 } else { 1 });
    }
    let demo = a.demo || !Path::new("/run/initramfs/slots").exists();
    let dark = is_dark(&a.theme);
    let size = a.size.unwrap_or((1320.0, 860.0));
    let boot = Boot {
        demo,
        dark,
        page: a.page.clone(),
        state: a.state.clone(),
        file: a.file.clone(),
        search: if a.search.is_some() {
            a.search.clone()
        } else {
            None
        },
        update_all: a.update_all,
        screenshot: a.screenshot.clone(),
        delay: a.delay,
    };
    let settings = window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(1000.0, 660.0)),
        position: window::Position::Centered,
        ..window::Settings::default()
    };
    iced::application(
        move || {
            let b = boot.clone();
            let mut app = App::new(
                b.demo,
                b.dark,
                &b.page,
                &b.state,
                b.file.clone(),
                b.search.clone(),
                b.update_all,
            );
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
    .title(|_app: &App| "Asima App Center".to_string())
    .exit_on_close_request(false)
    .run()
}
