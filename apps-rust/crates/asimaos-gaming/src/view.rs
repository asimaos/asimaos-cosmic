//! Asima Gaming's screens in Asima UI: Gaming, Game profiles, Controllers, Handheld and About
//! (as apps/asimaos-gaming's Main.qml and pages), with the drawn live controller tester.

use crate::model::{App, Confirm, Page};
use crate::sys;
use crate::tester::PadState;
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::font::Weight;
use iced::widget::canvas;
use iced::widget::{column, container, row, text, Row, Space};
use iced::{Alignment, Color, Element, Length};

#[derive(Debug, Clone)]
pub enum SetVal {
    Bool(bool),
    Int(i32),
    Str(String),
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    ScreenshotTick,
    ScreenshotSaved,
    Go(Page),
    PowerProfile(String),
    Set(&'static str, &'static str, SetVal),
    GameMode(bool),
    SwitchGameMode,
    Dongle(String),
    SelectController(String),
    ToggleTest,
    StopTest,
    Rumble,
    PairController,
    EditGame(String),
    EditPower(String),
    EditScheduler(String),
    SaveProfile,
    RemoveProfile,
    OpenDisplaySettings,
    OpenApp(&'static str),
    ConfirmCancel,
    ConfirmYes,
    DismissToast,
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let current = if app.page == Page::Handheld && !app.handheld.supported {
        "gaming"
    } else {
        app.page.key()
    };
    let mut nav: Vec<(&'static str, String, Option<Message>)> = vec![
        ("gaming", "Gaming".into(), Some(Message::Go(Page::Gaming))),
        (
            "games",
            "Game profiles".into(),
            Some(Message::Go(Page::Games)),
        ),
        (
            "controllers",
            "Controllers".into(),
            Some(Message::Go(Page::Controllers)),
        ),
    ];
    if app.handheld.supported {
        nav.push((
            "handheld",
            "Handheld".into(),
            Some(Message::Go(Page::Handheld)),
        ));
    }
    nav.push(("about", "About".into(), Some(Message::Go(Page::About))));
    let sidebar = ui::sidebar(
        p,
        "Asima Gaming",
        app.device.model.clone(),
        Some("gaming"),
        current,
        nav,
        vec![sidebar_footer(app, p)],
    );
    let page_el: Element<'_, Message> = match app.page {
        Page::Gaming => gaming_page(app, p),
        Page::Games => games_page(app, p),
        Page::Controllers => controllers_page(app, p),
        Page::Handheld => {
            if app.handheld.supported {
                handheld_page(app, p)
            } else {
                gaming_page(app, p)
            }
        }
        Page::About => about_page(app, p),
    };
    let base: Element<'_, Message> = ui::shell(p, sidebar, page_el);
    let mut layers: Vec<Element<'_, Message>> = vec![base];
    if let Some(c) = &app.confirm {
        layers.push(confirm_layer(p, c));
    }
    if let Some((msg, tone)) = &app.toast {
        layers.push(toast_layer(p, msg, tone));
    }
    if layers.len() == 1 {
        layers.pop().unwrap()
    } else {
        iced::widget::stack(layers).into()
    }
}

// ─────────────────────────────────────────────────────────────── helpers

fn page_header<'a>(
    p: Palette,
    title: &str,
    subtitle: &str,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let texts: Element<'a, Message> = column![
        ui::title(p, title),
        if subtitle.is_empty() {
            Space::new().height(Length::Fixed(0.0)).into()
        } else {
            ui::wrapping_text(p, subtitle, ui::TEXT_LG - 1.0, Weight::Normal, Tone::Muted)
        },
    ]
    .spacing(8)
    .into();
    match action {
        Some(a) => row![
            container(texts).width(Length::Fill),
            container(a).align_y(Alignment::Center)
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into(),
        None => texts,
    }
}

fn overline<'a>(p: Palette, label: &str) -> Element<'a, Message> {
    ui::ui_text(p, label, ui::TEXT_XS, Weight::Semibold, Tone::Subtle)
}

fn page<'a>(p: Palette, children: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    ui::page(p, children)
}

#[allow(clippy::too_many_arguments)]
fn select_card<'a>(
    p: Palette,
    title: String,
    subtitle: String,
    detail: String,
    selected: bool,
    disabled_label: &str,
    action: Option<Message>,
    glyph: Option<(&'static str, &'static str)>,
    extra: Option<Element<'a, Message>>,
    pad: f32,
) -> Element<'a, Message> {
    let usable = disabled_label.is_empty() && action.is_some();
    let mut texts: Vec<Element<'a, Message>> = vec![ui::ui_text(
        p,
        title,
        ui::TEXT_LG,
        Weight::Semibold,
        if usable { Tone::Normal } else { Tone::Muted },
    )];
    if !subtitle.is_empty() {
        texts.push(ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !detail.is_empty() {
        texts.push(ui::wrapping_text(
            p,
            detail,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Subtle,
        ));
    }
    if let Some(ex) = extra {
        texts.push(ex);
    }
    let mut r = Row::new()
        .spacing(14)
        .align_y(Alignment::Start)
        .width(Length::Fill);
    if let Some((g, tone)) = glyph {
        r = r.push(ui::icon_tile(p, g, tone));
    }
    r = r.push(container(column(texts).spacing(3).width(Length::Fill)).width(Length::Fill));
    if !disabled_label.is_empty() {
        r = r.push(ui::pill(p, disabled_label, "neutral"));
    } else {
        let check_color = if selected {
            p.accent()
        } else {
            Color::TRANSPARENT
        };
        let marker = container(
            text(if selected { "✓" } else { "" })
                .size(14.0)
                .font(ui::bold())
                .color(p.text_on_accent()),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .center_x(Length::Fixed(24.0))
        .center_y(Length::Fixed(24.0))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(check_color)),
            border: iced::Border {
                color: if selected {
                    p.accent()
                } else {
                    p.border_strong()
                },
                width: if selected { 0.0 } else { 2.0 },
                radius: 999.0.into(),
            },
            ..container::Style::default()
        });
        r = r.push(marker);
    }
    let inner = container(r).padding(pad).width(Length::Fill);
    let enabled = action.is_some();
    let b = iced::widget::button(inner)
        .width(Length::Fill)
        .padding(0)
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            let bg = if selected {
                p.accent_soft()
            } else if hovered && enabled {
                p.surface_hover()
            } else if !enabled {
                p.surface_alt()
            } else {
                p.surface()
            };
            iced::widget::button::Style {
                background: Some(iced::Background::Color(bg)),
                text_color: p.text(),
                border: iced::Border {
                    color: if selected { p.accent() } else { p.border() },
                    width: if selected { 2.0 } else { 1.0 },
                    radius: ui::RADIUS_L.into(),
                },
                ..iced::widget::button::Style::default()
            }
        });
    match action {
        Some(m) => b.on_press(m).into(),
        None => b.into(),
    }
}

fn switch<'a>(p: Palette, on: bool, msg: Option<Message>) -> Element<'a, Message> {
    let knob = container(Space::new())
        .width(Length::Fixed(18.0))
        .height(Length::Fixed(18.0))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(Color::WHITE)),
            border: iced::Border {
                radius: 999.0.into(),
                ..iced::Border::default()
            },
            ..container::Style::default()
        });
    let mut inner = Row::new()
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::Center);
    if on {
        inner = inner.push(Space::new().width(Length::Fill)).push(knob);
    } else {
        inner = inner.push(knob).push(Space::new().width(Length::Fill));
    }
    let body = container(inner)
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(24.0))
        .padding(iced::Padding::from(3.0))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(if on {
                p.accent()
            } else {
                p.border_strong()
            })),
            border: iced::Border {
                radius: 999.0.into(),
                ..iced::Border::default()
            },
            ..container::Style::default()
        });
    let b = iced::widget::button(body)
        .padding(0)
        .style(move |_theme, _status| iced::widget::button::Style {
            background: None,
            text_color: Color::TRANSPARENT,
            border: iced::Border::default(),
            ..iced::widget::button::Style::default()
        });
    match msg {
        Some(m) => b.on_press(m).into(),
        None => b.into(),
    }
}

fn toggle_row<'a>(
    p: Palette,
    title: String,
    subtitle: String,
    on: bool,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let mut texts: Vec<Element<'a, Message>> = vec![ui::ui_text(
        p,
        title,
        ui::TEXT_MD,
        Weight::Medium,
        Tone::Normal,
    )];
    if !subtitle.is_empty() {
        texts.push(ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    row![
        container(column(texts).spacing(2).width(Length::Fill)).width(Length::Fill),
        container(switch(p, on, msg)).align_y(Alignment::Center)
    ]
    .spacing(16)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn styled_slider<'a>(
    p: Palette,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    iced::widget::slider(range, value, on_change)
        .step(step)
        .width(Length::Fill)
        .style(move |_theme, _status| iced::widget::slider::Style {
            rail: iced::widget::slider::Rail {
                backgrounds: (
                    iced::Background::Color(p.brand_from()),
                    iced::Background::Color(p.border()),
                ),
                width: 6.0,
                border: iced::Border {
                    radius: 3.0.into(),
                    ..iced::Border::default()
                },
            },
            handle: iced::widget::slider::Handle {
                shape: iced::widget::slider::HandleShape::Circle { radius: 11.0 },
                background: iced::Background::Color(Color::WHITE),
                border_width: 2.0,
                border_color: p.accent(),
            },
        })
        .into()
}

fn chips<'a>(
    p: Palette,
    options: Vec<(String, String)>,
    current: String,
    make: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let mut r = Row::new().spacing(8).width(Length::Fill);
    for (id, label) in options {
        let chosen = id == current;
        let b = iced::widget::button(
            text(label)
                .size(ui::TEXT_MD)
                .font(if chosen { ui::semibold() } else { ui::font() })
                .color(if chosen { p.text_on_accent() } else { p.text() }),
        )
        .padding(iced::Padding::from([6.0, 14.0]))
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if chosen {
                    p.accent()
                } else if hovered {
                    p.surface_hover()
                } else {
                    p.surface()
                })),
                text_color: if chosen { p.text_on_accent() } else { p.text() },
                border: iced::Border {
                    color: if chosen {
                        p.accent()
                    } else {
                        p.border_strong()
                    },
                    width: if chosen { 0.0 } else { 1.0 },
                    radius: 999.0.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })
        .on_press(make(id));
        r = r.push(b);
    }
    r.into()
}

fn banner_action<'a>(
    p: Palette,
    tone: &'static str,
    title: String,
    body: String,
    button_label: String,
    msg: Message,
) -> Element<'a, Message> {
    let texts = column![
        ui::ui_text(p, title, ui::TEXT_MD, Weight::Semibold, Tone::Normal),
        ui::wrapping_text(p, body, ui::TEXT_SM, Weight::Normal, Tone::Muted),
    ]
    .spacing(3)
    .width(Length::Fill);
    container(
        row![
            container(texts).width(Length::Fill),
            container(ui::button(
                p,
                button_label,
                ButtonKind::Secondary,
                Some(msg)
            ))
            .align_y(Alignment::Center)
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding(iced::Padding::from([12.0, 14.0]))
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(iced::Background::Color(p.tone_soft(tone))),
        border: iced::Border {
            color: ui::alpha(p.tone_color(tone), 0.35),
            width: 1.0,
            radius: ui::RADIUS_L.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn sidebar_footer<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let count = app.controllers.len();
    let title = if count > 0 {
        format!("{count} controller{}", if count == 1 { "" } else { "s" })
    } else {
        "No controller".to_string()
    };
    let subtitle = if app.battery.present {
        format!("Battery {} %", app.battery.percent)
    } else if app.demo {
        "Demo device".to_string()
    } else {
        "Plugged in".to_string()
    };
    let content = row![
        ui::icon_tile(p, "◉", "accent"),
        column![
            ui::ui_text(p, title, ui::TEXT_SM, Weight::Semibold, Tone::Normal),
            ui::ui_text(p, subtitle, ui::TEXT_XS, Weight::Normal, Tone::Muted),
        ]
        .spacing(0)
        .width(Length::Fill)
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    container(content)
        .padding(12.0)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(p.surface())),
            border: iced::Border {
                color: p.border(),
                width: 1.0,
                radius: (ui::RADIUS_L - 2.0).into(),
            },
            ..container::Style::default()
        })
        .into()
}

// ─────────────────────────────────────────────────────────────── Gaming page

fn gaming_page<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let g = &app.gaming;
    let mut children: Vec<Element<'a, Message>> = vec![
        page_header(
            p,
            "Gaming",
            "Performance, scheduling and graphics: tuned for play, without breaking anything else.",
            None,
        ),
        overline(p, "POWER MODE"),
    ];

    let power_modes = [
        (
            "power-saver",
            "Power saver",
            "Longest battery, cooler and quieter",
            "◔",
        ),
        (
            "balanced",
            "Balanced",
            "Fast when needed, efficient otherwise",
            "◑",
        ),
        (
            "performance",
            "Performance",
            "Highest clocks for games and builds",
            "◕",
        ),
    ];
    let mut power_row = Row::new().spacing(14).width(Length::Fill);
    for (id, title, detail, glyph) in power_modes {
        let usable = app.power.available;
        let action = if usable {
            Some(Message::PowerProfile(id.to_string()))
        } else {
            None
        };
        power_row = power_row.push(
            container(select_card(
                p,
                title.to_string(),
                detail.to_string(),
                String::new(),
                app.power.profile == id,
                if usable { "" } else { "Unavailable" },
                action,
                Some((glyph, "accent")),
                None,
                18.0,
            ))
            .width(Length::Fill),
        );
    }
    children.push(power_row.into());

    // CPU scheduler
    let scheduler_options = [
        (
            "default",
            "Standard",
            "Linux's built-in scheduler, good for everything",
        ),
        ("lavd", "Gaming", "scx_lavd: lowest latency for games"),
        (
            "bpfland",
            "Desktop",
            "scx_bpfland: snappy apps under heavy load",
        ),
    ];
    let mut sched_row = Row::new().spacing(12).width(Length::Fill);
    for (id, title, detail) in scheduler_options {
        let allowed = g.scheduler_available || id == "default";
        sched_row = sched_row.push(
            container(select_card(
                p,
                title.to_string(),
                detail.to_string(),
                String::new(),
                g.scheduler == id,
                if allowed { "" } else { "Later" },
                if allowed {
                    Some(Message::Set(
                        "gaming",
                        "scheduler",
                        SetVal::Str(id.to_string()),
                    ))
                } else {
                    None
                },
                None,
                None,
                14.0,
            ))
            .width(Length::Fill),
        );
    }
    let mut sched_actions: Vec<Element<'a, Message>> = Vec::new();
    if !g.scheduler_available {
        sched_actions.push(ui::pill(p, "Not on this computer", "neutral"));
    }
    let scheduler_card = ui::titled_card(
        p,
        "CPU scheduler",
        "Decides which program runs next. The gaming scheduler is on from the start: it keeps frame times smooth even while something compiles in the background. Your choice stays after a restart.",
        "neutral",
        None,
        sched_actions,
        vec![sched_row.into()],
    );
    children.push(scheduler_card);

    // In games + Graphics
    let mut games_body: Vec<Element<'a, Message>> = vec![ui::list_row(
        p,
        "Game boost",
        if g.gamemode_clients > 0 {
            format!(
                "Boosting {} game(s) right now (Feral GameMode)",
                g.gamemode_clients
            )
        } else {
            "Games that ask for it run faster while they play (Feral GameMode)".into()
        },
        if g.gamemode { "Ready" } else { "Not running" },
        if g.gamemode { "ok" } else { "neutral" },
    )];
    games_body.push(ui::list_row(
        p,
        "Fast Windows-game sync (ntsync)",
        "Makes games running through Proton smoother",
        if g.ntsync { "Active" } else { "Not available" },
        if g.ntsync { "ok" } else { "warn" },
    ));
    if g.shader_cache > 0.0 {
        games_body.push(ui::list_row(
            p,
            "Shader cache",
            "Pre-compiled shaders make games stutter less",
            ui::bytes(g.shader_cache),
            "neutral",
        ));
    }
    let games_card = ui::titled_card(p, "In games", "", "accent", None, vec![], games_body);
    let mut graphics_body: Vec<Element<'a, Message>> = Vec::new();
    for gpu in &app.device.gpus {
        graphics_body.push(ui::list_row(
            p,
            if gpu.name.is_empty() {
                "Graphics".to_string()
            } else {
                gpu.name.clone()
            },
            format!(
                "Driver: {}",
                if gpu.driver.is_empty() {
                    "–"
                } else {
                    gpu.driver.as_str()
                }
            ),
            if app.device.gpus.len() > 1 {
                if gpu.primary {
                    "Desktop".to_string()
                } else {
                    "Games".to_string()
                }
            } else {
                "In use".to_string()
            },
            "ok",
        ));
    }
    if g.hybrid {
        graphics_body.push(ui::list_row(
            p,
            "Two GPUs",
            "Games and Steam start on the dedicated GPU; the desktop stays on the efficient one",
            "",
            "neutral",
        ));
    }
    let graphics_card = ui::titled_card(p, "Graphics", "", "info", None, vec![], graphics_body);
    children.push(
        row![
            container(games_card).width(Length::Fill),
            container(graphics_card).width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );

    if g.steam && app.game_mode_available() {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        if app.handheld.supported {
            body.push(toggle_row(
                p,
                "Start in game mode".into(),
                "Switching on goes straight into Steam, without signing in: anyone who turns this device on can play and use your Steam account. The disk's passphrase or TPM unlock still protect your files at start-up.".into(),
                app.handheld.game_mode,
                Some(Message::GameMode(!app.handheld.game_mode)),
            ));
        }
        children.push(ui::titled_card(
            p,
            "Game mode",
            "Steam's full-screen interface as the whole screen, like a games console, in gamescope as on SteamOS. In Steam, Power → Switch to Desktop brings you back.",
            "accent",
            None,
            vec![ui::button(
                p,
                "Switch to game mode",
                ButtonKind::Secondary,
                Some(Message::SwitchGameMode),
            )],
            body,
        ));
    }

    children.push(banner_action(
        p,
        "accent",
        if g.steam {
            "Steam is installed".into()
        } else {
            "Get your games".into()
        },
        "Steam, Heroic (Epic, GOG) and Lutris come from Flathub, in Asima App Center. Asima OS already has the drivers, the game boost and controller support they need.".into(),
        "Asima App Center".into(),
        Message::OpenApp("asimaos-appcenter --page store"),
    ));

    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Game profiles

fn store_name(store: &str) -> &'static str {
    match store {
        "epic" => "Epic",
        "gog" => "GOG",
        _ => "Steam",
    }
}

fn power_name(p: &str) -> &'static str {
    match p {
        "performance" => "Performance",
        "power-saver" => "Power saver",
        "balanced" => "Balanced",
        _ => "",
    }
}

fn scheduler_name(s: &str) -> &'static str {
    match s {
        "lavd" => "Gaming scheduler",
        "bpfland" => "Desktop scheduler",
        "default" => "Standard scheduler",
        _ => "",
    }
}

fn profile_summary(power: &str, scheduler: &str) -> String {
    [power_name(power), scheduler_name(scheduler)]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn divider<'a>(p: Palette) -> Element<'a, Message> {
    container(Space::new().height(1.0))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(p.border())),
            ..container::Style::default()
        })
        .into()
}

fn games_page<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let games: Vec<&crate::library::Game> = app
        .library
        .games
        .iter()
        .filter(|g| g.kind == "game")
        .collect();
    let tools: Vec<&crate::library::Game> = app
        .library
        .games
        .iter()
        .filter(|g| g.kind == "tool")
        .collect();

    let mut children: Vec<Element<'a, Message>> = vec![
        page_header(
            p,
            "Game profiles",
            "A power mode and a CPU scheduler for a Steam game, on while it runs; yours come back when it ends.",
            None,
        ),
        ui::banner(
            p,
            "Profiles follow the game",
            "While a game with a profile runs, its power mode and scheduler are on; when it ends, yours come back. In game mode, Steam's own per-game settings (the quick-access menu → Performance) also limit the frame rate.",
            "info",
        ),
    ];

    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for (i, g) in games.iter().enumerate() {
        let open = app.editing_game == g.id;
        let summary = profile_summary(&g.profile.power, &g.profile.scheduler);
        let sub = if summary.is_empty() {
            store_name(&g.store).to_string()
        } else {
            summary.clone()
        };
        let mut right = Row::new().spacing(10).align_y(Alignment::Center);
        if !summary.is_empty() {
            right = right.push(ui::pill(p, "Profile", "accent"));
        }
        if g.store == "steam" {
            right = right.push(ui::button(
                p,
                if open { "Close" } else { "Profile" },
                ButtonKind::Ghost,
                Some(Message::EditGame(g.id.clone())),
            ));
        }
        let head = row![
            container(
                column![
                    ui::ui_text(p, g.name.clone(), ui::TEXT_MD, Weight::Medium, Tone::Normal),
                    ui::ui_text(p, sub, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill)
            )
            .width(Length::Fill),
            right
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        body.push(
            container(head)
                .padding(iced::Padding::from([10.0, 0.0]))
                .width(Length::Fill)
                .into(),
        );
        if open {
            let chips_power = chips(
                p,
                vec![
                    ("".into(), "Keep mine".into()),
                    ("power-saver".into(), "Power saver".into()),
                    ("balanced".into(), "Balanced".into()),
                    ("performance".into(), "Performance".into()),
                ],
                app.edit_power.clone(),
                Message::EditPower,
            );
            let chips_sched = chips(
                p,
                vec![
                    ("".into(), "Keep mine".into()),
                    ("lavd".into(), "Gaming".into()),
                    ("bpfland".into(), "Desktop".into()),
                    ("default".into(), "Standard".into()),
                ],
                app.edit_scheduler.clone(),
                Message::EditScheduler,
            );
            let mut btns = row![ui::button(
                p,
                "Save profile",
                ButtonKind::Primary,
                Some(Message::SaveProfile)
            )]
            .spacing(10);
            if !summary.is_empty() {
                btns = btns.push(ui::button(
                    p,
                    "Remove profile",
                    ButtonKind::Ghost,
                    Some(Message::RemoveProfile),
                ));
            }
            let editor = column![
                ui::ui_text(
                    p,
                    "Power mode while it runs",
                    ui::TEXT_SM,
                    Weight::Normal,
                    Tone::Muted
                ),
                chips_power,
                ui::ui_text(
                    p,
                    "Scheduler while it runs",
                    ui::TEXT_SM,
                    Weight::Normal,
                    Tone::Muted
                ),
                chips_sched,
                btns,
            ]
            .spacing(10);
            body.push(
                container(container(editor).padding(iced::Padding {
                    left: 52.0,
                    bottom: 14.0,
                    ..iced::Padding::ZERO
                }))
                .width(Length::Fill)
                .into(),
            );
        }
        if !open && i + 1 < games.len() {
            body.push(divider(p));
        }
    }
    if games.is_empty() {
        body.push(ui::wrapping_text(
            p,
            "No games installed yet. Steam and Heroic come from Asima App Center.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !tools.is_empty() {
        let total: f64 = tools.iter().map(|t| t.size.max(0.0)).sum();
        body.push(ui::wrapping_text(
            p,
            format!(
                "Steam's tools (Proton and runtimes) take another {}.",
                ui::bytes(total)
            ),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Subtle,
        ));
    }
    children.push(ui::titled_card(
        p,
        "Games",
        "",
        "accent",
        None,
        vec![],
        body,
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Controllers

fn bus_label(c: &crate::sys::Controller) -> String {
    let how = match c.bus.as_str() {
        "bluetooth" => "Bluetooth",
        "usb" => "USB (cable or receiver)",
        "wireless" => "Xbox Wireless Adapter",
        _ => "Built in",
    };
    let kind = match c.input.as_str() {
        "dinput" => format!("{how} · DirectInput"),
        "xinput" => format!("{how} · XInput"),
        _ => how.to_string(),
    };
    if c.driver.is_empty() {
        kind
    } else {
        format!("{kind} · driver: {}", c.driver)
    }
}

fn controller_card<'a>(app: &App, p: Palette, c: &crate::sys::Controller) -> Element<'a, Message> {
    let selected = app.selected_controller == c.path;
    let subtitle = bus_label(c);
    let mut extra: Vec<Element<'a, Message>> = Vec::new();
    if c.battery >= 0 {
        let pct = c.battery as f32 / 100.0;
        let tone = if c.battery < 20 { "warn" } else { "ok" };
        let label = if c.charging {
            format!("{} % · charging", c.battery)
        } else {
            format!("{} %", c.battery)
        };
        extra.push(
            row![
                container(ui::progress(p, pct, tone)).width(Length::Fill),
                ui::ui_text(p, label, ui::TEXT_SM, Weight::Semibold, Tone::Normal),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
    }
    let glyph = if c.bus == "bluetooth" {
        ("≋", "info")
    } else {
        ("◉", "info")
    };
    let extra_el: Option<Element<'a, Message>> = if extra.is_empty() {
        None
    } else {
        Some(column(extra).spacing(6).width(Length::Fill).into())
    };
    select_card(
        p,
        c.name.clone(),
        subtitle,
        String::new(),
        selected,
        "",
        Some(Message::SelectController(c.path.clone())),
        Some(glyph),
        extra_el,
        16.0,
    )
}

fn controllers_page<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Controllers",
        "Every gamepad you connect: battery, a live button test, rumble and lights.",
        Some(ui::button(
            p,
            "Pair a controller",
            ButtonKind::Secondary,
            Some(Message::PairController),
        )),
    )];

    if app.controllers.is_empty() {
        children.push(ui::banner(
            p,
            "No controllers connected",
            "Plug one in with a cable or its wireless receiver, or pair it over Bluetooth. XInput and DirectInput controllers, Xbox, PlayStation, Nintendo, 8BitDo and most others work right away.",
            "info",
        ));
    }
    for u in &app.unclaimed {
        let kind_text = if u.kind == "gip" {
            "A wired Xbox One-type controller that the usual driver doesn't know. Asima OS gives it xone's wired driver a few seconds after it is plugged in; if this stays, unplug it and plug it in again, then mention these details in a problem report."
        } else {
            "An Xbox 360-type controller that no driver took. Unplug it and plug it in again; if this stays, mention these details in a problem report."
        };
        children.push(ui::banner(
            p,
            format!("No driver for {} ({}:{})", u.name, u.vendor, u.product),
            format!(
                "{kind_text}\nUSB {}:{} · interface {} · made by {}",
                u.vendor,
                u.product,
                if u.interface.is_empty() {
                    "?"
                } else {
                    u.interface.as_str()
                },
                if u.maker.is_empty() {
                    "?"
                } else {
                    u.maker.as_str()
                }
            ),
            "warn",
        ));
    }
    if app.dongles.iter().any(|d| !d.driver) {
        children.push(ui::banner(
            p,
            "The Xbox Wireless Adapter isn't supported in this version",
            "Its driver didn't build for this version's Linux kernel. Use your controller over Bluetooth or with a USB cable until an update brings the driver back.",
            "warn",
        ));
    }
    for d in app.dongles.iter().filter(|d| d.driver && !d.firmware) {
        children.push(banner_action(
            p,
            "warn",
            "The Xbox Wireless Adapter needs its firmware".into(),
            "Its firmware is Microsoft's, so Asima OS can't include it. Asima Gaming can download it from Microsoft (Windows Update); using it means accepting Microsoft's terms of use.".into(),
            "Download from Microsoft".into(),
            Message::Dongle(d.product.clone()),
        ));
    }

    if !app.controllers.is_empty() {
        let mut left = column![].spacing(12).width(Length::Fill);
        for c in &app.controllers {
            left = left.push(controller_card(app, p, c));
        }
        let current = app.current_controller();
        let kind = current
            .map(|c| c.kind.clone())
            .unwrap_or_else(|| "xbox".into());
        let current_name = current.map(|c| c.name.clone()).unwrap_or_default();
        let active = app.tester.active;
        let mut test_actions: Vec<Element<'a, Message>> = Vec::new();
        if active {
            test_actions.push(ui::pill(p, "Live", "ok"));
        }
        let visual: Element<'a, Message> = container(
            canvas(PadVisual {
                state: app.tester.state.clone(),
                kind,
                active,
                p,
            })
            .width(Length::Fixed(440.0))
            .height(Length::Fixed(270.0)),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .into();
        let lx = app.tester.state.lx;
        let ly = app.tester.state.ly;
        let mut control_buttons = row![
            ui::button(
                p,
                if active { "Stop test" } else { "Start test" },
                if active {
                    ButtonKind::Secondary
                } else {
                    ButtonKind::Primary
                },
                if app.selected_controller.is_empty() {
                    None
                } else if active {
                    Some(Message::StopTest)
                } else {
                    Some(Message::ToggleTest)
                },
            ),
            ui::button(
                p,
                "Rumble",
                ButtonKind::Secondary,
                if app.selected_controller.is_empty() {
                    None
                } else {
                    Some(Message::Rumble)
                },
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let stick_text: Element<'a, Message> = container(ui::ui_text(
            p,
            format!("Left stick {lx:.2}, {ly:.2}"),
            ui::TEXT_XS,
            Weight::Normal,
            Tone::Subtle,
        ))
        .padding(iced::Padding {
            left: 12.0,
            ..iced::Padding::ZERO
        })
        .into();
        control_buttons = control_buttons.push(stick_text);
        let controls: Element<'a, Message> = control_buttons.width(Length::Fill).into();
        let test_subtitle = if active {
            format!("Press buttons and move the sticks on {current_name}")
        } else {
            "See every button, stick and trigger respond live".into()
        };
        let test_card = ui::titled_card(
            p,
            "Test",
            test_subtitle,
            "neutral",
            None,
            test_actions,
            vec![visual, controls],
        );
        children.push(
            row![
                container(left).width(Length::FillPortion(4)),
                container(test_card).width(Length::FillPortion(6)),
            ]
            .spacing(20)
            .align_y(Alignment::Start)
            .width(Length::Fill)
            .into(),
        );
    }

    // Options
    let behaviour_body: Vec<Element<'a, Message>> = vec![
        toggle_row(
            p,
            "Use a controller as mouse and keyboard".into(),
            "On the desktop: the right stick moves the pointer, the triggers click, the left stick scrolls, A is Enter and B is Escape. Paused while Steam or a game runs.".into(),
            app.controller_options.desktop_controls,
            Some(Message::Set(
                "controllers",
                "desktopControls",
                SetVal::Bool(!app.controller_options.desktop_controls),
            )),
        ),
        column![
            row![
                container(ui::ui_text(
                    p,
                    "Rumble strength",
                    ui::TEXT_MD,
                    Weight::Medium,
                    Tone::Normal
                ))
                .width(Length::Fill),
                ui::ui_text(
                    p,
                    format!("{} %", app.controller_options.rumble),
                    ui::TEXT_MD,
                    Weight::Normal,
                    Tone::Muted
                ),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
            styled_slider(
                p,
                0.0..=100.0,
                app.controller_options.rumble as f32,
                10.0,
                |v| {
                    Message::Set(
                        "controllers",
                        "rumble",
                        SetVal::Int(v.round() as i32),
                    )
                },
            ),
        ]
        .spacing(4)
        .into(),
    ];
    let behaviour = ui::titled_card(p, "Behaviour", "", "neutral", None, vec![], behaviour_body);
    let store = match sys::desktop_kind() {
        "cosmic" => "COSMIC Store",
        "kde" => "Discover",
        _ => "the software centre",
    };
    let supported_body: Vec<Element<'a, Message>> = vec![
        ui::list_row(
            p,
            "Xbox",
            "USB, Bluetooth and the Xbox Wireless Adapter (its firmware from Microsoft, on request)",
            "Ready",
            "ok",
        ),
        ui::list_row(
            p,
            "PlayStation (DualSense, DualShock 4)",
            "Light bar, rumble, touchpad and motion",
            "Ready",
            "ok",
        ),
        ui::list_row(
            p,
            "Nintendo Switch Pro, Joy-Con",
            "USB and Bluetooth",
            "Ready",
            "ok",
        ),
        ui::list_row(
            p,
            "8BitDo and others",
            format!("Firmware updates through {store}"),
            "Ready",
            "ok",
        ),
    ];
    let supported = ui::titled_card(
        p,
        "Supported controllers",
        "",
        "ok",
        None,
        vec![],
        supported_body,
    );
    children.push(
        row![
            container(behaviour).width(Length::Fill),
            container(supported).width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );

    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Handheld

fn handheld_page<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let h = &app.handheld;
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Handheld",
        &format!(
            "Power and controls for {}. Change them in the middle of a game.",
            if app.device.model.is_empty() {
                "this handheld"
            } else {
                app.device.model.as_str()
            }
        ),
        None,
    )];

    // Power limit
    let max_watts = if h.tdp_max > 0 { h.tdp_max } else { 30 };
    let presets = [
        ("silent", "Silent", 10, "Quiet, longest play"),
        ("balanced", "Balanced", 17, "Most games"),
        ("turbo", "Turbo", 25, "Demanding games"),
        ("max", "Max", max_watts, "Plugged in"),
    ];
    let mut preset_row = Row::new().spacing(12).width(Length::Fill);
    for (id, title, watts, detail) in presets {
        preset_row = preset_row.push(
            container(select_card(
                p,
                title.to_string(),
                format!("{watts} W"),
                detail.to_string(),
                h.preset == id,
                "",
                Some(Message::Set(
                    "handheld",
                    "preset",
                    SetVal::Str(id.to_string()),
                )),
                None,
                None,
                14.0,
            ))
            .width(Length::Fill),
        );
    }
    let min_w = if h.tdp_min > 0 { h.tdp_min } else { 5 };
    let current_tdp = if h.tdp > 0 { h.tdp } else { 15 };
    let custom = column![
        row![
            container(ui::ui_text(
                p,
                "Custom",
                ui::TEXT_MD,
                Weight::Medium,
                Tone::Normal
            ))
            .width(Length::Fill),
            ui::ui_text(
                p,
                format!("{current_tdp} W"),
                ui::TEXT_LG,
                Weight::Bold,
                Tone::Accent
            ),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
        styled_slider(
            p,
            min_w as f32..=max_watts as f32,
            current_tdp as f32,
            1.0,
            |v| Message::Set("handheld", "tdp", SetVal::Int(v.round() as i32)),
        ),
        row![
            container(ui::ui_text(
                p,
                format!("{min_w} W"),
                ui::TEXT_XS,
                Weight::Normal,
                Tone::Subtle
            ))
            .width(Length::Fill),
            ui::ui_text(
                p,
                format!("{max_watts} W"),
                ui::TEXT_XS,
                Weight::Normal,
                Tone::Subtle
            ),
        ]
        .width(Length::Fill),
    ]
    .spacing(4)
    .width(Length::Fill);
    children.push(ui::titled_card(
        p,
        "Power limit",
        "How many watts the chip may use. More power means more frames per second, but more heat, fan noise and battery use.",
        "neutral",
        None,
        vec![],
        vec![preset_row.into(), custom.into()],
    ));

    // Screen and frames + Cooling
    let mut screen_body: Vec<Element<'a, Message>> = Vec::new();
    if h.refresh_options.len() > 1 {
        screen_body.push(ui::ui_text(
            p,
            "Refresh rate",
            ui::TEXT_MD,
            Weight::Medium,
            Tone::Normal,
        ));
        let options: Vec<(String, String)> = h
            .refresh_options
            .iter()
            .map(|r| (r.to_string(), format!("{r} Hz")))
            .collect();
        screen_body.push(chips(p, options, h.refresh.to_string(), |id| {
            Message::Set(
                "handheld",
                "refresh",
                SetVal::Int(id.parse().unwrap_or(h.refresh)),
            )
        }));
    }
    screen_body.push(toggle_row(
        p,
        "Sharper upscaling (FSR)".into(),
        "Steam games set to a lower resolution in full screen are scaled up and sharpened (Proton)"
            .into(),
        h.fsr,
        Some(Message::Set("handheld", "fsr", SetVal::Bool(!h.fsr))),
    ));
    let screen_card = ui::titled_card(
        p,
        "Screen and frames",
        "",
        "info",
        None,
        vec![],
        screen_body,
    );

    let mut cooling_body: Vec<Element<'a, Message>> = Vec::new();
    if !h.fan_modes.is_empty() {
        cooling_body.push(ui::ui_text(
            p,
            "Fan",
            ui::TEXT_MD,
            Weight::Medium,
            Tone::Normal,
        ));
        cooling_body.push(chips(
            p,
            vec![
                ("auto".into(), "Automatic".into()),
                ("max".into(), "Full speed".into()),
            ],
            h.fan.clone(),
            |id| Message::Set("handheld", "fan", SetVal::Str(id)),
        ));
    }
    let cpu = if app.thermals.cpu < 0.0 {
        0.0
    } else {
        app.thermals.cpu
    };
    cooling_body.push(ui::list_row(
        p,
        "Processor",
        "",
        format!("{} °C", cpu.round() as i32),
        if cpu >= 85.0 { "warn" } else { "ok" },
    ));
    let fans_text = if app.thermals.fans.is_empty() {
        "–".to_string()
    } else {
        app.thermals
            .fans
            .iter()
            .map(|f| format!("{} rpm", f.rpm.round() as i32))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    cooling_body.push(ui::list_row(p, "Fans", "", fans_text, "neutral"));
    let cooling_card = ui::titled_card(p, "Cooling", "", "info", None, vec![], cooling_body);
    children.push(
        row![
            container(screen_card).width(Length::Fill),
            container(cooling_card).width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );

    // Controls
    let mut controls_body: Vec<Element<'a, Message>> = Vec::new();
    if !h.controller_name.is_empty() {
        controls_body.push(ui::ui_text(
            p,
            "The built-in controls appear as",
            ui::TEXT_MD,
            Weight::Medium,
            Tone::Normal,
        ));
        let targets = [
            (
                "deck",
                "Steam Deck controller",
                "Steam sets up every button for each game: the back buttons, the quick-access button and aiming with motion (gyro)",
            ),
            (
                "xbox-elite",
                "Xbox Elite controller",
                "Every game knows it; the back buttons are extra buttons",
            ),
            (
                "ds5-edge",
                "DualSense Edge",
                "Motion and the touchpad for emulators and games with PlayStation controls",
            ),
        ];
        let mut target_row = Row::new().spacing(12).width(Length::Fill);
        for (id, title, detail) in targets {
            target_row = target_row.push(
                container(select_card(
                    p,
                    title.to_string(),
                    if id == h.controller_default {
                        "The default".into()
                    } else {
                        String::new()
                    },
                    detail.to_string(),
                    h.controller == id,
                    "",
                    Some(Message::Set(
                        "handheld",
                        "controller",
                        SetVal::Str(id.to_string()),
                    )),
                    None,
                    None,
                    14.0,
                ))
                .width(Length::Fill),
            );
        }
        controls_body.push(target_row.into());
    }
    controls_body.push(toggle_row(
        p,
        "Use the controls as mouse and keyboard on the desktop".into(),
        "Right stick: pointer; triggers: click; left stick: scroll. Paused while Steam or a game runs.".into(),
        h.desktop_controls,
        Some(Message::Set(
            "handheld",
            "desktopControls",
            SetVal::Bool(!h.desktop_controls),
        )),
    ));
    if h.rotation_sensor {
        let settings = match sys::desktop_kind() {
            "cosmic" => "COSMIC Settings",
            "kde" => "System Settings",
            _ => "the desktop's settings",
        };
        let rotation = row![
            container(
                column![
                    ui::ui_text(
                        p,
                        "Screen rotation",
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::wrapping_text(
                        p,
                        format!(
                            "Whether the screen turns with the device is set in {settings}, with the displays"
                        ),
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted,
                    ),
                ]
                .spacing(2)
                .width(Length::Fill)
            )
            .width(Length::Fill),
            container(ui::button(
                p,
                "Open",
                ButtonKind::Ghost,
                Some(Message::OpenDisplaySettings),
            ))
            .align_y(Alignment::Center)
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        controls_body.push(rotation.into());
    }
    children.push(ui::titled_card(
        p,
        "Controls",
        "",
        "neutral",
        None,
        vec![],
        controls_body,
    ));

    page(p, children)
}

// ─────────────────────────────────────────────────────────────── About

fn about_page<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let app_card = column![
        ui::ui_text(
            p,
            "Asima Gaming",
            ui::TEXT_XL,
            Weight::Semibold,
            Tone::Normal
        ),
        ui::ui_text(
            p,
            format!("Version {}", env!("ASIMAOS_APPS_VERSION")),
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted
        ),
        ui::wrapping_text(
            p,
            "Made by the Asima OS team. Free software under the GNU General Public License, version 3 or later.",
            ui::TEXT_XS,
            Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(4);
    let mut computer: Vec<Element<'a, Message>> = vec![
        ui::list_row(p, "Model", "", app.device.model.clone(), "neutral"),
        ui::list_row(
            p,
            "Type",
            "",
            if app.device.type_label.is_empty() {
                "—".to_string()
            } else {
                app.device.type_label.clone()
            },
            "neutral",
        ),
        ui::list_row(
            p,
            "Processor",
            "",
            if app.device.cpu.is_empty() {
                "—".to_string()
            } else {
                app.device.cpu.clone()
            },
            "neutral",
        ),
    ];
    if !app.device.os.is_empty() {
        computer.push(ui::list_row(
            p,
            "System",
            "",
            app.device.os.clone(),
            "neutral",
        ));
    }
    let computer_card = ui::titled_card(p, "This computer", "", "neutral", None, vec![], computer);
    page(
        p,
        vec![
            page_header(
                p,
                "About",
                "Power and scheduler for games, game profiles, controllers and handhelds.",
                None,
            ),
            ui::card(p, app_card),
            computer_card,
        ],
    )
}

// ─────────────────────────────────────────────────────────────── overlays

fn confirm_layer<'a>(p: Palette, c: &Confirm) -> Element<'a, Message> {
    let body: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            c.title.clone(),
            ui::TEXT_XL,
            Weight::Semibold,
            Tone::Normal,
        ),
        ui::wrapping_text(p, c.text.clone(), ui::TEXT_MD, Weight::Normal, Tone::Muted),
        container(
            row![
                ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::ConfirmCancel)),
                ui::button(
                    p,
                    c.confirm_text.clone(),
                    if c.tone == "error" {
                        ButtonKind::Danger
                    } else {
                        ButtonKind::Primary
                    },
                    Some(Message::ConfirmYes)
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .align_x(Alignment::End)
        .into(),
    ];
    let card = ui::card(p, column(body).spacing(14).width(Length::Fill));
    let centered = container(card)
        .width(Length::Fixed(560.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    container(centered)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(ui::alpha(p.window(), 0.78))),
            ..container::Style::default()
        })
        .into()
}

fn toast_layer<'a>(p: Palette, msg: &str, tone: &str) -> Element<'a, Message> {
    let tone = match tone {
        "ok" => "ok",
        "warn" => "warn",
        "error" => "error",
        _ => "info",
    };
    let card = ui::banner(p, msg.to_string(), String::new(), tone);
    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .padding(24)
        .into()
}

// ─────────────────────────────────────────────────────────────── drawn controller

fn hex(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0) as f32 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0) as f32 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0) as f32 / 255.0;
    Color::from_rgb(r, g, b)
}

type PadFrame = canvas::Frame<iced::Renderer>;

fn rr(frame: &mut PadFrame, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let path =
        canvas::Path::rounded_rectangle(iced::Point::new(x, y), iced::Size::new(w, h), r.into());
    frame.fill(&path, color);
}

fn rr_stroke(frame: &mut PadFrame, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let path =
        canvas::Path::rounded_rectangle(iced::Point::new(x, y), iced::Size::new(w, h), r.into());
    frame.stroke(
        &path,
        canvas::Stroke::default().with_width(1.0).with_color(color),
    );
}

fn circle(frame: &mut PadFrame, x: f32, y: f32, r: f32, color: Color) {
    frame.fill(&canvas::Path::circle(iced::Point::new(x, y), r), color);
}

fn circle_stroke(frame: &mut PadFrame, x: f32, y: f32, r: f32, width: f32, color: Color) {
    frame.stroke(
        &canvas::Path::circle(iced::Point::new(x, y), r),
        canvas::Stroke::default()
            .with_width(width)
            .with_color(color),
    );
}

#[allow(clippy::too_many_arguments)]
fn pad_text(
    frame: &mut PadFrame,
    content: &str,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
    bold: bool,
) {
    frame.fill_text(canvas::Text {
        content: content.to_string(),
        position: iced::Point::new(x, y),
        color,
        size: iced::Pixels(size),
        font: if bold { ui::bold() } else { ui::font() },
        align_x: iced::widget::text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        ..Default::default()
    });
}

struct PadVisual {
    state: PadState,
    kind: String,
    active: bool,
    p: Palette,
}

impl canvas::Program<Message> for PadVisual {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let dim = |c: Color| ui::alpha(c, if self.active { 1.0 } else { 0.55 });
        let accent = dim(self.p.accent());
        let body = dim(if self.p.dark {
            hex("#262C37")
        } else {
            hex("#E9ECF1")
        });
        let part = dim(if self.p.dark {
            hex("#323A47")
        } else {
            hex("#FFFFFF")
        });
        let part_line = dim(if self.p.dark {
            hex("#424B5A")
        } else {
            hex("#D3D8E0")
        });
        let muted = dim(self.p.text_muted());
        let white = dim(Color::WHITE);
        let s = &self.state;

        // Triggers: analogue gauges above the bumpers.
        for (key, x, label, v) in [("lt", 70.0, "LT", s.lt), ("rt", 270.0, "RT", s.rt)] {
            let _ = key;
            let v = v.clamp(0.0, 1.0) as f32;
            rr(&mut frame, x, 0.0, 100.0, 14.0, 7.0, part_line);
            if v > 0.02 {
                let w = (100.0 * v).max(14.0);
                rr(&mut frame, x, 0.0, w, 14.0, 7.0, accent);
            }
            pad_text(
                &mut frame,
                &format!("{label}  {}%", (v * 100.0).round() as i32),
                x + 50.0,
                7.0,
                10.0,
                if v > 0.45 { white } else { muted },
                true,
            );
        }

        // Bumpers.
        for (x, label, on) in [(66.0, "LB", s.lb), (266.0, "RB", s.rb)] {
            let (fill, border) = if on {
                (accent, accent)
            } else {
                (part, part_line)
            };
            rr(&mut frame, x, 24.0, 108.0, 26.0, 13.0, fill);
            rr_stroke(&mut frame, x, 24.0, 108.0, 26.0, 13.0, border);
            pad_text(
                &mut frame,
                label,
                x + 54.0,
                37.0,
                11.0,
                if on { white } else { muted },
                true,
            );
        }

        // Body and grips.
        rr(&mut frame, 20.0, 44.0, 400.0, 150.0, 75.0, body);
        rr(&mut frame, 34.0, 120.0, 132.0, 140.0, 66.0, body);
        rr(&mut frame, 274.0, 120.0, 132.0, 140.0, 66.0, body);

        // Sticks.
        for (x, y, on, ax, ay) in [
            (92.0, 78.0, s.ls, s.lx, s.ly),
            (248.0, 150.0, s.rs, s.rx, s.ry),
        ] {
            circle(
                &mut frame,
                x + 32.0,
                y + 32.0,
                32.0,
                ui::alpha(part_line, 0.6),
            );
            let cx = x + 32.0 + ax as f32 * 11.0;
            let cy = y + 32.0 + ay as f32 * 11.0;
            circle(&mut frame, cx, cy, 22.0, if on { accent } else { part });
            circle_stroke(&mut frame, cx, cy, 22.0, 1.0, part_line);
            circle_stroke(
                &mut frame,
                cx,
                cy,
                9.0,
                2.0,
                if on { white } else { part_line },
            );
        }

        // D-pad.
        for (key, dx, dy) in [
            ("up", 0.0, -1.0),
            ("down", 0.0, 1.0),
            ("left", -1.0, 0.0),
            ("right", 1.0, 0.0),
        ] {
            let on = match key {
                "up" => s.up,
                "down" => s.down,
                "left" => s.left,
                _ => s.right,
            };
            let x = 148.0 + dx * 22.0;
            let y = 168.0 + dy * 22.0;
            let fill = if on { accent } else { part };
            rr(&mut frame, x, y, 22.0, 22.0, 5.0, fill);
            rr_stroke(
                &mut frame,
                x,
                y,
                22.0,
                22.0,
                5.0,
                if on { accent } else { part_line },
            );
        }

        // Face buttons.
        let face = match self.kind.as_str() {
            "playstation" => ["✕", "○", "□", "△"],
            "nintendo" => ["B", "A", "Y", "X"],
            _ => ["A", "B", "X", "Y"],
        };
        for (i, key, dx, dy) in [
            (0usize, "a", 0.0, 1.0),
            (1, "b", 1.0, 0.0),
            (2, "x", -1.0, 0.0),
            (3, "y", 0.0, -1.0),
        ] {
            let on = match key {
                "a" => s.a,
                "b" => s.b,
                "x" => s.x,
                _ => s.y,
            };
            let x = 312.0 + dx * 28.0;
            let y = 96.0 + dy * 28.0;
            let fill = if on { accent } else { part };
            rr(&mut frame, x, y, 30.0, 30.0, 15.0, fill);
            rr_stroke(
                &mut frame,
                x,
                y,
                30.0,
                30.0,
                15.0,
                if on { accent } else { part_line },
            );
            pad_text(
                &mut frame,
                face[i],
                x + 15.0,
                y + 15.0,
                12.0,
                if on { white } else { muted },
                true,
            );
        }

        // View / Menu / Home.
        for (x, on) in [(186.0, s.select), (228.0, s.start)] {
            let fill = if on { accent } else { part };
            rr(&mut frame, x, 100.0, 26.0, 14.0, 7.0, fill);
            rr_stroke(&mut frame, x, 100.0, 26.0, 14.0, 7.0, part_line);
        }
        let home_fill = if s.home { accent } else { part };
        circle(&mut frame, 220.0, 140.0, 14.0, home_fill);
        circle_stroke(&mut frame, 220.0, 140.0, 14.0, 1.0, part_line);
        pad_text(
            &mut frame,
            "∞",
            220.0,
            140.0,
            13.0,
            if s.home { white } else { accent },
            true,
        );

        vec![frame.into_geometry()]
    }
}
