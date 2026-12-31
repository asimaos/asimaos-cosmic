//! Asima Setup's screens in Asima UI: Start, the five app kinds, Developer tools, Containers,
//! Virtual machines, Windows programs, Android apps, Design (Plasma only), Maintenance and About
//! (as apps/asimaos-setup-asima's Main.qml and pages), with the shared job card in the sidebar.

use crate::model::{App, SetupApp};
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::font::Weight;
use iced::widget::{column, container, row, scrollable, text, Row, Space};
use iced::{Alignment, Color, Element, Length};

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    ScreenshotTick,
    ScreenshotSaved,
    Go(&'static str),
    GetApp(String),
    OpenApp(String),
    SetUp(&'static str),
    Tool(&'static str, &'static str),
    CancelJob,
    CancelPending(String),
    CreateContainer(String),
    OpenContainer(String),
    OpenSettings(&'static str),
    OpenManager(&'static str),
    OpenAppCenter(&'static str),
    GetHub,
    OpenHub,
    InstallPack(String),
    RemovePack(String),
    ShowAtSignIn(bool),
    DontShowAgain,
    DismissToast,
    CloseRequested(iced::window::Id),
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let sidebar = sidebar(app, p);
    let page_el: Element<'_, Message> = match app.page.as_str() {
        "gaming" => category_page(app, p, "gaming"),
        "development" => category_page(app, p, "development"),
        "ai" => category_page(app, p, "ai"),
        "office" => category_page(app, p, "office"),
        "kids" => category_page(app, p, "kids"),
        "tools" => tools_page(app, p),
        "containers" => containers_page(app, p),
        "machines" => machines_page(app, p),
        "windows" => windows_page(app, p),
        "android" => android_page(app, p),
        "design" => {
            if app.desktop == "cosmic" {
                start_page(app, p)
            } else {
                design_page(app, p)
            }
        }
        "maintenance" => maintenance_page(app, p),
        "about" => about_page(app, p),
        _ => start_page(app, p),
    };
    let base: Element<'_, Message> = ui::shell(p, sidebar, page_el);
    let mut layers: Vec<Element<'_, Message>> = vec![base];
    if let Some((msg, tone)) = &app.toast {
        layers.push(toast_layer(p, msg, tone));
    }
    if layers.len() == 1 {
        layers.pop().unwrap()
    } else {
        iced::widget::stack(layers).into()
    }
}

// ─────────────────────────────────────────────────────────────── shell widgets

fn sidebar<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = Vec::new();
    let brand = row![
        ui::mark(38.0, Some("setupasima")),
        column![
            ui::ui_text(
                p,
                "Asima Setup",
                ui::TEXT_LG,
                Weight::Semibold,
                Tone::Normal
            ),
            ui::ui_text(
                p,
                "Set up what you need, once",
                ui::TEXT_XS,
                Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(1)
        .width(Length::Fill)
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    col.push(
        container(brand)
            .padding(iced::Padding::from([0.0, 6.0]))
            .into(),
    );
    col.push(ui::gap(14.0));

    let mut items: Vec<(&'static str, &'static str, &'static str)> = vec![
        ("", "start", "Start"),
        ("Apps", "gaming", "Gaming"),
        ("Apps", "development", "Development"),
        ("Apps", "ai", "AI"),
        ("Apps", "office", "Office"),
        ("Apps", "kids", "Kids"),
        ("Development set-ups", "tools", "Developer tools"),
        ("Development set-ups", "containers", "Containers"),
        ("Development set-ups", "machines", "Virtual machines"),
        ("Other systems' apps", "windows", "Windows programs"),
        ("Other systems' apps", "android", "Android apps"),
    ];
    if app.desktop != "cosmic" {
        items.push(("This computer", "design", "Design"));
    }
    items.push(("This computer", "maintenance", "Maintenance"));
    items.push(("", "about", "About"));

    let mut last_section = "";
    for (section, key, label) in items {
        if !section.is_empty() && section != last_section {
            last_section = section;
            col.push(ui::gap(6.0));
            col.push(
                container(ui::ui_text(
                    p,
                    section,
                    ui::TEXT_XS,
                    Weight::Semibold,
                    Tone::Subtle,
                ))
                .padding(iced::Padding {
                    left: 12.0,
                    top: 6.0,
                    bottom: 2.0,
                    right: 0.0,
                })
                .into(),
            );
        }
        let active = app.page == key;
        let b = iced::widget::button(
            text(label)
                .size(ui::TEXT_MD)
                .font(if active { ui::semibold() } else { ui::font() })
                .color(if active { p.accent_text() } else { p.text() }),
        )
        .width(Length::Fill)
        .padding(iced::Padding::from([9.0, 12.0]))
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if active {
                    p.accent_soft()
                } else if hovered {
                    p.surface_hover()
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if active { p.accent_text() } else { p.text() },
                border: iced::Border {
                    radius: ui::RADIUS_S.into(),
                    ..iced::Border::default()
                },
                ..iced::widget::button::Style::default()
            }
        })
        .on_press(Message::Go(key));
        col.push(b.into());
    }
    col.push(Space::new().height(Length::Fill).into());
    col.push(ui::gap(8.0));
    let job = app.job();
    if job.busy {
        col.push(job_card(p, &job));
    }
    container(
        container(column(col).spacing(3).width(Length::Fill))
            .padding(16.0)
            .width(Length::Fill),
    )
    .width(Length::Fixed(256.0))
    .height(Length::Fill)
    .style(move |_| iced::widget::container::Style {
        background: Some(iced::Background::Color(p.sidebar())),
        border: iced::Border {
            color: p.border(),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..iced::widget::container::Style::default()
    })
    .into()
}

fn job_card<'a>(p: Palette, job: &asimaos_appcenter::JobView) -> Element<'a, Message> {
    let pct = job.percent;
    let mut head = row![]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    head = head.push(
        container(ui::ui_text(
            p,
            job.title.clone(),
            ui::TEXT_SM,
            Weight::Semibold,
            Tone::Normal,
        ))
        .width(Length::Fill),
    );
    if pct >= 0 {
        head = head.push(ui::ui_text(
            p,
            format!("{pct} %"),
            ui::TEXT_XS,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut detail = job.detail.clone();
    if job.waiting > 0 {
        detail.push_str(&format!(" · {} more waiting", job.waiting));
    }
    let progress = ui::progress(p, if pct >= 0 { pct as f32 / 100.0 } else { 0.0 }, "accent");
    let cancel = row![ui::button(
        p,
        if job.cancelling {
            "Cancelling…"
        } else {
            "Cancel"
        },
        ButtonKind::Ghost,
        if job.cancelling {
            None
        } else {
            Some(Message::CancelJob)
        },
    )];
    let head_el: Element<'a, Message> = head.into();
    let content = column![
        head_el,
        ui::wrapping_text(p, detail, ui::TEXT_XS, Weight::Normal, Tone::Muted),
        progress,
        container(cancel)
            .width(Length::Fill)
            .align_x(Alignment::End),
    ]
    .spacing(5)
    .width(Length::Fill);
    container(content)
        .padding(12.0)
        .width(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.surface())),
            border: iced::Border {
                color: p.border(),
                width: 1.0,
                radius: (ui::RADIUS_L - 2.0).into(),
            },
            ..iced::widget::container::Style::default()
        })
        .into()
}

fn page_header<'a>(p: Palette, title: &str, subtitle: &str) -> Element<'a, Message> {
    column![
        ui::title(p, title),
        ui::wrapping_text(p, subtitle, ui::TEXT_LG - 1.0, Weight::Normal, Tone::Muted,),
    ]
    .spacing(8)
    .into()
}

fn page<'a>(p: Palette, children: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    ui::page(p, children)
}

fn divider<'a>(p: Palette) -> Element<'a, Message> {
    container(Space::new().height(1.0))
        .width(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.border())),
            ..iced::widget::container::Style::default()
        })
        .into()
}

fn switch<'a>(p: Palette, on: bool, msg: Option<Message>) -> Element<'a, Message> {
    let knob = container(Space::new())
        .width(Length::Fixed(18.0))
        .height(Length::Fixed(18.0))
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(Color::WHITE)),
            border: iced::Border {
                radius: 999.0.into(),
                ..iced::Border::default()
            },
            ..iced::widget::container::Style::default()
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
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(if on {
                p.accent()
            } else {
                p.border_strong()
            })),
            border: iced::Border {
                radius: 999.0.into(),
                ..iced::Border::default()
            },
            ..iced::widget::container::Style::default()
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

fn toggle_row<'a>(p: Palette, title: String, on: bool, msg: Message) -> Element<'a, Message> {
    row![
        container(ui::ui_text(
            p,
            title,
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Normal
        ))
        .width(Length::Fill),
        container(switch(p, on, Some(msg))).align_y(Alignment::Center)
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn clickable_card<'a>(
    p: Palette,
    title: String,
    subtitle: String,
    pill: Option<(String, &'static str)>,
    tone: &'static str,
    on_press: Message,
) -> Element<'a, Message> {
    let mut head = row![]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    head = head.push(
        container(ui::ui_text(
            p,
            title,
            ui::TEXT_LG,
            Weight::Semibold,
            Tone::Normal,
        ))
        .width(Length::Fill),
    );
    if let Some((txt, ptone)) = pill {
        head = head.push(ui::pill(p, txt, ptone));
    }
    let head_el: Element<'a, Message> = head.into();
    let inner = column![
        head_el,
        ui::wrapping_text(p, subtitle, ui::TEXT_SM, Weight::Normal, Tone::Muted),
    ]
    .spacing(6)
    .width(Length::Fill);
    let content = container(inner).padding(20.0).width(Length::Fill);
    iced::widget::button(content)
        .width(Length::Fill)
        .padding(0)
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if hovered {
                    p.surface_hover()
                } else {
                    p.surface()
                })),
                text_color: p.text(),
                border: iced::Border {
                    color: if hovered {
                        p.tone_color(tone)
                    } else {
                        p.border()
                    },
                    width: 1.0,
                    radius: ui::RADIUS_L.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })
        .on_press(on_press)
        .into()
}

fn banner_action<'a>(
    p: Palette,
    tone: &'static str,
    title: String,
    body: String,
    buttons: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let texts = column![
        ui::ui_text(p, title, ui::TEXT_MD, Weight::Semibold, Tone::Normal),
        ui::wrapping_text(p, body, ui::TEXT_SM, Weight::Normal, Tone::Muted),
    ]
    .spacing(3)
    .width(Length::Fill);
    let mut r = row![]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    r = r.push(container(texts).width(Length::Fill));
    for b in buttons {
        r = r.push(container(b).align_y(Alignment::Center));
    }
    container(r)
        .padding(iced::Padding::from([12.0, 14.0]))
        .width(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.tone_soft(tone))),
            border: iced::Border {
                color: ui::alpha(p.tone_color(tone), 0.35),
                width: 1.0,
                radius: ui::RADIUS_L.into(),
            },
            ..iced::widget::container::Style::default()
        })
        .into()
}

fn app_row<'a>(app: &App, p: Palette, entry: &SetupApp, last: bool) -> Element<'a, Message> {
    let key = format!("flatpak:{}", entry.id);
    let queued = app.pending().contains_key(&key);
    let value = if entry.installed {
        "Installed".to_string()
    } else if queued {
        "Installing…".into()
    } else {
        String::new()
    };
    let mut texts: Vec<Element<'a, Message>> = vec![ui::ui_text(
        p,
        entry.name.clone(),
        ui::TEXT_MD,
        Weight::Medium,
        Tone::Normal,
    )];
    if !entry.summary.is_empty() {
        texts.push(ui::wrapping_text(
            p,
            entry.summary.clone(),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut right = Row::new().spacing(8).align_y(Alignment::Center);
    if !value.is_empty() {
        right = right.push(ui::ui_text(
            p,
            value,
            ui::TEXT_SM,
            Weight::Semibold,
            if entry.installed {
                Tone::Ok
            } else {
                Tone::Muted
            },
        ));
    }
    if !entry.installed && !queued {
        right = right.push(ui::button(
            p,
            "Get",
            ButtonKind::Secondary,
            Some(Message::GetApp(entry.id.clone())),
        ));
    }
    if queued {
        right = right.push(ui::button(
            p,
            "Cancel",
            ButtonKind::Ghost,
            Some(Message::CancelPending(key.clone())),
        ));
    }
    if entry.installed {
        right = right.push(ui::button(
            p,
            "Open",
            ButtonKind::Ghost,
            Some(Message::OpenApp(entry.id.clone())),
        ));
    }
    let row_el = row![
        container(column(texts).spacing(2).width(Length::Fill)).width(Length::Fill),
        right
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let mut out: Vec<Element<'a, Message>> = vec![container(row_el)
        .padding(iced::Padding::from([10.0, 0.0]))
        .width(Length::Fill)
        .into()];
    if !last {
        out.push(divider(p));
    }
    column(out).spacing(0).width(Length::Fill).into()
}

#[allow(clippy::too_many_arguments)]
fn app_card<'a>(
    _app: &App,
    p: Palette,
    title: String,
    subtitle: String,
    icon: Option<&'static str>,
    tone: &'static str,
    actions: Vec<Element<'a, Message>>,
    body: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let _ = icon;
    ui::titled_card(p, title, subtitle, tone, None, actions, body)
}

// ─────────────────────────────────────────────────────────────── Start

fn start_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Welcome to Asima OS",
        "Apps for what you do, other systems' apps, the look and the care of this computer: each card says what it is, and what's set up already. Everything here can wait: it stays in the app menu.",
    )];
    let apps = &app.apps;
    let installed_of = |key: &str| -> (usize, usize) {
        let all: Vec<&SetupApp> = apps.iter().filter(|a| a.page == key).collect();
        (all.iter().filter(|a| a.installed).count(), all.len())
    };
    let kind_ready = |id: &str| app.kind(id).map(|k| k.ready).unwrap_or(false);
    struct Area {
        key: &'static str,
        title: &'static str,
        text: &'static str,
    }
    let mut areas: Vec<Area> = vec![
        Area {
            key: "gaming",
            title: "Gaming",
            text: "Launchers for other stores, Minecraft, classic consoles, chat and streaming.",
        },
        Area {
            key: "development",
            title: "Development",
            text: "Editors and tools, the languages, containers and virtual machines.",
        },
        Area {
            key: "ai",
            title: "AI",
            text: "AI that runs on this computer: chat, speech and pictures.",
        },
        Area {
            key: "office",
            title: "Office",
            text: "Documents, email, notes and e-books.",
        },
        Area {
            key: "kids",
            title: "Kids",
            text: "Learning games, drawing and play for children.",
        },
        Area {
            key: "windows",
            title: "Windows programs and games",
            text: "Faugus Launcher runs them with Proton.",
        },
        Area {
            key: "android",
            title: "Android apps",
            text: "Android in a window of its own (Waydroid), with F-Droid's apps.",
        },
    ];
    if app.desktop != "cosmic" {
        areas.push(Area {
            key: "design",
            title: "Design",
            text: "Asima UI General, Pro or Gamer, in one click; undone just as quickly.",
        });
    }
    areas.push(Area {
        key: "maintenance",
        title: "Maintenance",
        text: "Backups, live readings and tidy apps, and what this computer's hardware asks for.",
    });
    let mut area_els = Vec::new();
    for a in &areas {
        let (pill_text, pill_tone) = if a.key == "design" {
            ("Your choice".to_string(), "info")
        } else if matches!(
            a.key,
            "gaming" | "development" | "ai" | "office" | "kids" | "maintenance"
        ) {
            let (got, total) = installed_of(a.key);
            if got > 0 {
                (format!("{got} of {total} installed"), "ok")
            } else {
                ("Not yet".to_string(), "neutral")
            }
        } else if kind_ready(a.key) {
            ("Set up".to_string(), "ok")
        } else {
            ("Not yet".to_string(), "neutral")
        };
        area_els.push(clickable_card(
            p,
            a.title.to_string(),
            a.text.to_string(),
            Some((pill_text, pill_tone)),
            if pill_tone == "ok" { "ok" } else { "accent" },
            Message::Go(a.key),
        ));
    }
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let mut it = area_els.into_iter();
    while let Some(first) = it.next() {
        let second = it.next();
        let mut r = row![].spacing(16).width(Length::Fill);
        r = r.push(container(first).width(Length::Fill));
        if let Some(second) = second {
            r = r.push(container(second).width(Length::Fill));
        } else {
            r = r.push(Space::new().width(Length::Fill));
        }
        rows.push(r.into());
    }
    children.extend(rows);

    // Device-support packs
    let packs: Vec<&crate::model::DevicePack> = app
        .device_packs
        .iter()
        .filter(|p| p.available || p.installed)
        .collect();
    if !packs.is_empty() {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for (i, pack) in packs.iter().enumerate() {
            let mut texts: Vec<Element<'a, Message>> = vec![ui::ui_text(
                p,
                pack.title.clone(),
                ui::TEXT_MD,
                Weight::Medium,
                Tone::Normal,
            )];
            texts.push(ui::wrapping_text(
                p,
                pack.summary.clone(),
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
            if !pack.detected && !pack.installed {
                texts.push(ui::ui_text(
                    p,
                    "Not needed now — offered when this device is connected",
                    ui::TEXT_XS,
                    Weight::Normal,
                    Tone::Subtle,
                ));
            }
            let mut right = Row::new().spacing(8).align_y(Alignment::Center);
            if pack.installed {
                right = right.push(ui::pill(p, "Added", "ok"));
                right = right.push(ui::button(
                    p,
                    "Remove",
                    ButtonKind::Ghost,
                    Some(Message::RemovePack(pack.id.clone())),
                ));
            } else if pack.detected {
                right = right.push(ui::button(
                    p,
                    "Add",
                    ButtonKind::Primary,
                    Some(Message::InstallPack(pack.id.clone())),
                ));
            }
            body.push(
                row![
                    container(column(texts).spacing(2).width(Length::Fill)).width(Length::Fill),
                    right
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .into(),
            );
            if i + 1 < packs.len() {
                body.push(divider(p));
            }
        }
        children.push(ui::titled_card(
            p,
            "Devices on this computer",
            "Optional signed driver packs for devices that are connected; add only the ones you need.",
            "neutral",
            None,
            vec![],
            body,
        ));
    }

    // Asima Hub
    children.push(ui::titled_card(
        p,
        "Asima Hub",
        if app.hub_installed {
            "The online companion: download Asima OS, write a USB stick, read the news and updates."
        } else {
            "The online companion, never part of the system: download Asima OS, write a USB stick, read the news and updates."
        },
        "info",
        None,
        vec![ui::button(
            p,
            if app.hub_installed {
                "Open Asima Hub"
            } else {
                "Get Asima Hub"
            },
            if app.hub_installed {
                ButtonKind::Secondary
            } else {
                ButtonKind::Primary
            },
            Some(if app.hub_installed {
                Message::OpenHub
            } else {
                Message::GetHub
            }),
        )],
        vec![],
    ));

    // At sign-in
    let mut signin_body: Vec<Element<'a, Message>> = vec![toggle_row(
        p,
        "Open Asima Setup when I sign in".into(),
        app.show_at_sign_in,
        Message::ShowAtSignIn(!app.show_at_sign_in),
    )];
    if app.show_at_sign_in {
        signin_body.push(
            row![ui::button(
                p,
                "Don't show this again",
                ButtonKind::Secondary,
                Some(Message::DontShowAgain),
            )]
            .into(),
        );
    }
    children.push(ui::titled_card(
        p,
        "At sign-in",
        if app.show_at_sign_in {
            "Asima Setup opens by itself each time you sign in, until you say it shouldn't."
        } else {
            "Asima Setup doesn't open by itself. It's in the app menu."
        },
        "neutral",
        None,
        vec![],
        signin_body,
    ));

    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Categories

struct CatInfo {
    title: &'static str,
    subtitle: &'static str,
    list_title: &'static str,
}

fn category_info(key: &str) -> CatInfo {
    match key {
        "gaming" => CatInfo {
            title: "Gaming",
            subtitle: "Asima OS has the drivers, controllers and game mode; Asima Gaming looks after the scheduler and performance. Steam and these add the games.",
            list_title: "Games and the apps around them",
        },
        "development" => CatInfo {
            title: "Development",
            subtitle: "Editors and tools from Flathub; the languages, containers and virtual machines are set up below, each in its own place.",
            list_title: "Editors and tools",
        },
        "ai" => CatInfo {
            title: "AI",
            subtitle: "AI apps that run on this computer, so what you ask stays here. Some can use online services too, when you choose them.",
            list_title: "AI apps",
        },
        "office" => CatInfo {
            title: "Office",
            subtitle: "Documents, email, notes and reading. Microsoft Office's files open in LibreOffice and ONLYOFFICE.",
            list_title: "Office apps",
        },
        _ => CatInfo {
            title: "Kids",
            subtitle: "Learning, drawing and games for children. Give a child an account of their own, without administrator rights, in the desktop's settings.",
            list_title: "For children",
        },
    }
}

fn category_page<'a>(app: &App, p: Palette, key: &'static str) -> Element<'a, Message> {
    let info = category_info(key);
    let list: Vec<&SetupApp> = app.apps.iter().filter(|a| a.page == key).collect();
    let got = list.iter().filter(|a| a.installed).count();
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for (i, e) in list.iter().enumerate() {
        body.push(app_row(app, p, e, i + 1 == list.len()));
    }
    let mut children: Vec<Element<'a, Message>> = vec![
        page_header(p, info.title, info.subtitle),
        ui::titled_card(
            p,
            info.list_title,
            format!(
                "From Flathub, for everyone on this computer: {got} of {} installed.",
                list.len()
            ),
            "neutral",
            None,
            vec![],
            body,
        ),
    ];
    if key == "gaming" {
        children.push(ui::titled_card(
            p,
            "Windows games",
            "Faugus Launcher runs them with Proton.",
            "neutral",
            None,
            vec![ui::button(
                p,
                "Set up Windows programs",
                ButtonKind::Secondary,
                Some(Message::Go("windows")),
            )],
            vec![],
        ));
    }
    if key == "development" {
        children.push(ui::titled_card(
            p,
            "Set-ups",
            "The languages in your home folder, a whole Linux system per project, and other systems in a window.",
            "neutral",
            None,
            vec![
                ui::button(
                    p,
                    "Developer tools",
                    ButtonKind::Secondary,
                    Some(Message::Go("tools")),
                ),
                ui::button(
                    p,
                    "Containers",
                    ButtonKind::Secondary,
                    Some(Message::Go("containers")),
                ),
                ui::button(
                    p,
                    "Virtual machines",
                    ButtonKind::Secondary,
                    Some(Message::Go("machines")),
                ),
            ],
            vec![],
        ));
    }
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Other systems

fn windows_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let kind = app.kind("windows");
    let ready = kind.as_ref().map(|k| k.ready).unwrap_or(false);
    let job = app.job();
    let busy = job.queue.iter().any(|e| e.set_up && e.kind == "windows");
    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    if !ready && !busy {
        actions.push(ui::button(
            p,
            "Set up",
            ButtonKind::Primary,
            Some(Message::SetUp("windows")),
        ));
    } else if busy {
        actions.push(ui::button(p, "Setting up…", ButtonKind::Secondary, None));
    } else if ready {
        actions.push(ui::button(
            p,
            "Open Faugus Launcher",
            ButtonKind::Secondary,
            Some(Message::OpenApp("io.github.Faugus.faugus-launcher".into())),
        ));
    }
    page(
        p,
        vec![
            page_header(
                p,
                "Windows programs and games",
                "Many Windows programs and games run on Asima OS with Proton, the compatibility layer Steam uses. Faugus Launcher keeps each one with its own settings.",
            ),
            app_card(
                app,
                p,
                "Faugus Launcher".into(),
                if ready {
                    "Set up. Proton is downloaded the first time a program starts.".into()
                } else {
                    "From Flathub, for everyone on this computer.".into()
                },
                None,
                if ready { "ok" } else { "accent" },
                actions,
                vec![ui::wrapping_text(
                    p,
                    "To run a program, open its file (.exe or .msi) with Asima App Center, or add it in Faugus Launcher, where it gets a shortcut in your app menu. Game stores like Battle.net or the EA app install the same way. Not every Windows program works: anti-cheat systems in particular often don't.",
                    ui::TEXT_MD,
                    Weight::Normal,
                    Tone::Muted,
                )],
            ),
        ],
    )
}

fn android_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let kind = app.kind("android");
    let available = kind.as_ref().map(|k| k.available).unwrap_or(true);
    let ready = kind.as_ref().map(|k| k.ready).unwrap_or(false);
    let job = app.job();
    let busy = job.queue.iter().any(|e| e.set_up && e.kind == "android");
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Android apps",
        "Android runs in a window of its own, next to your other apps. Its apps come from F-Droid, through Asima App Center.",
    )];
    if !available {
        children.push(ui::titled_card(
            p,
            "Not on this edition yet",
            "Waydroid, which runs Android and its apps here, isn't part of this edition of Asima OS yet.",
            "info",
            None,
            vec![],
            vec![],
        ));
        return page(p, children);
    }
    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    if !ready && !busy {
        actions.push(ui::button(
            p,
            "Set up",
            ButtonKind::Primary,
            Some(Message::SetUp("android")),
        ));
    } else if busy {
        actions.push(ui::button(p, "Setting up…", ButtonKind::Secondary, None));
    }
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if ready {
        let app_center_row = row![
            container(
                column![
                    ui::ui_text(
                        p,
                        "Get Android apps",
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::ui_text(
                        p,
                        "F-Droid's apps, in Asima App Center",
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted
                    ),
                ]
                .spacing(2)
                .width(Length::Fill)
            )
            .width(Length::Fill),
            ui::button(
                p,
                "Open App Center",
                ButtonKind::Secondary,
                Some(Message::OpenAppCenter("store")),
            )
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        body.push(app_center_row.into());
        let screen_row = row![
            container(
                column![
                    ui::ui_text(
                        p,
                        "Android's own screen",
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::ui_text(
                        p,
                        "Its settings and every app, in one window",
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted
                    ),
                ]
                .spacing(2)
                .width(Length::Fill)
            )
            .width(Length::Fill),
            ui::button(
                p,
                "Open",
                ButtonKind::Ghost,
                Some(Message::Tool("android", "launch")),
            )
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        body.push(screen_row.into());
        let remove_row = row![
            container(
                column![
                    ui::ui_text(
                        p,
                        "Remove Android",
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::ui_text(
                        p,
                        "Android and every Android app go; about 1 GB is freed",
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted
                    ),
                ]
                .spacing(2)
                .width(Length::Fill)
            )
            .width(Length::Fill),
            ui::button(
                p,
                "Remove",
                ButtonKind::Ghost,
                Some(Message::Tool("android", "removeandroid")),
            )
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        body.push(remove_row.into());
    }
    children.push(app_card(
        app,
        p,
        "Android".into(),
        if ready {
            "Set up. Android starts when you open one of its apps.".into()
        } else {
            "Downloads Android once (about 1 GB); the administrator's password is asked.".into()
        },
        None,
        if ready { "ok" } else { "accent" },
        actions,
        body,
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Development set-ups

fn tools_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let tools = [
        (
            "python",
            "Python tools (pipx)",
            "Python programs from PyPI, each in its own environment",
        ),
        ("node", "Node.js", "The newest long-term release, with npm"),
        ("rust", "Rust", "rustup and cargo; programs from crates.io"),
        (
            "go",
            "Go",
            "The newest Go release; programs with go install",
        ),
        (
            "conda",
            "Conda (Miniforge)",
            "Environments from conda-forge, for data science",
        ),
        (
            "homebrew",
            "Homebrew",
            "Homebrew's formulae, in /home/linuxbrew (the administrator's password is asked once)",
        ),
    ];
    let job = app.job();
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for (i, (id, title, detail)) in tools.iter().enumerate() {
        let kind = app.kind(id);
        let ready = kind.as_ref().map(|k| k.ready).unwrap_or(false);
        let busy = job.queue.iter().any(|e| e.set_up && e.kind == *id);
        let value = if ready {
            "Set up".to_string()
        } else if busy {
            "Setting up…".into()
        } else {
            String::new()
        };
        let mut right = Row::new().spacing(8).align_y(Alignment::Center);
        if !value.is_empty() {
            right = right.push(ui::ui_text(
                p,
                value,
                ui::TEXT_SM,
                Weight::Semibold,
                if ready { Tone::Ok } else { Tone::Muted },
            ));
        }
        if !ready && !busy {
            let key: &'static str = match *id {
                "python" => "python",
                "node" => "node",
                "rust" => "rust",
                "go" => "go",
                "conda" => "conda",
                _ => "homebrew",
            };
            right = right.push(ui::button(
                p,
                "Set up",
                ButtonKind::Secondary,
                Some(Message::SetUp(key)),
            ));
        }
        let r = row![
            container(
                column![
                    ui::ui_text(p, *title, ui::TEXT_MD, Weight::Medium, Tone::Normal),
                    ui::wrapping_text(p, *detail, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill)
            )
            .width(Length::Fill),
            right
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        body.push(
            container(r)
                .padding(iced::Padding::from([10.0, 0.0]))
                .width(Length::Fill)
                .into(),
        );
        if i + 1 < tools.len() {
            body.push(divider(p));
        }
    }
    page(
        p,
        vec![
            page_header(
                p,
                "Developer tools",
                "Languages and their package tools, set up in your home folder without changing the system. Their programs are found in Asima App Center.",
            ),
            ui::titled_card(
                p,
                "Languages and package tools",
                "",
                "neutral",
                None,
                vec![],
                body,
            ),
            ui::banner(
                p,
                "Compilers and IDEs",
                "Compilers, editors and whole development systems come from containers (the Containers page), Nix (already set up) or Flathub, so the system itself stays clean.",
                "info",
            ),
        ],
    )
}

fn containers_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Containers",
        "A whole Linux system per project, sharing your home folder: install anything inside with its own package manager, without touching the system.",
    )];
    let distro = app
        .apps
        .iter()
        .find(|a| a.id == "com.ranfdev.DistroShelf")
        .cloned()
        .unwrap_or_else(|| SetupApp {
            id: "com.ranfdev.DistroShelf".into(),
            name: "DistroShelf".into(),
            summary: "Your Distrobox containers: make, open, upgrade and remove them".into(),
            ..Default::default()
        });
    children.push(ui::titled_card(
        p,
        "Your containers",
        "DistroShelf makes, opens, upgrades and removes them, and shows what each one holds.",
        "neutral",
        None,
        vec![],
        vec![app_row(app, p, &distro, true)],
    ));

    let templates = app.templates();
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for (i, t) in templates.iter().enumerate() {
        let subtitle = if !t.making.is_empty() {
            format!(
                "Making \"{}\"… the first one downloads Arch Linux once.",
                t.making
            )
        } else if !t.error.is_empty() {
            format!("Couldn't be made: {}", t.error)
        } else if !t.containers.is_empty() {
            format!("Yours: {}", t.containers.join(", "))
        } else {
            t.detail.clone()
        };
        let mut texts: Vec<Element<'a, Message>> = vec![ui::ui_text(
            p,
            t.title.clone(),
            ui::TEXT_MD,
            Weight::Medium,
            if t.error.is_empty() {
                Tone::Normal
            } else {
                Tone::Error
            },
        )];
        texts.push(ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_SM,
            Weight::Normal,
            if t.error.is_empty() {
                Tone::Muted
            } else {
                Tone::Error
            },
        ));
        let mut right = Row::new().spacing(8).align_y(Alignment::Center);
        if !t.containers.is_empty() && t.making.is_empty() {
            if let Some(last) = t.containers.last() {
                right = right.push(ui::button(
                    p,
                    "Open",
                    ButtonKind::Ghost,
                    Some(Message::OpenContainer(last.clone())),
                ));
            }
        }
        let enabled = app.containers_ready() && t.making.is_empty();
        right = right.push(ui::button(
            p,
            if !t.making.is_empty() {
                "Making…"
            } else if !t.containers.is_empty() {
                "Make another"
            } else {
                "Make"
            },
            ButtonKind::Secondary,
            if enabled {
                Some(Message::CreateContainer(t.id.clone()))
            } else {
                None
            },
        ));
        let r = row![
            container(column(texts).spacing(2).width(Length::Fill)).width(Length::Fill),
            right
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        body.push(
            container(r)
                .padding(iced::Padding::from([10.0, 0.0]))
                .width(Length::Fill)
                .into(),
        );
        if i + 1 < templates.len() {
            body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "Ready-made containers",
        "Arch Linux with the tools for one kind of work, installed the first time you open the container.",
        "accent",
        None,
        vec![],
        body,
    ));

    let job = app.job();
    let busy = job.queue.iter().any(|e| e.set_up && e.kind == "containers");
    children.push(ui::titled_card(
        p,
        "JuNest",
        "Arch Linux in your home folder, without root and without a container: for programs that only need Arch's packages.",
        "neutral",
        None,
        vec![ui::button(
            p,
            "Set up JuNest",
            ButtonKind::Secondary,
            if busy {
                None
            } else {
                Some(Message::SetUp("containers"))
            },
        )],
        vec![],
    ));
    page(p, children)
}

fn machines_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let virt = app
        .apps
        .iter()
        .find(|a| a.id == "org.virt_manager.virt-manager")
        .cloned()
        .unwrap_or_else(|| SetupApp {
            id: "org.virt_manager.virt-manager".into(),
            name: "Virtual Machine Manager".into(),
            summary: "Virtual machines with QEMU and KVM (virt-manager)".into(),
            ..Default::default()
        });
    page(
        p,
        vec![
            page_header(
                p,
                "Virtual machines",
                "Windows, another Linux or any system in a window, on this computer's own virtualisation (QEMU and KVM), with UEFI, a TPM and Secure Boot when the system needs them.",
            ),
            ui::titled_card(
                p,
                "Virtual Machine Manager",
                "Makes, starts and changes virtual machines; a new one is made from an ISO in a few steps.",
                "neutral",
                None,
                vec![],
                vec![app_row(app, p, &virt, true)],
            ),
            banner_action(
                p,
                "info",
                "A graphics card for virtual machines".into(),
                "A computer with two graphics cards can keep one for virtual machines, for games and 3D inside them. That's in Asima OS Manager, under Hardware.".into(),
                vec![ui::button(
                    p,
                    "Open Asima OS Manager",
                    ButtonKind::Secondary,
                    Some(Message::OpenManager("hardware")),
                )],
            ),
        ],
    )
}

fn maintenance_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let apps: Vec<&SetupApp> = app
        .apps
        .iter()
        .filter(|a| a.page == "maintenance")
        .collect();
    let suggested: Vec<&SetupApp> = apps
        .iter()
        .filter(|a| !a.reason.is_empty())
        .copied()
        .collect();
    let everyone: Vec<&SetupApp> = apps
        .iter()
        .filter(|a| a.needs.is_empty())
        .copied()
        .collect();
    let not_here: Vec<&SetupApp> = apps
        .iter()
        .filter(|a| !a.needs.is_empty() && a.reason.is_empty())
        .copied()
        .collect();
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Maintenance",
        "Apps that keep this computer looked after. Asima OS checks and repairs itself and keeps snapshots of your files; these do what it leaves to apps.",
    )];
    let build_list = |list: &[&SetupApp]| -> Vec<Element<'a, Message>> {
        let mut out = Vec::new();
        for (i, e) in list.iter().enumerate() {
            let mut copy = (*e).clone();
            if !copy.reason.is_empty() {
                copy.summary = format!("{} · {}", copy.summary, copy.reason);
            }
            out.push(app_row(app, p, &copy, i + 1 == list.len()));
        }
        out
    };
    if !suggested.is_empty() {
        children.push(ui::titled_card(
            p,
            "Suggested for this computer",
            "Because of what's in it or connected to it.",
            "accent",
            None,
            vec![],
            build_list(&suggested),
        ));
    }
    children.push(ui::titled_card(
        p,
        "For every computer",
        "Backups first: they keep your files when a drive fails, which snapshots can't.",
        "neutral",
        None,
        vec![],
        build_list(&everyone),
    ));
    if !not_here.is_empty() {
        children.push(ui::titled_card(
            p,
            "For hardware this computer doesn't have now",
            "Here for when you connect some.",
            "neutral",
            None,
            vec![],
            build_list(&not_here),
        ));
    }
    children.push(ui::titled_card(
        p,
        "Asima OS's own care",
        "Health checks, versions, snapshots of your files, the disk and security are in Asima OS Manager.",
        "neutral",
        None,
        vec![ui::button(
            p,
            "Open Asima OS Manager",
            ButtonKind::Secondary,
            Some(Message::OpenManager("health")),
        )],
        vec![],
    ));
    page(p, children)
}

fn design_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Design",
        "Asima UI in three ways: General, Pro and Gamer. The looks and the desktop's appearance are set in Plasma's own settings.",
    )];
    for (title, summary) in [
        (
            "General",
            "Asima UI General: bright, clear, everyday colours.",
        ),
        (
            "Pro",
            "Asima UI Pro: darker, calm and dense for long sessions.",
        ),
        (
            "Gamer",
            "Asima UI Gamer: darker with strong accents for play.",
        ),
    ] {
        children.push(ui::titled_card(
            p,
            title,
            summary,
            "accent",
            None,
            vec![],
            vec![],
        ));
    }
    children.push(ui::titled_card(
        p,
        "Your own look",
        "Global themes, colours, icons, cursors and the wallpaper are in KDE's own settings, with more to download there.",
        "neutral",
        None,
        vec![ui::button(
            p,
            "Open the appearance settings",
            ButtonKind::Ghost,
            Some(Message::OpenSettings("appearance")),
        )],
        vec![],
    ));
    let _ = app;
    page(p, children)
}

fn about_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let app_card = column![
        ui::ui_text(
            p,
            "Asima Setup",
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
            "Sets up what comes from outside Asima OS: Asima Hub and the apps for games, development, AI, the office and children; developer tools, containers and virtual machines; Windows programs and Android apps; and the apps that keep this computer looked after.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ),
    ]
    .spacing(4);
    let _ = app;
    page(
        p,
        vec![
            page_header(p, "About", ""),
            ui::card(p, app_card),
            ui::card(
                p,
                ui::wrapping_text(
                    p,
                    "Made by the Asima OS team. Free software under the GNU General Public License, version 3 or later.",
                    ui::TEXT_XS,
                    Weight::Normal,
                    Tone::Muted,
                ),
            ),
        ],
    )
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

#[allow(dead_code)]
fn _scroll_marker(_: scrollable::Direction) {}
