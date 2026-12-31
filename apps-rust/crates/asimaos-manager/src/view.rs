//! Asima OS Manager's screens in Asima UI: Home, Status, Health, Versions, Snapshots, System
//! changes, Power & Battery, Display, Hardware, Disk use, Security, Sign-in & Biometrics, Shield,
//! Ports, Reset and About (as Main.qml and its pages), with the engines' state.

use crate::engines::{self, PortInfo};
use crate::model::{display_version_pub, App, ChangeRow, Confirm, ConfirmAction, Page};
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::font::Weight;
use iced::widget::{column, container, row, text, Row, Space};
use iced::{Alignment, Color, Element, Length};
use serde_json::Value;

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    ScreenshotTick,
    ScreenshotSaved,
    CloseRequested(iced::window::Id),
    Navigate(&'static str),
    OpenSettings(&'static str),
    OpenApp(&'static str),
    PowerProfile(&'static str),
    ShieldZone(&'static str, bool),
    ChooseShieldNetwork(String),
    ForgetNetwork(String),
    KillSwitch(bool),
    KbdLight(i32),
    MonitorBrightness(String, i32),
    BioToggle(&'static str, bool),
    StartFanControl,
    OpenFanControl,
    CopyReport,
    ReadPorts,
    HostOpenUrl(String),
    SetStorageLimit(String, f64),
    FreeUpHost,
    KeepGpu(String),
    ReleaseGpu(String, String),
    FingerChoice(String),
    FingerEnroll,
    FingerCancel,
    FingerRemoveAll,
    FaceEnroll,
    FaceCancel,
    FaceRemoveAll,
    RunHealthCheck,
    ClearCrashes,
    MakeReport,
    SaveReport(String),
    CopyText(String),
    RevertChange(String),
    SelectChange(String),
    ResetSettings,
    SnapshotNow,
    DeleteSnapshot(String),
    CleanUpSnapshots,
    OpenSnapshots,
    RestoreFiles(String),
    SnapshotSchedule(&'static str),
    MaintenanceWindow(&'static str),
    StartVersionOnce(String),
    MakeVersionCurrent(String),
    TryVersionAgain(String),
    SetStartMenuShown(bool),
    MoveStartOrder(String, i32),
    ShareUpdate(String),
    StopSharing,
    FindOnNetwork,
    GetFromNetwork(String, String),
    FindRescueSticks,
    MakeRescueStick(String),
    RestartNow,
    RestartFirmware,
    CancelKeyApproval,
    CancelRetireKeys,
    CancelKeyChanges,
    KeysResultSeen,
    ApproveKey,
    EnrollTpm,
    EnrollTpmPin,
    RemoveTpm,
    ChangePassphrase,
    NewRecoveryKey,
    DoneKeyWritten,
    PrepareOwnKeys,
    ToggleOwnDrop(String, bool),
    EnrollOwnKeys,
    ToggleRetire(String, bool),
    RetireChosen,
    CancelFactoryReset,
    PrepareReset,
    ConfirmFactoryReset,
    ToggleResetSaved,
    ConfirmWord(String),
    ConfirmSecret(String),
    ConfirmNewSecret(String),
    KeyboardPicked(String),
    ConfirmCancel,
    ConfirmYes,
    DismissToast,
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let sidebar = sidebar(app, p);
    let page_el: Element<'_, Message> = match app.page {
        Page::Home => home_page(app, p),
        Page::Overview => overview_page(app, p),
        Page::Health => health_page(app, p),
        Page::Versions => versions_page(app, p),
        Page::Snapshots => snapshots_page(app, p),
        Page::Changes => changes_page(app, p),
        Page::Power => power_page(app, p),
        Page::Display => display_page(app, p),
        Page::Hardware => hardware_page(app, p),
        Page::Storage => storage_page(app, p),
        Page::Security => security_page(app, p),
        Page::Biometrics => biometrics_page(app, p),
        Page::Shield => shield_page(app, p),
        Page::Ports => ports_page(app, p),
        Page::Reset => reset_page(app, p),
        Page::About => about_page(app, p),
    };
    let base: Element<'_, Message> = ui::shell(p, sidebar, page_el);
    let mut layers: Vec<Element<'_, Message>> = vec![base];
    if let Some(c) = &app.confirm {
        layers.push(confirm_layer(app, p, c));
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

// ─────────────────────────────────────────────────────────────── shared widgets

fn sidebar<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = Vec::new();
    let brand = row![
        ui::mark(38.0, Some("manager")),
        column![
            ui::ui_text(
                p,
                "Asima OS Manager",
                ui::TEXT_LG,
                Weight::Semibold,
                Tone::Normal
            ),
            ui::ui_text(
                p,
                if app.device.model.is_empty() {
                    format!(
                        "Asima OS {}",
                        display_version_pub(app.maint["version"].as_str().unwrap_or(""))
                    )
                } else {
                    app.device.model.clone()
                },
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
    let items: &[(&str, &str, &str)] = &[
        ("", "home", "Home"),
        ("System", "overview", "Status"),
        ("System", "health", "Health"),
        ("System", "versions", "Versions"),
        ("System", "snapshots", "Snapshots"),
        ("System", "changes", "System changes"),
        ("This computer", "power", "Power & Battery"),
        ("This computer", "display", "Display"),
        ("This computer", "hardware", "Hardware"),
        ("This computer", "storage", "Disk use"),
        ("Protection", "security", "Security"),
        ("Protection", "biometrics", "Sign-in & Biometrics"),
        ("Protection", "shield", "Shield"),
        ("Protection", "ports", "Ports"),
        ("Danger zone", "reset", "Reset"),
        ("", "about", "About"),
    ];
    let mut last_section = "";
    for (section, key, label) in items {
        if !section.is_empty() && section != &last_section {
            last_section = section;
            col.push(ui::gap(6.0));
            col.push(
                container(ui::ui_text(
                    p,
                    *section,
                    ui::TEXT_XS,
                    Weight::Semibold,
                    Tone::Subtle,
                ))
                .padding(iced::Padding {
                    left: 12.0,
                    top: 4.0,
                    bottom: 2.0,
                    right: 0.0,
                })
                .into(),
            );
        }
        let active = app.page.key() == *key;
        let mut label_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        label_row = label_row.push(
            container(
                text((*label).to_string())
                    .size(ui::TEXT_MD)
                    .font(if active { ui::semibold() } else { ui::font() })
                    .color(if active { p.accent_text() } else { p.text() }),
            )
            .width(Length::Fill),
        );
        if *key == "versions" && !app.start_menu["unfinished"].is_null() {
            label_row = label_row.push(ui::pill(p, "!", "warn"));
        }
        if *key == "changes" && !app.changes.is_empty() {
            label_row = label_row.push(ui::pill(p, app.changes.len().to_string(), "neutral"));
        }
        let b = iced::widget::button(label_row)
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
            .on_press(Message::Navigate(key));
        col.push(b.into());
    }
    col.push(Space::new().height(Length::Fill).into());
    col.push(ui::gap(8.0));
    col.push(sidebar_footer(app, p));
    container(
        container(column(col).spacing(2).width(Length::Fill))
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

fn sidebar_footer<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let glyph = match app.device.kind.as_str() {
        "handheld" => "▭",
        "laptop" => "▤",
        "tablet" => "▯",
        _ => "▣",
    };
    let battery = if app.battery.present {
        format!("Battery {} %", app.battery.percent)
    } else if app.demo {
        "Demo device".into()
    } else {
        "Plugged in".into()
    };
    let health_ok = app.demo || app.maint["security"]["verity"].as_bool().unwrap_or(false);
    let health_text = if health_ok {
        "System healthy"
    } else {
        "Limited view"
    };
    let content = column![
        row![
            ui::icon_tile(p, glyph, "accent"),
            column![
                ui::ui_text(
                    p,
                    if app.device.type_label.is_empty() {
                        "This computer".to_string()
                    } else {
                        app.device.type_label.clone()
                    },
                    ui::TEXT_SM,
                    Weight::Semibold,
                    Tone::Normal
                ),
                ui::ui_text(p, battery, ui::TEXT_XS, Weight::Normal, Tone::Muted),
            ]
            .spacing(0)
            .width(Length::Fill)
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
        row![
            ui::ui_text(
                p,
                if health_ok { "●" } else { "○" },
                ui::TEXT_SM,
                Weight::Normal,
                if health_ok { Tone::Ok } else { Tone::Warn }
            ),
            ui::ui_text(p, health_text, ui::TEXT_XS, Weight::Normal, Tone::Muted),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    ]
    .spacing(8)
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

fn header<'a>(p: Palette, title: &str, subtitle: &str) -> Element<'a, Message> {
    column![
        ui::title(p, title),
        ui::wrapping_text(p, subtitle, ui::TEXT_LG - 1.0, Weight::Normal, Tone::Muted,),
    ]
    .spacing(8)
    .into()
}

fn header_actions<'a>(
    p: Palette,
    title: &str,
    subtitle: &str,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let texts: Element<'a, Message> = header(p, title, subtitle);
    if actions.is_empty() {
        return texts;
    }
    let mut r = row![]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    r = r.push(container(texts).width(Length::Fill));
    for a in actions {
        r = r.push(a);
    }
    r.into()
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

fn toggle_row<'a>(
    p: Palette,
    title: &str,
    subtitle: &str,
    on: bool,
    msg: Message,
) -> Element<'a, Message> {
    let mut texts: Vec<Element<'a, Message>> = vec![ui::ui_text(
        p,
        title.to_string(),
        ui::TEXT_MD,
        Weight::Medium,
        Tone::Normal,
    )];
    if !subtitle.is_empty() {
        texts.push(ui::wrapping_text(
            p,
            subtitle.to_string(),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    row![
        container(column(texts).spacing(2).width(Length::Fill)).width(Length::Fill),
        container(switch(p, on, Some(msg))).align_y(Alignment::Center)
    ]
    .spacing(12)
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

fn tile<'a>(
    p: Palette,
    label: &str,
    value: &str,
    caption: &str,
    tone: &'static str,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            label.to_string(),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ),
        ui::ui_text(
            p,
            value.to_string(),
            ui::TEXT_XL,
            Weight::Semibold,
            Tone::Normal,
        ),
    ];
    if !caption.is_empty() {
        body.push(ui::wrapping_text(
            p,
            caption.to_string(),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let inner = container(column(body).spacing(3).width(Length::Fill))
        .padding(18.0)
        .width(Length::Fill);
    let styled =
        container(inner)
            .width(Length::Fill)
            .style(move |_| iced::widget::container::Style {
                background: Some(iced::Background::Color(p.surface())),
                border: iced::Border {
                    color: p.border(),
                    width: 1.0,
                    radius: ui::RADIUS_L.into(),
                },
                ..iced::widget::container::Style::default()
            });
    let _ = tone;
    match on_press {
        Some(m) => iced::widget::button(styled)
            .width(Length::Fill)
            .padding(0)
            .on_press(m)
            .style(move |_theme, _s| iced::widget::button::Style {
                background: None,
                text_color: p.text(),
                border: iced::Border::default(),
                ..iced::widget::button::Style::default()
            })
            .into(),
        None => styled.into(),
    }
}

fn banner_with<'a>(
    p: Palette,
    tone: &'static str,
    title: &str,
    text: &str,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = vec![ui::ui_text(
        p,
        title.to_string(),
        ui::TEXT_MD,
        Weight::Semibold,
        Tone::Normal,
    )];
    if !text.is_empty() {
        col.push(ui::wrapping_text(
            p,
            text.to_string(),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !actions.is_empty() {
        let mut r = row![].spacing(8);
        for a in actions {
            r = r.push(a);
        }
        col.push(r.into());
    }
    container(column(col).spacing(5))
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

fn ring<'a>(
    p: Palette,
    value: f32,
    label: String,
    caption: String,
    tone: &'static str,
) -> Element<'a, Message> {
    let ring = container(
        column![
            ui::ui_text(p, label, ui::TEXT_XL, Weight::Bold, Tone::Normal),
            ui::ui_text(p, caption, ui::TEXT_XS, Weight::Normal, Tone::Muted),
        ]
        .spacing(0)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(118.0))
    .height(Length::Fixed(118.0))
    .center_x(Length::Fixed(118.0))
    .center_y(Length::Fixed(118.0))
    .style(move |_| iced::widget::container::Style {
        background: Some(iced::Background::Color(p.surface_alt())),
        border: iced::Border {
            color: p.tone_color(tone),
            width: 8.0,
            radius: 999.0.into(),
        },
        ..iced::widget::container::Style::default()
    });
    let _ = value;
    ring.into()
}

fn fact_row<'a>(p: Palette, label: &str, value: &str) -> Element<'a, Message> {
    column![
        ui::ui_text(
            p,
            label.to_string(),
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted
        ),
        ui::ui_text(
            p,
            value.to_string(),
            ui::TEXT_LG,
            Weight::Semibold,
            Tone::Normal
        ),
    ]
    .spacing(2)
    .into()
}

// ─────────────────────────────────────────────────────────────── Home

fn home_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let d = &app.device;
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Asima OS Manager",
        "Your device, your way: power, display, sign-in and protection in one place.",
    )];
    // Hero card
    let mut hero_col: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            d.type_label.clone(),
            ui::TEXT_XS,
            Weight::Semibold,
            Tone::Muted,
        ),
        ui::title(p, d.model.clone()),
        ui::ui_text(
            p,
            format!(
                "{}  ·  {} GB memory",
                d.cpu,
                (d.memory / 1_073_741_824.0).round() as i64
            ),
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ),
    ];
    let mut chips_row = Row::new().spacing(8).align_y(Alignment::Center);
    if app.battery.present {
        chips_row = chips_row.push(ui::pill(
            p,
            format!("Battery {} %", app.battery.percent),
            "ok",
        ));
    }
    if app.power.available {
        let name = match app.power.profile.as_str() {
            "power-saver" => "Power saver",
            "performance" => "Performance",
            _ => "Balanced",
        };
        chips_row = chips_row.push(ui::pill(p, name, "info"));
    }
    let zone_name = match app.shield.zone.as_str() {
        "public" => "Public",
        "developer" => "Developer",
        "open" => "Not secure",
        _ => "Home",
    };
    chips_row = chips_row.push(ui::pill(p, format!("Shield: {zone_name}"), "accent"));
    hero_col.push(chips_row.into());
    children.push(ui::card(
        p,
        row![
            container(column(hero_col).spacing(5).width(Length::Fill)).width(Length::Fill),
            ring(
                p,
                (app.battery.percent as f32) / 100.0,
                format!("{}%", app.battery.percent),
                if app.battery.status == "Charging" {
                    "charging".into()
                } else {
                    "battery".into()
                },
                if app.battery.percent < 15 {
                    "error"
                } else if app.battery.percent < 30 {
                    "warn"
                } else {
                    "ok"
                },
            )
        ]
        .spacing(20)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    ));

    // Quick settings
    children.push(ui::ui_text(
        p,
        "QUICK SETTINGS",
        ui::TEXT_XS,
        Weight::Semibold,
        Tone::Subtle,
    ));
    let profile_name = match app.power.profile.as_str() {
        "power-saver" => "Power saver",
        "performance" => "Performance",
        _ => "Balanced",
    };
    let sign_in = [
        if app.face.faces.is_empty() {
            String::new()
        } else {
            "Face".into()
        },
        if app.finger.enrolled.is_empty() {
            String::new()
        } else {
            format!("{} finger(s)", app.finger.enrolled.len())
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" + ");
    let mut tiles: Vec<Element<'a, Message>> = vec![
        tile(
            p,
            "Power mode",
            profile_name,
            "",
            "accent",
            Some(Message::PowerProfile(match app.power.profile.as_str() {
                "power-saver" => "balanced",
                "balanced" => "performance",
                _ => "power-saver",
            })),
        ),
        tile(
            p,
            "Shield",
            &format!("{zone_name} mode"),
            "",
            "ok",
            Some(Message::Navigate("shield")),
        ),
    ];
    if app.display.kbd_available {
        tiles.push(tile(
            p,
            "Keyboard light",
            &if app.display.kbd_level > 0 {
                format!("Level {} of {}", app.display.kbd_level, app.display.kbd_max)
            } else {
                "Off".to_string()
            },
            "",
            "info",
            Some(Message::KbdLight(
                (app.display.kbd_level + 1) % (app.display.kbd_max.max(1) + 1),
            )),
        ));
    }
    tiles.push(tile(
        p,
        "Sign-in",
        if sign_in.is_empty() {
            "Password"
        } else {
            &sign_in
        },
        "",
        "info",
        Some(Message::Navigate("biometrics")),
    ));
    tiles.push(tile(
        p,
        "VPN kill-switch",
        if app.shield.kill_switch {
            "Blocks traffic without VPN"
        } else {
            "Off"
        },
        "",
        if app.shield.kill_switch {
            "ok"
        } else {
            "neutral"
        },
        Some(Message::KillSwitch(!app.shield.kill_switch)),
    ));
    let mut it = tiles.into_iter();
    while let Some(first) = it.next() {
        let second = it.next();
        let third = it.next();
        let mut r = row![].spacing(14).width(Length::Fill);
        r = r.push(container(first).width(Length::Fill));
        if let Some(second) = second {
            r = r.push(container(second).width(Length::Fill));
        }
        if let Some(third) = third {
            r = r.push(container(third).width(Length::Fill));
        }
        children.push(r.into());
    }

    // Protection at a glance
    let body: Vec<Element<'a, Message>> = vec![
        ui::list_row(
            p,
            "Shield mode",
            "Who may connect to this computer",
            zone_name,
            "ok",
        ),
        ui::list_row(
            p,
            "VPN kill-switch",
            "",
            if app.shield.kill_switch { "On" } else { "Off" },
            if app.shield.kill_switch {
                "ok"
            } else {
                "neutral"
            },
        ),
        ui::list_row(
            p,
            "Sign-in",
            "",
            if sign_in.is_empty() {
                "Password"
            } else {
                &sign_in
            },
            "neutral",
        ),
    ];
    children.push(ui::titled_card(
        p,
        "Protection",
        "Firewall and sign-in",
        "ok",
        None,
        vec![ui::button(
            p,
            "Shield",
            ButtonKind::Ghost,
            Some(Message::Navigate("shield")),
        )],
        body,
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Status

fn overview_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> =
        vec![header(p, "Status", "How your Asima OS is doing today.")];
    let facts = app.health_facts();
    let mut hero_col: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            "SYSTEM STATUS",
            ui::TEXT_XS,
            Weight::Semibold,
            Tone::Muted,
        ),
        ui::title(p, app.health_title()),
        ui::wrapping_text(
            p,
            app.health_text(),
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ),
    ];
    if !facts.is_empty() {
        let mut chips_row = Row::new().spacing(8);
        for f in &facts {
            chips_row = chips_row.push(ui::pill(p, f.clone(), "ok"));
        }
        hero_col.push(chips_row.into());
    }
    let version = display_version_pub(app.maint["version"].as_str().unwrap_or(""));
    children.push(ui::card(
        p,
        column![row![
            container(column(hero_col).spacing(6).width(Length::Fill)).width(Length::Fill),
            column![
                ui::ui_text(p, "Asima OS", ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ui::ui_text(p, version, ui::TEXT_XL, Weight::Bold, Tone::Normal),
                ui::ui_text(
                    p,
                    app.device.kernel.clone(),
                    ui::TEXT_XS,
                    Weight::Normal,
                    Tone::Muted
                ),
                ui::gap(6.0),
                ui::button(
                    p,
                    "Run health check",
                    ButtonKind::Primary,
                    Some(Message::RunHealthCheck),
                ),
            ]
            .spacing(2)
            .align_x(Alignment::End),
        ]
        .spacing(20)
        .align_y(Alignment::Center)
        .width(Length::Fill),]
        .width(Length::Fill),
    ));

    let storage = app.maint_value("storage");
    let total = storage["total"].as_f64().unwrap_or(0.0);
    let free = storage["free"].as_f64().unwrap_or(0.0);
    let used = (total - free).max(0.0);
    let site = app.maint_value("snapshotInfo");
    let snaps = site["snapshotsDaily"].as_i64().unwrap_or(0)
        + site["snapshotsUpdate"].as_i64().unwrap_or(0);
    let sec = app.maint_value("security");
    let sb_on = sec["secureBoot"].as_str() == Some("on");
    children.push(
        row![
            container(tile(
                p,
                "Storage",
                &format!("{} free", ui::bytes(free)),
                &format!("{} of {} used", ui::bytes(used), ui::bytes(total)),
                "info",
                Some(Message::Navigate("health")),
            ))
            .width(Length::Fill),
            container(tile(
                p,
                "Security",
                if sb_on {
                    "Secure Boot on"
                } else {
                    "Secure Boot off"
                },
                if sec["encrypted"].as_bool().unwrap_or(false) {
                    "Disk encrypted"
                } else {
                    "Disk not encrypted"
                },
                if sb_on { "ok" } else { "warn" },
                Some(Message::Navigate("security")),
            ))
            .width(Length::Fill),
            container(tile(
                p,
                "Snapshots",
                &format!("{snaps} kept"),
                "Undo for deleted files",
                "info",
                Some(Message::Navigate("snapshots")),
            ))
            .width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );

    // Flatpak + activity
    let fp = &app.flatpak;
    let mut fp_body: Vec<Element<'a, Message>> = vec![ui::list_row(
        p,
        "Installed apps",
        "",
        fp["apps"].to_string(),
        "neutral",
    )];
    let fp_size = fp["size"].as_f64().unwrap_or(-1.0);
    if fp_size > 0.0 {
        fp_body.push(ui::list_row(
            p,
            "On disk",
            "",
            ui::bytes(fp_size),
            "neutral",
        ));
    }
    fp_body.push(
        row![
            ui::button(
                p,
                "Asima App Center",
                ButtonKind::Secondary,
                Some(Message::OpenApp("asimaos-appcenter --page installed")),
            ),
            ui::button(
                p,
                "Asima Updater",
                ButtonKind::Ghost,
                Some(Message::OpenApp("asimaos-updater")),
            ),
        ]
        .spacing(8)
        .into(),
    );
    let fp_card = ui::titled_card(
        p,
        "Flatpak apps",
        "Asima App Center installs, updates and tidies every kind of app; Asima OS itself updates with Asima Updater.",
        "ok",
        None,
        vec![],
        fp_body,
    );
    let mut act_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, a) in demo_activity(app).iter().enumerate() {
        act_body.push(ui::list_row(
            p,
            a.0.clone(),
            a.1.clone(),
            a.2.clone(),
            "neutral",
        ));
        let _ = i;
    }
    let act_card = ui::titled_card(
        p,
        "Recent activity",
        "What Asima OS did in the background",
        "info",
        None,
        vec![],
        act_body,
    );
    children.push(
        row![
            container(fp_card).width(Length::Fill),
            container(act_card).width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );
    page(p, children)
}

fn demo_activity(app: &App) -> Vec<(String, String, String)> {
    let _ = app;
    vec![
        (
            "Asima OS 2026.11.15.1 started".into(),
            "Boot checks passed · marked good".into(),
            "Today, 09:12".into(),
        ),
        (
            "Snapshot of your files".into(),
            "212 MB · kept 14 days".into(),
            "Today, 03:00".into(),
        ),
        (
            "Apps updated".into(),
            "3 Flatpak apps · Asima App Center".into(),
            "Yesterday, 21:04".into(),
        ),
        (
            "Disk check finished".into(),
            "No errors found".into(),
            "Sunday, 02:00".into(),
        ),
    ]
}

// ─────────────────────────────────────────────────────────────── Health

fn secs_text(v: f64) -> String {
    if v >= 60.0 {
        format!(
            "{} min {} s",
            (v / 60.0).floor() as i64,
            (v % 60.0).round() as i64
        )
    } else {
        format!("{v:.1} s")
    }
}

fn health_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let checks = &app.health_checks;
    let total = checks.len();
    let passed = checks.iter().filter(|c| c["tone"] == "ok").count();
    let mut children: Vec<Element<'a, Message>> = vec![header_actions(
        p,
        "Health",
        "The checks that keep Asima OS reliable, and when they last ran.",
        vec![ui::button(
            p,
            if app.checking {
                "Checking…"
            } else {
                "Run full check"
            },
            ButtonKind::Primary,
            if app.checking {
                None
            } else {
                Some(Message::RunHealthCheck)
            },
        )],
    )];
    let summary = if app.checking {
        "Checking system files, boot, disk and security…".to_string()
    } else {
        format!(
            "Last full check: {}",
            app.maint["lastCheck"].as_str().unwrap_or("never")
        )
    };
    children.push(ui::card(
        p,
        row![
            ring(
                p,
                if total > 0 {
                    passed as f32 / total as f32
                } else {
                    0.0
                },
                format!("{passed}/{total}"),
                "checks".into(),
                if passed == total { "ok" } else { "warn" },
            ),
            column![
                ui::ui_text(
                    p,
                    if passed == total {
                        "All checks passed".into()
                    } else {
                        format!("{} checks need attention", total - passed)
                    },
                    ui::TEXT_LG,
                    Weight::Semibold,
                    Tone::Normal
                ),
                ui::ui_text(p, summary, ui::TEXT_MD, Weight::Normal, Tone::Muted),
                if app.checking {
                    ui::progress(p, 0.5, "accent")
                } else {
                    Space::new().height(Length::Fixed(0.0)).into()
                },
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(20)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    ));
    let mut check_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, c) in checks.iter().enumerate() {
        let title = c["title"].as_str().unwrap_or("").to_string();
        let detail = c["detail"].as_str().unwrap_or("").to_string();
        let value = c["value"].as_str().unwrap_or("").to_string();
        let tone = match c["tone"].as_str().unwrap_or("neutral") {
            "ok" => "ok",
            "warn" => "warn",
            "error" => "error",
            _ => "neutral",
        };
        check_body.push(ui::list_row(p, title, detail, value, tone));
        if i + 1 < checks.len() {
            check_body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "Checks",
        "",
        "ok",
        None,
        vec![],
        check_body,
    ));
    let open_crashes = app
        .crashes
        .iter()
        .filter(|c| !c["resolved"].as_bool().unwrap_or(false))
        .count();
    let crash_sub: String = if app.crashes.is_empty() {
        "None. Asima OS started properly every time.".into()
    } else if open_crashes == 0 {
        "All fixed: Asima OS has started properly since. Kept here as history until you clear it."
            .into()
    } else {
        "Asima OS went back to a working version by itself. This is what happened.".into()
    };
    let mut crash_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, c) in app.crashes.iter().enumerate() {
        let resolved = c["resolved"].as_bool().unwrap_or(false);
        let title = c["title"].as_str().unwrap_or("").to_string();
        let sub = format!(
            "{} · {}{}",
            c["when"].as_str().unwrap_or(""),
            c["detail"].as_str().unwrap_or(""),
            if resolved { " · fixed since" } else { "" }
        );
        crash_body.push(ui::list_row(
            p,
            title,
            sub,
            if resolved { "Fixed" } else { "" },
            if resolved { "neutral" } else { "warn" },
        ));
        let log = c["log"].as_str().unwrap_or("");
        if !log.is_empty() {
            crash_body.push(ui::card(
                p,
                ui::wrapping_text(p, log.to_string(), ui::TEXT_XS, Weight::Normal, Tone::Muted),
            ));
        }
        if i + 1 < app.crashes.len() {
            crash_body.push(divider(p));
        }
    }
    let mut crash_actions: Vec<Element<'a, Message>> = Vec::new();
    if !app.crashes.is_empty() {
        crash_actions.push(ui::button(
            p,
            "Clear old results",
            ButtonKind::Ghost,
            Some(Message::ClearCrashes),
        ));
    }
    children.push(ui::titled_card(
        p,
        "Failed starts and crashes",
        &crash_sub,
        if open_crashes == 0 { "ok" } else { "warn" },
        None,
        crash_actions,
        crash_body,
    ));
    let mut report_body: Vec<Element<'a, Message>> = Vec::new();
    if !app.report.is_empty() {
        report_body.push(ui::card(
            p,
            ui::wrapping_text(
                p,
                app.report.clone(),
                ui::TEXT_XS,
                Weight::Normal,
                Tone::Muted,
            ),
        ));
        report_body.push(
            row![
                ui::button(
                    p,
                    "Save…",
                    ButtonKind::Primary,
                    Some(Message::SaveReport("asimaos-problem-report.txt".into())),
                ),
                ui::button(
                    p,
                    "Copy",
                    ButtonKind::Secondary,
                    Some(Message::CopyText(app.report.clone())),
                ),
            ]
            .spacing(8)
            .into(),
        );
    }
    children.push(ui::titled_card(
        p,
        "Problem report",
        "Collects the versions, the health check, failed starts and recent errors. You read and edit it before saving it; nothing is sent.",
        "info",
        None,
        vec![ui::button(
            p,
            if app.reporting {
                "Collecting…"
            } else if app.report.is_empty() {
                "Make a report"
            } else {
                "Make it again"
            },
            if app.report.is_empty() {
                ButtonKind::Primary
            } else {
                ButtonKind::Ghost
            },
            if app.reporting {
                None
            } else {
                Some(Message::MakeReport)
            },
        )],
        report_body,
    ));
    // disks
    for d in &app.disks {
        let failing =
            d["passed"].as_bool() == Some(false) || d["newErrors"].as_i64().unwrap_or(0) > 0;
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        body.push(ui::list_row(
            p,
            "Wear",
            "",
            format!("{} % of its rated life", d["used"].as_i64().unwrap_or(0)),
            if failing { "error" } else { "ok" },
        ));
        body.push(ui::list_row(
            p,
            "Errors",
            "",
            d["errors"].to_string(),
            "neutral",
        ));
        let years = d["yearsLeft"].as_f64().unwrap_or(-1.0);
        body.push(ui::list_row(
            p,
            "At this pace",
            "",
            if years < 0.0 {
                "Known after a few months of use".into()
            } else if years > 10.0 {
                "More than 10 years of use left".into()
            } else {
                format!(
                    "About {} year(s) of use left",
                    years.round().max(1.0) as i64
                )
            },
            "neutral",
        ));
        children.push(ui::titled_card(
            p,
            d["model"].as_str().unwrap_or("Disk"),
            format!(
                "SSD · {} · {} written",
                d["device"].as_str().unwrap_or(""),
                ui::bytes(d["written"].as_f64().unwrap_or(0.0))
            ),
            if failing { "error" } else { "ok" },
            None,
            vec![],
            body,
        ));
    }
    // start time
    let phases = app.start_time["phases"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !phases.is_empty() {
        let mut body: Vec<Element<'a, Message>> = vec![ui::list_row(
            p,
            "The last start took",
            "From switching on to the sign-in screen",
            secs_text(app.start_time["total"].as_f64().unwrap_or(0.0)),
            "neutral",
        )];
        let names: &[(&str, &str)] = &[
            ("firmware", "The computer's firmware"),
            ("loader", "The start menu"),
            ("kernel", "The Linux kernel"),
            ("initrd", "Start-up image"),
            ("userspace", "The system and the desktop's services"),
        ];
        for ph in &phases {
            let id = ph["id"].as_str().unwrap_or("");
            let title = names
                .iter()
                .find(|n| n.0 == id)
                .map(|n| n.1.to_string())
                .unwrap_or_else(|| id.to_string());
            body.push(ui::list_row(
                p,
                &title,
                "",
                secs_text(ph["seconds"].as_f64().unwrap_or(0.0)),
                "neutral",
            ));
        }
        children.push(ui::titled_card(
            p,
            "The last start",
            "",
            "info",
            None,
            vec![],
            body,
        ));
    }
    // timers
    if !app.timers.is_empty() {
        let mut body: Vec<Element<'a, Message>> = vec![
            ui::ui_text(p, "When", ui::TEXT_MD, Weight::Medium, Tone::Normal),
            chips(
                p,
                vec![
                    ("any".into(), "Any time".into()),
                    ("night".into(), "At night (01:00–04:00)".into()),
                    ("evening".into(), "In the evening (19:00–22:00)".into()),
                ],
                app.maintenance_window.clone(),
                |w| {
                    Message::MaintenanceWindow(match w.as_str() {
                        "night" => "night",
                        "evening" => "evening",
                        _ => "any",
                    })
                },
            ),
        ];
        for t in &app.timers {
            let last = t["last"].as_str().unwrap_or("");
            let sub = if last.is_empty() {
                t["every"].as_str().unwrap_or("").to_string()
            } else {
                format!("{} · last: {last}", t["every"].as_str().unwrap_or(""))
            };
            body.push(ui::list_row(
                p,
                t["title"].as_str().unwrap_or(""),
                sub,
                format!("Next: {}", t["next"].as_str().unwrap_or("")),
                "neutral",
            ));
        }
        children.push(ui::titled_card(
            p,
            "Automatic maintenance",
            "Runs quietly in the background. A computer that is off at the time catches up soon after it starts.",
            "info",
            None,
            vec![],
            body,
        ));
    }
    children.push(ui::titled_card(
        p,
        "Free up space",
        "Unused app runtimes, old program versions and leftovers are removed in Asima App Center; unused container images on the Disk use page. Your files stay.",
        "info",
        None,
        vec![],
        vec![
            row![
                ui::button(
                    p,
                    "Apps: Asima App Center",
                    ButtonKind::Secondary,
                    Some(Message::OpenApp("asimaos-appcenter --page installed")),
                ),
                ui::button(
                    p,
                    "Containers and VMs: Disk use",
                    ButtonKind::Ghost,
                    Some(Message::Navigate("storage")),
                ),
            ]
            .spacing(8)
            .into(),
        ],
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Versions

fn versions_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Versions",
        "The start menu keeps two versions, the current one and a backup, so you can always go back.",
    )];
    let unfinished = &app.start_menu["unfinished"];
    let running_shown = display_version_pub(app.start_menu["running"].as_str().unwrap_or(""));
    if unfinished.is_object() {
        let version = display_version_pub(unfinished["version"].as_str().unwrap_or(""));
        let tries = unfinished["tries"].as_i64().unwrap_or(0);
        children.push(banner_with(
            p,
            "warn",
            &format!("Asima OS {version} didn't finish starting"),
            &format!(
                "It didn't finish starting {tries} time(s), so your computer started the version before it, {running_shown}, and keeps starting it. Nothing in the start menu moved. Try the new version again, or keep the one you are using: the other one is then removed with the next update."
            ),
            vec![ui::button(
                p,
                "Keep this one",
                ButtonKind::Primary,
                Some(Message::MakeVersionCurrent(
                    app.start_menu["running"].as_str().unwrap_or("").into(),
                )),
            ),
            ui::button(
                p,
                "Try it again",
                ButtonKind::Secondary,
                Some(Message::TryVersionAgain(
                    unfinished["version"].as_str().unwrap_or("").into(),
                )),
            )],
        ));
    }
    let rollback = app.start_menu["settingsRollback"].as_str().unwrap_or("");
    if !rollback.is_empty() {
        children.push(ui::banner(
            p,
            "Settings go back at the next start",
            format!(
                "The update to {} didn't finish starting and had changed system settings. At the next start they go back to how they were before it, unless you try it again first. Your files are not touched.",
                display_version_pub(rollback)
            ),
            "info",
        ));
    }
    if !app.trouble.is_empty() {
        let backup = app.versions.iter().find(|v| v["role"] == "backup").cloned();
        let mut acts = Vec::new();
        if let Some(b) = &backup {
            let v = b["version"].as_str().unwrap_or("").to_string();
            acts.push(ui::button(
                p,
                format!("Go back to {}", display_version_pub(&v)),
                ButtonKind::Primary,
                Some(Message::MakeVersionCurrent(v)),
            ));
        }
        let trouble_text = if let Some(b) = &backup {
            format!(
                "Go back to {} to keep working. Your files, apps and settings are not touched, and the update can be tried again later.",
                display_version_pub(b["version"].as_str().unwrap_or(""))
            )
        } else {
            "There is no other version to go back to. Asima Rescue (in the start menu) can reinstall Asima OS from a USB stick.".to_string()
        };
        children.push(banner_with(
            p,
            "warn",
            &format!(
                "The desktop kept failing since the update to {}",
                display_version_pub(&app.trouble)
            ),
            &trouble_text,
            acts,
        ));
    }
    children.push(ui::banner(
        p,
        "Automatic safety net",
        "If a new version doesn't finish starting five times in a row, your computer starts the backup by itself; turning it off while the passphrase is asked doesn't count. Nothing in the start menu moves: you choose here whether to try the new version again or keep the backup. Going back never touches your files.",
        "info",
    ));
    if app.versions.is_empty() {
        children.push(ui::wrapping_text(
            p,
            "The versions are shown by Asima OS Manager's service, which isn't available on this computer.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut iter = app.versions.iter();
    while let Some(first) = iter.next() {
        let second = iter.next();
        let mut r = row![]
            .spacing(20)
            .width(Length::Fill)
            .align_y(Alignment::Start);
        r = r.push(container(version_card(app, p, first)).width(Length::Fill));
        if let Some(second) = second {
            r = r.push(container(version_card(app, p, second)).width(Length::Fill));
        } else {
            r = r.push(Space::new().width(Length::Fill));
        }
        children.push(r.into());
    }
    // Start menu
    let order: Vec<String> = app.start_menu["order"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["current".into(), "backup".into(), "rescue".into()]);
    let menu_roles: std::collections::HashSet<String> = app
        .versions
        .iter()
        .filter_map(|v| v["menuRole"].as_str().map(String::from))
        .collect();
    let present = |place: &str| -> bool {
        if place == "rescue" {
            app.rescue_stick["available"].as_bool().unwrap_or(false)
        } else {
            menu_roles.contains(place)
        }
    };
    let rows: Vec<String> = order.iter().filter(|p| present(p)).cloned().collect();
    let starts_first = if app.start_menu["currentOnTrial"].as_bool().unwrap_or(false) {
        "current".to_string()
    } else {
        rows.iter()
            .find(|p| {
                !(*p == "current" && app.start_menu["currentSkipped"].as_bool().unwrap_or(false))
            })
            .cloned()
            .unwrap_or_default()
    };
    let menu_shown = app.start_menu["shown"].as_bool().unwrap_or(false);
    let mut menu_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, place) in rows.iter().enumerate() {
        let version_of = |place: &str| -> String {
            app.versions
                .iter()
                .find(|v| v["menuRole"].as_str() == Some(place))
                .and_then(|v| v["version"].as_str())
                .map(display_version_pub)
                .unwrap_or_default()
        };
        let title = if place == "current" {
            format!("Asima OS {} (current)", version_of("current"))
        } else if place == "backup" {
            format!("Asima OS {} (backup)", version_of("backup"))
        } else {
            "Asima Rescue".to_string()
        };
        let sub = if *place == starts_first {
            "Starts by itself"
        } else if place == "current" && app.start_menu["currentSkipped"].as_bool().unwrap_or(false)
        {
            "Didn't finish starting: passed over until you choose above"
        } else {
            ""
        };
        let mut rr = row![]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        rr = rr.push(
            container(
                column![
                    ui::ui_text(p, title, ui::TEXT_MD, Weight::Medium, Tone::Normal),
                    if sub.is_empty() {
                        Space::new().height(Length::Fixed(0.0)).into()
                    } else {
                        ui::ui_text(p, sub.to_string(), ui::TEXT_SM, Weight::Normal, Tone::Muted)
                    },
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        let up_enabled = i > 0;
        rr = rr.push(ui::button(
            p,
            "Up",
            ButtonKind::Ghost,
            if up_enabled {
                Some(Message::MoveStartOrder(place.clone(), -1))
            } else {
                None
            },
        ));
        let down_enabled = i + 1 < rows.len();
        rr = rr.push(ui::button(
            p,
            "Down",
            ButtonKind::Ghost,
            if down_enabled {
                Some(Message::MoveStartOrder(place.clone(), 1))
            } else {
                None
            },
        ));
        menu_body.push(rr.into());
        if i + 1 < rows.len() {
            menu_body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "The start menu",
        format!(
            "{} The entry on top starts by itself. After an update, the new version goes first until it has started once.",
            if menu_shown {
                "Shows for three seconds at every start."
            } else {
                "Hidden: the computer starts straight away. Hold Space while it starts to choose."
            }
        ),
        "info",
        None,
        vec![switch(p, menu_shown, Some(Message::SetStartMenuShown(!menu_shown)))],
        menu_body,
    ));
    // Updates on this network
    let sharing = app.network["sharing"].as_str().unwrap_or("");
    let looking = app.network["looking"].as_bool().unwrap_or(false);
    let downloading = app.network["downloading"].as_f64().unwrap_or(-1.0);
    let found = app.network["found"].as_array().cloned().unwrap_or_default();
    let mut net_body: Vec<Element<'a, Message>> = Vec::new();
    net_body.push(
        row![
            container(
                column![
                    ui::ui_text(
                        p,
                        if sharing.is_empty() {
                            "Share an update file".into()
                        } else {
                            format!("Sharing {sharing} for an hour")
                        },
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::ui_text(
                        p,
                        if sharing.is_empty() {
                            "A file you have (from Asima Hub or a USB stick), for the next hour."
                        } else {
                            "Other computers find it under Asima OS Manager → Versions → Updates on this network."
                        },
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted
                    ),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
            if sharing.is_empty() {
                ui::button(p, "Choose file…", ButtonKind::Ghost, Some(Message::ShareUpdate("".into())))
            } else {
                ui::button(p, "Stop sharing", ButtonKind::Ghost, Some(Message::StopSharing))
            },
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into(),
    );
    for f in &found {
        let url = f["url"].as_str().unwrap_or("").to_string();
        let file = f["file"].as_str().unwrap_or("").to_string();
        net_body.push(
            row![
                container(
                    column![
                        ui::ui_text(
                            p,
                            f["name"].as_str().unwrap_or("").to_string(),
                            ui::TEXT_MD,
                            Weight::Medium,
                            Tone::Normal
                        ),
                        ui::ui_text(p, file, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill),
                ui::button(
                    p,
                    "Get it",
                    ButtonKind::Secondary,
                    if downloading >= 0.0 {
                        None
                    } else {
                        Some(Message::GetFromNetwork(
                            url,
                            f["file"].as_str().unwrap_or("").to_string(),
                        ))
                    },
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
    }
    if downloading >= 0.0 {
        net_body.push(ui::progress(p, downloading as f32, "accent"));
    }
    if found.is_empty() && !looking {
        net_body.push(ui::ui_text(
            p,
            "No computer shares an update right now.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    children.push(ui::titled_card(
        p,
        "Updates on this network",
        "Share an update file with other Asima OS computers here, or get one from them: no internet needed. Asima Updater checks and installs it like any other file.",
        "info",
        None,
        vec![ui::button(
            p,
            if looking { "Looking…" } else { "Look on this network" },
            ButtonKind::Ghost,
            if looking || downloading >= 0.0 {
                None
            } else {
                Some(Message::FindOnNetwork)
            },
        )],
        net_body,
    ));
    // Rescue stick
    if app.rescue_stick["available"].as_bool().unwrap_or(false) {
        let sticks = app.rescue_stick["sticks"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let last = app.rescue_stick["last"].clone();
        let last_state = last["state"].as_str().unwrap_or("");
        let writing = last_state == "writing";
        let looking = app.rescue_stick["looking"].as_bool().unwrap_or(false);
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        if !last_state.is_empty() && !writing {
            body.push(ui::banner(
                p,
                if last_state == "done" {
                    "The Rescue stick is ready"
                } else {
                    "The Rescue stick couldn't be made"
                },
                if last_state == "done" {
                    "Keep it somewhere safe. To use it, start the computer from it (the firmware's boot menu, often F12, F8 or Esc). On another computer with Secure Boot, the Asima OS key is approved once, as with the installer."
                } else {
                    last["error"].as_str().unwrap_or("")
                },
                if last_state == "done" { "ok" } else { "error" },
            ));
        }
        for (i, s) in sticks.iter().enumerate() {
            let path = s["path"].as_str().unwrap_or("").to_string();
            let mounted = s["mounted"].as_bool().unwrap_or(false);
            let sub = if mounted {
                format!(
                    "{} · open: unmount it first",
                    ui::bytes(s["size"].as_f64().unwrap_or(0.0))
                )
            } else {
                format!("{} · {path}", ui::bytes(s["size"].as_f64().unwrap_or(0.0)))
            };
            body.push(
                row![
                    container(
                        column![
                            ui::ui_text(
                                p,
                                s["name"].as_str().unwrap_or(&path).to_string(),
                                ui::TEXT_MD,
                                Weight::Medium,
                                Tone::Normal
                            ),
                            ui::text_input_field(p, "", "", |_| Message::Tick, false),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill),
                    ui::button(
                        p,
                        "Make Rescue stick",
                        ButtonKind::Secondary,
                        if mounted || writing {
                            None
                        } else {
                            Some(Message::MakeRescueStick(path.clone()))
                        },
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .into(),
            );
            let _ = sub;
            if i + 1 < sticks.len() {
                body.push(divider(p));
            }
        }
        if sticks.is_empty() && !looking {
            body.push(ui::ui_text(
                p,
                "No USB stick found. Plug one in and look again.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
        }
        children.push(ui::titled_card(
            p,
            "Asima Rescue on a USB stick",
            "Asima Rescue is in the start menu. On a USB stick it also helps when this computer's own disk won't start at all. Any stick from 1 GB; everything on it is erased.",
            "info",
            None,
            vec![ui::button(
                p,
                if looking { "Looking…" } else { "Look for USB sticks" },
                ButtonKind::Ghost,
                if looking || writing {
                    None
                } else {
                    Some(Message::FindRescueSticks)
                },
            )],
            body,
        ));
    }
    // What going back changes
    children.push(ui::titled_card(
        p,
        "What going back changes",
        "",
        "info",
        None,
        vec![],
        vec![
            ui::list_row(p, "The system", "Programs, drivers and the desktop return to the previous version.", "Changes", "accent"),
            ui::list_row(p, "Your files, apps and settings", "Documents, Flatpak apps, containers, VMs and your settings stay exactly as they are.", "Kept", "ok"),
            ui::list_row(p, "The newer version", "Stays installed. You can switch back to it at any time.", "Kept", "ok"),
        ],
    ));
    page(p, children)
}

fn version_card<'a>(app: &App, p: Palette, v: &Value) -> Element<'a, Message> {
    let role = v["role"].as_str().unwrap_or("");
    let running = role == "running";
    let next = role == "next";
    let backup = role == "backup";
    let unfinished = role == "unfinished";
    let failed = role == "failed";
    let title = if running {
        "Running now".to_string()
    } else if next {
        if v["fresh"].as_bool().unwrap_or(false) {
            "New version".into()
        } else if v["menuRole"].as_str() == Some("current") {
            "Current version".into()
        } else {
            "Backup version".into()
        }
    } else if backup {
        "Backup version".into()
    } else if unfinished {
        "New version".into()
    } else if failed {
        "Didn't start".into()
    } else {
        "Older version".into()
    };
    let tone = if running {
        "ok"
    } else if next {
        "accent"
    } else if failed || unfinished {
        "error"
    } else {
        "info"
    };
    let version = display_version_pub(v["version"].as_str().unwrap_or(""));
    let mut body: Vec<Element<'a, Message>> = vec![
        ui::title(p, version.clone()),
        ui::wrapping_text(
            p,
            v["detail"].as_str().unwrap_or("").to_string(),
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ),
        ui::list_row(
            p,
            "Installed",
            "",
            v["installed"].as_str().unwrap_or("–"),
            "neutral",
        ),
        ui::list_row(
            p,
            "Size on disk",
            "",
            ui::bytes(v["size"].as_f64().unwrap_or(0.0)),
            "neutral",
        ),
        ui::list_row(
            p,
            "Last start",
            "",
            v["boot"].as_str().unwrap_or("–"),
            "neutral",
        ),
    ];
    if next && v["fresh"].as_bool().unwrap_or(false) {
        body.push(ui::button(
            p,
            "Restart now",
            ButtonKind::Primary,
            Some(Message::RestartNow),
        ));
    }
    if backup {
        let ver = v["version"].as_str().unwrap_or("").to_string();
        body.push(
            row![
                ui::button(
                    p,
                    "Make it the current version",
                    ButtonKind::Primary,
                    Some(Message::MakeVersionCurrent(ver.clone())),
                ),
                ui::button(
                    p,
                    "Start it once",
                    ButtonKind::Secondary,
                    Some(Message::StartVersionOnce(ver)),
                ),
            ]
            .spacing(8)
            .into(),
        );
    }
    if v["startedOnce"].as_bool().unwrap_or(false) {
        body.push(ui::button(
            p,
            "Keep using this version",
            ButtonKind::Primary,
            Some(Message::MakeVersionCurrent(
                v["version"].as_str().unwrap_or("").into(),
            )),
        ));
    }
    if failed || unfinished {
        body.push(ui::button(
            p,
            "Try it again",
            ButtonKind::Secondary,
            Some(Message::TryVersionAgain(
                v["version"].as_str().unwrap_or("").into(),
            )),
        ));
    }
    if running {
        body.push(ui::ui_text(
            p,
            "This is the version you are using now.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Subtle,
        ));
    }
    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    let menu_title = v["menuTitle"].as_str().unwrap_or("");
    if !menu_title.is_empty() {
        actions.push(ui::pill(p, format!("Start menu: {menu_title}"), "neutral"));
    }
    actions.push(ui::pill(
        p,
        v["statusText"].as_str().unwrap_or(""),
        "neutral",
    ));
    let _ = app;
    ui::titled_card(p, title, "", tone, None, actions, body)
}

// ─────────────────────────────────────────────────────────────── Snapshots

fn snapshots_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Snapshots",
        "Snapshots undo mistakes on this disk: your files, and the computer's settings and accounts, as they were.",
    )];
    let info = app.maint_value("snapshotInfo");
    let sched = info["snapshotSchedule"].as_str().unwrap_or("daily");
    let sched_text = match sched {
        "daily" => "Your files and settings, every night",
        "weekly" => "Your files and settings, every week",
        "monthly" => "Your files and settings, every month",
        _ => "Only when you take one",
    };
    children.push(
        row![
            container(tile(
                p,
                "Snapshots",
                &format!("{} kept", info["snapshotsDaily"].as_i64().unwrap_or(0)),
                sched_text,
                "info",
                None,
            ))
            .width(Length::Fill),
            container(tile(
                p,
                "Before updates",
                &format!("{} kept", info["snapshotsUpdate"].as_i64().unwrap_or(0)),
                "Taken right before each update",
                "info",
                None,
            ))
            .width(Length::Fill),
            container(tile(
                p,
                "Space used",
                &if info["snapshotsSize"].as_f64().unwrap_or(-1.0) >= 0.0 {
                    ui::bytes(info["snapshotsSize"].as_f64().unwrap_or(0.0))
                } else {
                    "Shared".into()
                },
                "Fewer are kept when space runs low",
                "ok",
                None,
            ))
            .width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for (i, s) in app.snapshots.iter().enumerate() {
        let mut actions: Vec<Element<'a, Message>> = Vec::new();
        if !s.folder.is_empty() {
            actions.push(ui::button(
                p,
                "Files…",
                ButtonKind::Ghost,
                Some(Message::RestoreFiles(s.folder.clone())),
            ));
        }
        if !s.id.is_empty() && !s.keep {
            actions.push(ui::button(
                p,
                "Delete",
                ButtonKind::Ghost,
                Some(Message::DeleteSnapshot(s.id.clone())),
            ));
        }
        let sub = if s.size >= 0.0 {
            format!("{} · {}", s.when, ui::bytes(s.size))
        } else {
            s.when.clone()
        };
        let sub = if s.keep {
            format!("{sub} · kept until the next update")
        } else {
            sub
        };
        let mut r = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        r = r.push(
            container(
                column![
                    ui::ui_text(
                        p,
                        s.label.clone(),
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::wrapping_text(p, sub, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        r = r.push(ui::ui_text(
            p,
            if s.kind == "update" {
                "Before update"
            } else {
                "Daily"
            },
            ui::TEXT_SM,
            Weight::Semibold,
            if s.kind == "update" {
                Tone::Accent
            } else {
                Tone::Muted
            },
        ));
        for el in actions {
            r = r.push(el);
        }
        body.push(r.into());
        if i + 1 < app.snapshots.len() {
            body.push(divider(p));
        }
    }
    if app.snapshots.is_empty() {
        body.push(ui::ui_text(
            p,
            "No snapshots yet. The first one is taken tonight.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut actions: Vec<Element<'a, Message>> = vec![ui::button(
        p,
        "Snapshot now",
        ButtonKind::Ghost,
        Some(Message::SnapshotNow),
    )];
    if app.snapshots.len() > 1 {
        actions.push(ui::button(
            p,
            "Clean up…",
            ButtonKind::Ghost,
            Some(Message::CleanUpSnapshots),
        ));
    }
    actions.push(ui::button(
        p,
        "Open in Files",
        ButtonKind::Ghost,
        Some(Message::OpenSnapshots),
    ));
    children.push(ui::titled_card(
        p,
        "Snapshots of your files",
        "Copy files or a folder back from a snapshot, exactly as they were. What is there now stays: the copy's name says the snapshot's date.",
        "neutral",
        None,
        actions,
        body,
    ));
    let mut auto_body: Vec<Element<'a, Message>> = vec![chips(
        p,
        vec![
            ("daily".into(), "Every day".into()),
            ("weekly".into(), "Every week".into()),
            ("monthly".into(), "Every month".into()),
            ("off".into(), "Off".into()),
        ],
        sched.to_string(),
        |id| match id.as_str() {
            "daily" => Message::SnapshotSchedule("daily"),
            "weekly" => Message::SnapshotSchedule("weekly"),
            "monthly" => Message::SnapshotSchedule("monthly"),
            _ => Message::SnapshotSchedule("off"),
        },
    )];
    auto_body.push(
        row![ui::button(
            p,
            "Open Asima Setup",
            ButtonKind::Secondary,
            Some(Message::OpenApp("asimaos-setup-asima --page maintenance")),
        )]
        .into(),
    );
    children.push(ui::titled_card(
        p,
        "Automatic snapshots",
        "A snapshot keeps your files and the computer's settings and accounts as they were. The newest 14 are kept.",
        "info",
        None,
        vec![],
        auto_body,
    ));
    children.push(ui::banner(
        p,
        "Snapshots are not a backup",
        "They live on the same disk, and a factory reset deletes them. Pika Backup keeps copies of your files on another drive or a server: get it in Asima Setup.",
        "warn",
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── System changes

fn changes_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "System changes",
        "Asima OS keeps the factory settings untouched: reset them all at once, or look at each file in /etc that was changed on this computer.",
    )];
    let behind = app.maint["settingsBehind"].as_str().unwrap_or("");
    if !behind.is_empty() {
        children.push(ui::banner(
            p,
            "Some settings come from an older Asima OS",
            format!(
                "This computer went from Asima OS {behind} straight to {}. If something doesn't work as it should, Reset settings brings every setting up to date; your files stay.",
                app.maint["version"].as_str().unwrap_or("")
            ),
            "warn",
        ));
    }
    let version = display_version_pub(app.maint["version"].as_str().unwrap_or(""));
    let mut reset_body: Vec<Element<'a, Message>> = vec![row![
        ui::button(
            p,
            "Reset settings…",
            ButtonKind::Secondary,
            Some(Message::ResetSettings),
        ),
        ui::button(
            p,
            "Open Asima OS Manager",
            ButtonKind::Ghost,
            Some(Message::OpenApp("asimaos-manager --page changes")),
        ),
    ]
    .spacing(8)
    .into()];
    reset_body.push(ui::ui_text(
        p,
        "Back to the defaults: system settings, your desktop, and the apps that come with Asima OS. Kept: your files and accounts, Wi-Fi, language, keyboard and time zone, and installed apps.",
        ui::TEXT_SM,
        Weight::Normal,
        Tone::Muted,
    ));
    children.push(ui::titled_card(
        p,
        "Reset settings",
        format!("When something doesn't work as it should, put the settings back to how Asima OS {version} comes. Nothing of yours is deleted."),
        "accent",
        None,
        vec![],
        reset_body,
    ));
    let new_defaults = app.changes.iter().filter(|c| c.new_default).count();
    if new_defaults > 0 {
        children.push(ui::banner(
            p,
            format!("An update changed the default of {new_defaults} file(s) you changed"),
            "Your version is kept. Compare it with the new default below; restoring a file takes the new default from the next start.",
            "warn",
        ));
    }
    if app.changes.is_empty() {
        children.push(ui::banner(
            p,
            "Everything is factory fresh",
            "No configuration file differs from what Asima OS ships.",
            "ok",
        ));
        return page(p, children);
    }
    let modified = app.changes.iter().filter(|c| c.kind == "modified").count();
    let added = app.changes.iter().filter(|c| c.kind == "added").count();
    let deleted = app.changes.iter().filter(|c| c.kind == "deleted").count();
    let mut list_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, c) in app.changes.iter().enumerate() {
        let kind_title = match c.kind.as_str() {
            "added" => "Added",
            "deleted" => "Removed",
            _ => "Changed",
        };
        let kind_tone = match c.kind.as_str() {
            "added" => "ok",
            "deleted" => "error",
            _ => "info",
        };
        let mut row_el = row![]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        row_el = row_el.push(
            container(
                text(c.path.clone())
                    .size(ui::TEXT_SM)
                    .font(ui::mono())
                    .color(p.text()),
            )
            .width(Length::Fill),
        );
        if c.new_default {
            row_el = row_el.push(ui::pill(p, "New default", "warn"));
        }
        row_el = row_el.push(ui::pill(p, kind_title, kind_tone));
        let btn = iced::widget::button(row_el)
            .width(Length::Fill)
            .padding(iced::Padding::from([8.0, 10.0]))
            .style(move |_theme, status| {
                let hovered = matches!(
                    status,
                    iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
                );
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(if hovered {
                        p.surface_hover()
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: p.text(),
                    border: iced::Border {
                        radius: ui::RADIUS_M.into(),
                        ..iced::Border::default()
                    },
                    ..iced::widget::button::Style::default()
                }
            })
            .on_press(Message::SelectChange(c.path.clone()));
        list_body.push(btn.into());
        if i + 1 < app.changes.len() {
            list_body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        format!("{} file(s)", app.changes.len()),
        format!("{modified} changed · {added} added · {deleted} removed"),
        "neutral",
        None,
        vec![],
        list_body,
    ));
    let selected = app
        .pwd_inputs
        .get("change-selected")
        .cloned()
        .unwrap_or_else(|| {
            app.changes
                .first()
                .map(|c| c.path.clone())
                .unwrap_or_default()
        });
    if let Some(c) = app.changes.iter().find(|c| c.path == selected) {
        children.push(change_detail(app, p, c));
    }
    page(p, children)
}

fn change_detail<'a>(app: &App, p: Palette, c: &ChangeRow) -> Element<'a, Message> {
    let name = c.path.rsplit('/').next().unwrap_or(&c.path).to_string();
    let sub = format!(
        "{}  ·  {}",
        match c.kind.as_str() {
            "added" => "Added",
            "deleted" => "Removed",
            _ => "Changed",
        },
        c.path
    );
    let tone = match c.kind.as_str() {
        "added" => "ok",
        "deleted" => "error",
        _ => "info",
    };
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if c.secret {
        body.push(ui::banner(
            p,
            "Contains secrets",
            "This file holds passwords (for example a Wi-Fi key), so its contents aren't shown.",
            "info",
        ));
    } else if !c.diff.is_empty() {
        let mut lines: Vec<Element<'a, Message>> = Vec::new();
        for line in c.diff.lines().take(60) {
            let color = if line.starts_with('+') && !line.starts_with("+++") {
                Tone::Ok
            } else if line.starts_with('-') && !line.starts_with("---") {
                Tone::Error
            } else {
                Tone::Muted
            };
            lines.push(ui::ui_text(
                p,
                line.to_string(),
                ui::TEXT_XS,
                Weight::Normal,
                color,
            ));
        }
        body.push(ui::card(p, column(lines).spacing(2).width(Length::Fill)));
    } else {
        body.push(ui::ui_text(
            p,
            "Its difference isn't shown here.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let _ = app;
    ui::titled_card(
        p,
        &name,
        &sub,
        tone,
        None,
        vec![ui::button(
            p,
            "Restore factory version",
            ButtonKind::Secondary,
            Some(Message::RevertChange(c.path.clone())),
        )],
        body,
    )
}

// ─────────────────────────────────────────────────────────────── Power & Battery

fn power_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let b = &app.battery;
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Power & Battery",
        "Battery health and how your device saves power.",
    )];
    if !b.present {
        children.push(ui::banner(
            p,
            "No battery",
            "This computer runs from the wall. Power modes are below.",
            "info",
        ));
    } else {
        let status = if b.status == "Charging" {
            "Charging"
        } else if b.status == "Full" {
            "Full"
        } else {
            "On battery"
        };
        let facts = row![
            container(fact_row(
                p,
                "Time",
                if b.time_text.is_empty() {
                    "–"
                } else {
                    &b.time_text
                }
            ))
            .width(Length::FillPortion(1)),
            container(fact_row(
                p,
                "Power draw",
                &if b.power_w > 0.0 {
                    format!("{:.1} W", b.power_w)
                } else {
                    "–".into()
                }
            ))
            .width(Length::FillPortion(1)),
            container(fact_row(
                p,
                "Health",
                &if b.health > 0 {
                    format!("{} %", b.health)
                } else {
                    "–".into()
                }
            ))
            .width(Length::FillPortion(1)),
            container(fact_row(
                p,
                "Charge cycles",
                &if b.cycles > 0.0 {
                    format!("{}", b.cycles as i64)
                } else {
                    "–".into()
                }
            ))
            .width(Length::FillPortion(1)),
        ]
        .spacing(20)
        .width(Length::Fill);
        children.push(ui::card(
            p,
            row![
                ring(
                    p,
                    b.percent as f32 / 100.0,
                    format!("{}%", b.percent),
                    status.into(),
                    if b.percent < 15 {
                        "error"
                    } else if b.percent < 30 {
                        "warn"
                    } else {
                        "ok"
                    },
                ),
                column![
                    facts,
                    ui::ui_text(
                        p,
                        format!(
                            "Holds {:.1} Wh of its original {:.0} Wh.",
                            b.full_wh, b.design_wh
                        ),
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted,
                    ),
                ]
                .spacing(8)
                .width(Length::Fill),
            ]
            .spacing(24)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ));
        children.push(ui::titled_card(
            p,
            "Battery care",
            "Batteries last longer when they don't sit at 100 %. Where this laptop can stop charging early, the desktop sets it, in the power settings.",
            "info",
            None,
            vec![ui::button(
                p,
                "Open",
                ButtonKind::Secondary,
                Some(Message::OpenSettings("kcm_powerdevilprofilesconfig")),
            )],
            vec![],
        ));
        let hist = &app.demo_battery_history;
        let mut hist_body: Vec<Element<'a, Message>> = Vec::new();
        if hist.len() > 1 {
            let last = hist.last().unwrap().1;
            let first = hist.first().unwrap().1;
            hist_body.push(ui::ui_text(
                p,
                format!(
                    "It holds {:.1} % of what it held new, {:.1} points less than before.",
                    last,
                    (first - last).max(0.0)
                ),
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
        } else {
            hist_body.push(ui::ui_text(
                p,
                "Asima OS notes the battery's health once a day; the line starts after a few days.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
        }
        children.push(ui::titled_card(
            p,
            "Health over the months",
            "",
            "info",
            None,
            vec![ui::button(
                p,
                "Charge history",
                ButtonKind::Ghost,
                Some(Message::OpenApp("kinfocenter kcm_energyinfo")),
            )],
            hist_body,
        ));
    }
    let profile_idx = match app.power.profile.as_str() {
        "power-saver" => 0,
        "performance" => 2,
        _ => 1,
    };
    let tabs = chips(
        p,
        vec![
            ("power-saver".into(), "Power saver".into()),
            ("balanced".into(), "Balanced".into()),
            ("performance".into(), "Performance".into()),
        ],
        app.power.profile.clone(),
        |v| {
            Message::PowerProfile(match v.as_str() {
                "power-saver" => "power-saver",
                "performance" => "performance",
                _ => "balanced",
            })
        },
    );
    let _ = profile_idx;
    children.push(ui::titled_card(
        p,
        "Power mode",
        "",
        "neutral",
        None,
        if app.power.available {
            vec![]
        } else {
            vec![ui::pill(p, "Not available", "neutral")]
        },
        vec![tabs],
    ));
    let mut wake_body: Vec<Element<'a, Message>> = Vec::new();
    for w in &app.power.wake {
        wake_body.push(ui::list_row(
            p,
            w.title.clone(),
            "",
            w.detail.clone(),
            "neutral",
        ));
    }
    if wake_body.is_empty() {
        wake_body.push(ui::ui_text(
            p,
            "Nothing recorded yet.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    children.push(ui::titled_card(
        p,
        "What woke your device",
        "Helps find why the battery drains while asleep",
        "info",
        None,
        vec![],
        wake_body,
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Display

fn display_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let d = &app.display;
    let subtitle = if d.kbd_available {
        "Every screen's brightness, the screen settings one click away, and the keyboard light."
    } else {
        "Every screen's brightness, and the screen settings one click away."
    };
    let mut children: Vec<Element<'a, Message>> = vec![header(p, "Display", subtitle)];
    let screen_card = ui::titled_card(
        p,
        "Screen",
        "The desktop keeps these; Asima OS Manager opens the right page.",
        "info",
        None,
        vec![],
        vec![
            row![
                container(ui::ui_text(
                    p,
                    "Resolution, scaling and monitors".to_string(),
                    ui::TEXT_MD,
                    Weight::Medium,
                    Tone::Normal
                ))
                .width(Length::Fill),
                ui::button(
                    p,
                    "Open",
                    ButtonKind::Ghost,
                    Some(Message::OpenSettings("kcm_kscreen"))
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
            row![
                container(ui::ui_text(
                    p,
                    "Night light".to_string(),
                    ui::TEXT_MD,
                    Weight::Medium,
                    Tone::Normal
                ))
                .width(Length::Fill),
                ui::button(
                    p,
                    "Open",
                    ButtonKind::Ghost,
                    Some(Message::OpenSettings("kcm_nightlight"))
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        ],
    );
    if d.kbd_available {
        let kbd_card = ui::titled_card(
            p,
            "Keyboard light",
            &if d.kbd_level > 0 {
                format!("Level {} of {}", d.kbd_level, d.kbd_max)
            } else {
                "Off".to_string()
            },
            "info",
            None,
            vec![],
            vec![row![
                ui::ui_text(p, "Off", ui::TEXT_SM, Weight::Normal, Tone::Muted),
                container(styled_slider(
                    p,
                    0.0..=(d.kbd_max.max(1) as f32),
                    d.kbd_level as f32,
                    1.0,
                    |v| Message::KbdLight(v.round() as i32),
                ))
                .width(Length::Fill),
                ui::ui_text(p, "Bright", ui::TEXT_SM, Weight::Normal, Tone::Muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into()],
        );
        children.push(
            row![
                container(screen_card).width(Length::Fill),
                container(kbd_card).width(Length::Fill),
            ]
            .spacing(20)
            .width(Length::Fill)
            .into(),
        );
    } else {
        children.push(screen_card);
    }
    let mut bright_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, m) in d.monitors.iter().enumerate() {
        let sub = format!("{} %", (100 * m.brightness / m.max.max(1)));
        let mut r = row![]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        r = r.push(
            container(
                column![
                    ui::ui_text(
                        p,
                        if m.internal {
                            "Built-in screen".to_string()
                        } else if m.label.is_empty() {
                            "Monitor".into()
                        } else {
                            m.label.clone()
                        },
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::ui_text(p, sub, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        r = r.push(
            container(styled_slider(
                p,
                0.0..=(m.max.max(1) as f32),
                m.brightness as f32,
                1.0,
                {
                    let name = m.name.clone();
                    move |v| Message::MonitorBrightness(name.clone(), v.round() as i32)
                },
            ))
            .width(Length::Fixed(260.0)),
        );
        bright_body.push(r.into());
        if i + 1 < d.monitors.len() {
            bright_body.push(divider(p));
        }
    }
    let sub = if d.searching {
        "Looking for external monitors…".to_string()
    } else if d.monitors.iter().any(|m| !m.internal) {
        "External monitors change over the cable (DDC/CI).".into()
    } else {
        "External monitors that allow it (DDC/CI, on in most monitors' own menus) appear here once connected.".into()
    };
    if d.monitors.is_empty() && !d.searching {
        bright_body.push(ui::ui_text(
            p,
            "No screen here has a brightness this app can change.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    children.push(ui::titled_card(
        p,
        "Brightness",
        &sub,
        "info",
        None,
        vec![],
        bright_body,
    ));
    if d.rgb_lights > 0 {
        children.push(banner_with(
            p,
            "info",
            "RGB lighting is set up in Asima Setup",
            "OpenRGB looks after the colour of the lights on this device and its controllers.",
            vec![ui::button(
                p,
                "Open Asima Setup",
                ButtonKind::Secondary,
                Some(Message::OpenApp("asimaos-setup-asima --page maintenance")),
            )],
        ));
    }
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Hardware

fn hardware_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let d = &app.device;
    let mut children: Vec<Element<'a, Message>> = vec![header_actions(
        p,
        "Hardware",
        "What's inside, and how warm it is right now.",
        vec![ui::button(
            p,
            "Copy system report",
            ButtonKind::Secondary,
            Some(Message::CopyReport),
        )],
    )];
    let gpus = d
        .gpus
        .iter()
        .map(|g| g.name.clone())
        .collect::<Vec<_>>()
        .join(" + ");
    let drivers = d
        .gpus
        .iter()
        .map(|g| g.driver.clone())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let entries: Vec<(String, String, String, String)> = vec![
        (
            "Processor".into(),
            d.cpu.clone(),
            format!("{} cores · {} threads", d.cores, d.threads),
            "info".into(),
        ),
        ("Graphics".into(), gpus, drivers, "info".into()),
        (
            "Memory".into(),
            if d.memory > 0.0 {
                format!("{} GB", (d.memory / 1_073_741_824.0).round() as i64)
            } else {
                "–".into()
            },
            String::new(),
            "info".into(),
        ),
        (
            "Storage".into(),
            if d.storage.is_empty() {
                "–".into()
            } else {
                d.storage.clone()
            },
            String::new(),
            "info".into(),
        ),
        (
            "Screen".into(),
            if d.screen.is_empty() {
                "–".into()
            } else {
                d.screen.clone()
            },
            String::new(),
            "info".into(),
        ),
        (
            "Wireless".into(),
            if d.wireless.is_empty() {
                "–".into()
            } else {
                d.wireless.clone()
            },
            String::new(),
            "info".into(),
        ),
        (
            "Model".into(),
            d.model.clone(),
            d.type_label.clone(),
            "info".into(),
        ),
        (
            "Firmware".into(),
            if d.bios.is_empty() {
                "–".into()
            } else {
                d.bios.clone()
            },
            String::new(),
            "info".into(),
        ),
        (
            "System".into(),
            d.os.clone(),
            d.kernel.clone(),
            "info".into(),
        ),
    ];
    let mut cards = Vec::new();
    for (label, value, caption, tone) in entries {
        if value == "–" {
            continue;
        }
        cards.push(tile(p, &label, &value, &caption, "info", None));
        let _ = tone;
    }
    let mut it = cards.into_iter();
    while let Some(first) = it.next() {
        let second = it.next();
        let third = it.next();
        let mut r = row![].spacing(16).width(Length::Fill);
        r = r.push(container(first).width(Length::Fill));
        if let Some(s) = second {
            r = r.push(container(s).width(Length::Fill));
        }
        if let Some(t) = third {
            r = r.push(container(t).width(Length::Fill));
        }
        children.push(r.into());
    }
    children.push(banner_with(
        p,
        "info",
        "Live temperatures and use",
        "Mission Center shows the processor, memory, disks, network and graphics live, with their temperatures: get it in Asima Setup.",
        vec![ui::button(
            p,
            "Open Asima Setup",
            ButtonKind::Secondary,
            Some(Message::OpenApp("asimaos-setup-asima --page maintenance")),
        )],
    ));
    if app.demo_fan_installed {
        children.push(ui::titled_card(
            p,
            "Fan curves and water coolers",
            if app.demo_fan_running {
                "CoolerControl runs: set how fast each fan spins at each temperature, and your water cooler's pump and lights."
            } else {
                "CoolerControl sets how fast each fan spins at each temperature, and water coolers' pumps and lights. It runs in the background once switched on."
            },
            if app.demo_fan_running { "ok" } else { "info" },
            None,
            vec![ui::button(
                p,
                if app.demo_fan_running {
                    "Open CoolerControl"
                } else {
                    "Switch on"
                },
                ButtonKind::Secondary,
                Some(if app.demo_fan_running {
                    Message::OpenFanControl
                } else {
                    Message::StartFanControl
                }),
            )],
            vec![],
        ));
    }
    // GPU card
    let pt = &app.passthrough;
    let mut gpu_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, g) in pt.gpus.iter().enumerate() {
        let sub = if g.screen {
            "Shows your screen: stays with Asima OS".to_string()
        } else if g.ready {
            "Ready for virtual machines".into()
        } else if g.kept {
            if pt.iommu {
                "Kept for virtual machines from the next start".into()
            } else {
                "Restart to switch the IOMMU on and keep it".into()
            }
        } else if !g.shared.is_empty() {
            format!(
                "Shares its IOMMU group with {}: passthrough may not work",
                g.shared.join(", ")
            )
        } else {
            format!(
                "Used by Asima OS ({})",
                if g.driver.is_empty() {
                    "no driver"
                } else {
                    &g.driver
                }
            )
        };
        let mut right: Vec<Element<'a, Message>> = Vec::new();
        if g.ready || g.kept {
            right.push(ui::pill(
                p,
                if g.ready { "Ready" } else { "After a restart" },
                if g.ready { "ok" } else { "info" },
            ));
        }
        if !g.screen && !g.kept {
            right.push(ui::button(
                p,
                "Keep for virtual machines",
                ButtonKind::Ghost,
                if pt.kept.is_empty() {
                    Some(Message::KeepGpu(g.address.clone()))
                } else {
                    None
                },
            ));
        }
        if g.kept {
            right.push(ui::button(
                p,
                "Give back",
                ButtonKind::Ghost,
                Some(Message::ReleaseGpu(g.address.clone(), g.slot.clone())),
            ));
        }
        let mut r = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        r = r.push(
            container(
                column![
                    ui::ui_text(p, g.name.clone(), ui::TEXT_MD, Weight::Medium, Tone::Normal),
                    ui::wrapping_text(p, sub, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        for el in right {
            r = r.push(el);
        }
        gpu_body.push(r.into());
        if i + 1 < pt.gpus.len() {
            gpu_body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "A graphics card for virtual machines",
        if pt.gpus.iter().any(|g| !g.screen) {
            "Games and 3D programs in a virtual machine need a real graphics card. The card that shows your screen always stays with Asima OS."
        } else {
            "This needs a second graphics card: the one that shows your screen always stays with Asima OS."
        },
        "info",
        None,
        vec![],
        gpu_body,
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Disk use

fn storage_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Disk use",
        "How much your containers, virtual machines and Nix programs take, with a limit for each so none of them can fill the disk.",
    )];
    let st = &app.host_storage;
    let available = st["available"].as_bool();
    if available == Some(false) {
        children.push(ui::banner(
            p,
            "Disk use isn't available",
            "It comes from Asima OS Manager's service, which isn't available on this computer.",
            "info",
        ));
    } else if available == Some(true) && !st["counted"].as_bool().unwrap_or(false) {
        children.push(ui::banner(
            p,
            "Disk use isn't counted yet",
            "Setting a first limit switches counting on; from then on, what each area writes is counted.",
            "info",
        ));
    }
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let areas = st["areas"].as_array().cloned().unwrap_or_default();
    for (i, a) in areas.iter().enumerate() {
        let id = a["id"].as_str().unwrap_or("");
        let kind = id.split(':').next().unwrap_or("");
        let person = a["person"].as_str().unwrap_or("");
        let heading = if !person.is_empty() {
            if kind == "vm" {
                "Your virtual machines"
            } else {
                "Your containers"
            }
        } else if kind == "vm" {
            "The system's virtual machines"
        } else if kind == "nix" {
            "Nix programs (everyone's)"
        } else {
            "The system's containers"
        };
        let separate = a["separate"].as_bool().unwrap_or(true);
        let where_text = if !person.is_empty() {
            if kind == "vm" {
                "Their disks, in ~/.local/share/libvirt/images"
            } else {
                "Distrobox and Podman, in ~/.local/share/containers"
            }
        } else if kind == "vm" {
            "Virtual Machine Manager's, in /var/lib/libvirt"
        } else if kind == "nix" {
            "In /nix"
        } else {
            "Podman's for the whole system, in /var/lib/containers"
        };
        let used = a["used"].as_f64();
        let limit = a["limit"].as_f64();
        let value = if !separate {
            String::new()
        } else if let Some(u) = used {
            if let Some(l) = limit {
                format!("{} of {}", ui::bytes(u), ui::bytes(l))
            } else {
                ui::bytes(u)
            }
        } else {
            "Not counted".into()
        };
        let sub = if separate {
            where_text.to_string()
        } else {
            "Made before Asima OS kept it apart, so it is counted with your home folder and can't have a limit of its own.".into()
        };
        let mut r = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        r = r.push(
            container(
                column![
                    ui::ui_text(
                        p,
                        heading.to_string(),
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::wrapping_text(p, sub, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        if !value.is_empty() {
            r = r.push(ui::ui_text(
                p,
                value,
                ui::TEXT_SM,
                Weight::Semibold,
                Tone::Muted,
            ));
        }
        if separate {
            r = r.push(ui::button(
                p,
                if limit.is_some() {
                    "Change limit"
                } else {
                    "Set limit"
                },
                ButtonKind::Secondary,
                Some(Message::SetStorageLimit(
                    id.to_string(),
                    if limit.is_some() { 0.0 } else { 50.0 },
                )),
            ));
        }
        body.push(r.into());
        if let (Some(u), Some(l)) = (used, limit) {
            if l > 0.0 {
                body.push(ui::progress(
                    p,
                    (u / l).min(1.0) as f32,
                    if u / l > 0.9 { "warn" } else { "accent" },
                ));
            }
        }
        if i + 1 < areas.len() {
            body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "Areas",
        "",
        "neutral",
        None,
        vec![],
        body,
    ));
    children.push(ui::banner(
        p,
        "When an area reaches its limit",
        "Programs writing there are told the disk is full (“disk quota exceeded”), while the rest of the computer carries on. Remove containers, images or old Nix generations, or raise the limit.",
        "info",
    ));
    children.push(ui::titled_card(
        p,
        "Free up space",
        "Removes container images no container uses any more. Your containers and your virtual machines' disks are not touched; apps' leftovers are in Asima App Center.",
        "info",
        None,
        vec![ui::button(
            p,
            "Free up space",
            ButtonKind::Secondary,
            Some(Message::FreeUpHost),
        )],
        vec![],
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Security

fn security_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let sec = app.maint_value("security");
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Security",
        "How Asima OS protects your computer and your data, and where you set it up.",
    )];
    if !sec["managed"].as_bool().unwrap_or(false) && !app.demo {
        children.push(ui::banner(
            p,
            "Showing what this computer reports",
            "Changes here need the Asima OS Manager service (asimaos-maintained), which isn't available on this computer.",
            "info",
        ));
    }
    let pending = sec["keysPending"].as_array().cloned().unwrap_or_default();
    if !pending.is_empty() {
        let words = pending
            .iter()
            .filter_map(|v| v.as_str())
            .map(key_word)
            .collect::<Vec<_>>()
            .join(", ");
        children.push(banner_with(
            p,
            "accent",
            "Waiting for the next start",
            &format!("These are made when the computer starts again, before anything else runs: {words}. Until then the disk opens as before."),
            vec![
                ui::button(p, "Restart now", ButtonKind::Secondary, Some(Message::RestartNow)),
                ui::button(p, "Cancel them", ButtonKind::Ghost, Some(Message::CancelKeyChanges)),
            ],
        ));
    }
    if let Some(result) = sec.get("keysResult").filter(|v| v.is_object()) {
        let done = result["done"].as_array().cloned().unwrap_or_default();
        let failed = result["failed"].as_array().cloned().unwrap_or_default();
        if !done.is_empty() || !failed.is_empty() {
            let mut text_parts = Vec::new();
            if !done.is_empty() {
                let words = done
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(key_word)
                    .collect::<Vec<_>>()
                    .join(", ");
                text_parts.push(format!("Made at this start: {words}."));
            }
            for f in &failed {
                let kind = f["kind"].as_str().unwrap_or("");
                let msg = f["message"].as_str().unwrap_or("");
                text_parts.push(format!("{}: {msg}", key_word(kind)));
            }
            children.push(banner_with(
                p,
                if failed.is_empty() { "ok" } else { "warn" },
                if failed.is_empty() {
                    "The disk's keys are changed"
                } else {
                    "Not every change to the disk's keys could be made"
                },
                &text_parts.join(" "),
                vec![ui::button(
                    p,
                    "OK",
                    ButtonKind::Ghost,
                    Some(Message::KeysResultSeen),
                )],
            ));
        }
    }
    // Secure Boot
    let sb_on = sec["secureBoot"].as_str() == Some("on");
    let unsupported = sec["secureBoot"].as_str() == Some("unsupported");
    let key_pending = sec["keyPending"].as_bool().unwrap_or(false);
    let key_approved = sec["keyApproved"].as_bool().unwrap_or(false);
    let sb_sub = if sb_on {
        "Only boot files signed with the Asima OS key can start this computer.".to_string()
    } else if unsupported {
        "This computer isn't started in UEFI mode, so Secure Boot isn't available.".into()
    } else if key_pending {
        "The Asima OS key is waiting for your approval at the next start.".into()
    } else if key_approved {
        "The Asima OS key is approved. Switch Secure Boot on in the firmware settings to finish."
            .into()
    } else {
        "Off: any boot file can start this computer. Approve the Asima OS key once, then switch Secure Boot on.".into()
    };
    let mut sb_body: Vec<Element<'a, Message>> = Vec::new();
    if !sb_on && !key_approved && !key_pending && !unsupported {
        sb_body.push(
            row![
                ui::button(p, "Set up Secure Boot", ButtonKind::Primary, Some(Message::ApproveKey)),
                ui::wrapping_text(
                    p,
                    "Takes one restart. Nothing changes until you confirm on the screen that appears.",
                    ui::TEXT_SM,
                    Weight::Normal,
                    Tone::Muted,
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into(),
        );
    }
    if key_pending {
        let code = sec["pendingCode"].as_str().unwrap_or("");
        sb_body.push(ui::card(
            p,
            column![
                ui::ui_text(
                    p,
                    "YOUR ONE-TIME CODE",
                    ui::TEXT_XS,
                    Weight::Semibold,
                    Tone::Accent
                ),
                ui::ui_text(
                    p,
                    code.to_string(),
                    ui::TEXT_3XL,
                    Weight::Bold,
                    Tone::Normal
                ),
                ui::ui_text(p, "Write it down", ui::TEXT_XS, Weight::Normal, Tone::Muted),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        ));
        let steps = [
            "Restart the computer.",
            "A blue screen, “Perform MOK management”, appears. Choose Enroll MOK, then Continue, then Yes.",
            "Type the code above and press Enter. It's digits only, so any keyboard works.",
            "Choose Reboot. Then switch Secure Boot on in the firmware settings; Asima OS Manager can take you there.",
        ];
        for (i, s) in steps.iter().enumerate() {
            sb_body.push(ui::ui_text(
                p,
                format!("{}.  {s}", i + 1),
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Normal,
            ));
        }
        sb_body.push(
            row![
                ui::button(
                    p,
                    "Restart now",
                    ButtonKind::Primary,
                    Some(Message::RestartNow)
                ),
                ui::button(
                    p,
                    "Cancel",
                    ButtonKind::Ghost,
                    Some(Message::CancelKeyApproval)
                ),
            ]
            .spacing(8)
            .into(),
        );
    }
    if !sb_on && key_approved && !key_pending {
        sb_body.push(
            row![ui::button(
                p,
                "Restart to firmware settings",
                ButtonKind::Primary,
                Some(Message::RestartFirmware),
            )]
            .into(),
        );
    }
    if !unsupported {
        sb_body.push(ui::wrapping_text(
            p,
            "The Asima OS key also stays on the boot partition (EFI/BOOT/asimaos.der). If Secure Boot ever refuses to start Asima OS, approve it from the blue MOK screen with “Enroll key from disk”.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Subtle,
        ));
    }
    children.push(ui::titled_card(
        p,
        "Secure Boot",
        &sb_sub,
        if sb_on {
            "ok"
        } else if key_pending {
            "accent"
        } else {
            "warn"
        },
        None,
        vec![ui::pill(
            p,
            if sb_on {
                "On"
            } else if key_pending {
                "Waiting for restart"
            } else {
                "Off"
            },
            if sb_on {
                "ok"
            } else if key_pending {
                "info"
            } else {
                "warn"
            },
        )],
        sb_body,
    ));
    // Own keys
    let own = &sec["ownKeys"];
    if !unsupported && sec["managed"].as_bool() != Some(false) {
        let own_flag = own["own"].as_bool().unwrap_or(false);
        let prepared = own["prepared"].as_bool().unwrap_or(false);
        let setup_mode = own["setupMode"].as_bool().unwrap_or(false);
        let mut own_body: Vec<Element<'a, Message>> = Vec::new();
        if !own_flag && !prepared {
            own_body.push(ui::button(
                p,
                "Use own keys…",
                ButtonKind::Secondary,
                Some(Message::PrepareOwnKeys),
            ));
        }
        if !own_flag && prepared && !setup_mode {
            own_body.push(ui::wrapping_text(
                p,
                "1. Restart into the firmware settings. 2. Under Security or Boot, choose “Reset to Setup Mode” or “Clear Secure Boot keys”. 3. Save and exit; come back here to write the keys.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
            own_body.push(ui::button(
                p,
                "Restart to firmware settings",
                ButtonKind::Primary,
                Some(Message::RestartFirmware),
            ));
        }
        if !own_flag && prepared && setup_mode {
            own_body.push(ui::wrapping_text(
                p,
                "The firmware is ready. These certificates were in it; untick old ones you no longer want (keep Microsoft's).",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
            for cert in own["certificates"].as_array().into_iter().flatten() {
                let id = cert["id"].as_str().unwrap_or("").to_string();
                let name = cert["name"].as_str().unwrap_or("");
                let list = cert["list"].as_str().unwrap_or("db");
                let sub = if list == "KEK" {
                    "May change the firmware's lists (KEK)".to_string()
                } else {
                    "Programs signed with it may start (db)".into()
                };
                let kept = !app.own_dropped.get(&id).copied().unwrap_or(false);
                own_body.push(toggle_row(
                    p,
                    name,
                    &sub,
                    kept,
                    Message::ToggleOwnDrop(id, !kept),
                ));
            }
            own_body.push(ui::button(
                p,
                "Write the keys",
                ButtonKind::Primary,
                Some(Message::EnrollOwnKeys),
            ));
        }
        children.push(ui::titled_card(
            p,
            "Own Secure Boot keys",
            if own_flag {
                "This computer has keys of its own in the firmware, with the Asima OS key and the certificates of Microsoft and the computer's maker."
            } else {
                "For those who want it: this computer gets keys of its own in the firmware, which trust the Asima OS key directly. Microsoft's and the maker's certificates stay, so Windows and graphics cards still start. It also clears old keys out of the firmware."
            },
            if own_flag { "ok" } else { "info" },
            None,
            vec![],
            own_body,
        ));
    }
    // Other approved keys
    let other = sec["otherKeys"].as_array().cloned().unwrap_or_default();
    let retire_pending = sec["retirePending"].as_bool().unwrap_or(false);
    if !other.is_empty() || retire_pending {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        if retire_pending {
            let code = sec["retireCode"].as_str().unwrap_or("");
            body.push(ui::ui_text(
                p,
                format!("Your one-time code: {code}"),
                ui::TEXT_LG,
                Weight::Bold,
                Tone::Normal,
            ));
            body.push(ui::wrapping_text(
                p,
                "1. Restart the computer. 2. On the blue screen, choose Delete MOK, then Continue, then Yes, and type the code. 3. Then choose Enroll MOKX, then Continue, then Yes, and type the same code. 4. Choose Reboot.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
            body.push(
                row![
                    ui::button(
                        p,
                        "Restart now",
                        ButtonKind::Primary,
                        Some(Message::RestartNow)
                    ),
                    ui::button(
                        p,
                        "Cancel",
                        ButtonKind::Ghost,
                        Some(Message::CancelRetireKeys)
                    ),
                ]
                .spacing(8)
                .into(),
            );
        } else {
            for k in &other {
                let id = k["id"].as_str().unwrap_or("").to_string();
                let builtin = k["builtin"].as_bool().unwrap_or(false);
                let count = k["count"].as_i64().unwrap_or(1);
                let sub = if builtin {
                    format!(
                        "Made {} · built into the start-up program (shim): it can't be removed",
                        k["since"].as_str().unwrap_or("")
                    )
                } else if count > 1 {
                    format!(
                        "Made {} · approved {count} times",
                        k["since"].as_str().unwrap_or("")
                    )
                } else {
                    format!("Made {}", k["since"].as_str().unwrap_or(""))
                };
                if builtin {
                    body.push(ui::list_row(
                        p,
                        k["name"].as_str().unwrap_or("").to_string(),
                        sub,
                        "",
                        "neutral",
                    ));
                } else {
                    let chosen = app.retire_chosen.get(&id).copied().unwrap_or(false);
                    body.push(toggle_row(
                        p,
                        k["name"].as_str().unwrap_or(""),
                        &sub,
                        chosen,
                        Message::ToggleRetire(id, !chosen),
                    ));
                }
            }
            let any = app.retire_chosen.values().any(|v| *v);
            body.push(ui::button(
                p,
                "Retire the chosen keys…",
                ButtonKind::Secondary,
                if any {
                    Some(Message::RetireChosen)
                } else {
                    None
                },
            ));
        }
        children.push(ui::titled_card(
            p,
            "Other approved keys",
            "Keys this computer trusts besides this version's Asima OS key: those of earlier builds, or of another system on this computer. Retire the ones you no longer use: they are removed and blocked, so nothing signed with them can start again.",
            "info",
            None,
            vec![],
            body,
        ));
    }
    // Disk encryption + TPM + recovery key + protection
    let encrypted = sec["encrypted"].as_bool().unwrap_or(false);
    let mut enc_body: Vec<Element<'a, Message>> = Vec::new();
    if encrypted {
        enc_body.push(ui::button(
            p,
            "Change passphrase",
            ButtonKind::Secondary,
            Some(Message::ChangePassphrase),
        ));
    }
    children.push(ui::titled_card(
        p,
        "Disk encryption",
        if encrypted {
            "LUKS2 with Argon2id. Everything except the boot partition is encrypted."
        } else {
            "This disk was installed without encryption. Adding it later means installing Asima OS again."
        },
        if encrypted { "ok" } else { "warn" },
        None,
        vec![ui::pill(
            p,
            if encrypted { "On" } else { "Off" },
            if encrypted { "ok" } else { "warn" },
        )],
        enc_body,
    ));
    if encrypted {
        let tpm = sec["tpm"].as_bool().unwrap_or(false);
        let tpm_enrolled = sec["tpmEnrolled"].as_bool().unwrap_or(false);
        let tpm_pin = sec["tpmPin"].as_bool().unwrap_or(false);
        let tpm_sub = if !tpm {
            "This computer has no TPM 2.0 chip, so the disk asks for your passphrase at every start.".to_string()
        } else if tpm_pin {
            "The security chip (TPM 2.0) opens the disk when you type your PIN at the start, and only while Secure Boot and a signed Asima OS are intact. Otherwise it asks for your passphrase.".into()
        } else if tpm_enrolled {
            "The security chip (TPM 2.0) unlocks the disk only while Secure Boot and a signed Asima OS are intact. Otherwise it asks for your passphrase.".into()
        } else {
            "Let this computer's security chip (TPM 2.0) unlock the disk at startup, so you don't type the passphrase every time. If you prefer, it can ask for a short PIN instead.".into()
        };
        let mut tpm_body: Vec<Element<'a, Message>> = Vec::new();
        if tpm {
            if !tpm_enrolled {
                tpm_body.push(ui::button(
                    p,
                    "Set up automatic unlock",
                    ButtonKind::Primary,
                    Some(Message::EnrollTpm),
                ));
                tpm_body.push(ui::button(
                    p,
                    "Use a PIN instead",
                    ButtonKind::Ghost,
                    Some(Message::EnrollTpmPin),
                ));
            }
            if tpm_pin {
                tpm_body.push(ui::button(
                    p,
                    "Change the PIN",
                    ButtonKind::Ghost,
                    Some(Message::EnrollTpmPin),
                ));
            }
            if tpm_enrolled && !tpm_pin {
                tpm_body.push(ui::button(
                    p,
                    "Ask for a PIN",
                    ButtonKind::Ghost,
                    Some(Message::EnrollTpmPin),
                ));
            }
            if tpm_enrolled {
                tpm_body.push(ui::button(
                    p,
                    "Turn off",
                    ButtonKind::Ghost,
                    Some(Message::RemoveTpm),
                ));
            }
        }
        let tier = sec["tpmTier"].as_str().unwrap_or("");
        if tpm_enrolled {
            let text = match tier {
                "4+7+11" => "It checks Secure Boot, the start-up programs and that the computer is still starting (PCR 4, 7 and 11): the strongest this chip offers.",
                "4+7" => "It checks Secure Boot and the start-up programs (PCR 4 and 7). This computer doesn't measure the start-up phase (PCR 11).",
                _ => "It checks Secure Boot and that the computer is still starting (PCR 7 and 11). This computer's start-up programs can't be predicted (PCR 4).",
            };
            tpm_body.push(ui::wrapping_text(
                p,
                text,
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
        }
        children.push(ui::titled_card(
            p,
            "Automatic unlock",
            &tpm_sub,
            if tpm_enrolled { "ok" } else { "info" },
            None,
            vec![ui::pill(
                p,
                if !tpm {
                    "No TPM"
                } else if tpm_pin {
                    "On, with a PIN"
                } else if tpm_enrolled {
                    "On"
                } else if sec["tpmKnown"].as_bool().unwrap_or(false) {
                    "Off"
                } else {
                    "Available"
                },
                if tpm_enrolled { "ok" } else { "neutral" },
            )],
            tpm_body,
        ));
    }
    // Recovery key
    if encrypted {
        let mut rec_body: Vec<Element<'a, Message>> = Vec::new();
        if !app.demo_new_key.is_empty() {
            let mut rows: Vec<Element<'a, Message>> = Vec::new();
            for chunk in app.demo_new_key.split('-').collect::<Vec<_>>().chunks(4) {
                let mut r = Row::new().spacing(16).align_y(Alignment::Center);
                for g in chunk {
                    r = r.push(
                        text((*g).to_string())
                            .size(ui::TEXT_LG)
                            .font(ui::mono())
                            .color(p.text()),
                    );
                }
                rows.push(
                    container(r)
                        .width(Length::Fill)
                        .align_x(Alignment::Center)
                        .into(),
                );
            }
            rec_body.push(ui::card(p, column(rows).spacing(8).width(Length::Fill)));
            rec_body.push(ui::wrapping_text(
                p,
                "Write it down now: it is shown only this once. The old recovery key no longer works.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Warn,
            ));
            rec_body.push(ui::button(
                p,
                "Done, I wrote it down",
                ButtonKind::Secondary,
                Some(Message::DoneKeyWritten),
            ));
        } else {
            rec_body.push(ui::button(
                p,
                "Make a new recovery key",
                ButtonKind::Secondary,
                Some(Message::NewRecoveryKey),
            ));
        }
        children.push(ui::titled_card(
            p,
            "Recovery key",
            "Unlocks the disk if the passphrase is forgotten. Asima OS never stores it, so it can't be shown again; a new one replaces the old one.",
            "accent",
            None,
            vec![],
            rec_body,
        ));
    }
    // System protection
    let lsms = sec["lsms"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect::<Vec<_>>();
    let mut prot_body: Vec<Element<'a, Message>> = vec![
        ui::list_row(
            p,
            "Verified system files",
            "Every read of /usr is checked (dm-verity)",
            if sec["verity"].as_bool().unwrap_or(false) {
                "On"
            } else {
                "Off"
            },
            if sec["verity"].as_bool().unwrap_or(false) {
                "ok"
            } else {
                "warn"
            },
        ),
        ui::list_row(
            p,
            "Kernel lockdown",
            "Only drivers signed for Asima OS can load",
            if sec["lockdown"].as_str().unwrap_or("none") == "none" {
                "Off"
            } else {
                sec["lockdown"].as_str().unwrap_or("")
            },
            if sec["lockdown"].as_str().unwrap_or("none") == "none" {
                "warn"
            } else {
                "ok"
            },
        ),
        ui::list_row(
            p,
            "Security modules",
            lsms.join(" · "),
            format!("{} active", lsms.len()),
            "info",
        ),
    ];
    let ext = &sec["extensions"];
    let merged = ext["merged"].as_array().cloned().unwrap_or_default();
    let refused = ext["refused"].as_array().cloned().unwrap_or_default();
    prot_body.push(ui::list_row(
        p,
        "System extensions",
        if merged.is_empty() {
            "Programs added to the system without changing it; only images signed for Asima OS are used".into()
        } else {
            merged
                .iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join(" · ")
        },
        &if refused.is_empty() {
            format!("{} in use", merged.len())
        } else {
            format!("{} left out", refused.len())
        },
        if refused.is_empty() { "info" } else { "warn" },
    ));
    prot_body.push(ui::list_row(
        p,
        "Revoked boot programs",
        "The firmware's list of boot programs no one may start (dbx) comes as a firmware update. Automatic unlock follows it by itself.",
        "",
        "neutral",
    ));
    children.push(ui::titled_card(
        p,
        "System protection",
        "",
        "info",
        None,
        vec![],
        prot_body,
    ));
    if encrypted && sec["tpmEnrolled"].as_bool().unwrap_or(false) {
        children.push(ui::banner(
            p,
            "Before updating your BIOS",
            "A BIOS update can stop automatic unlock from working once. Keep your recovery key ready; Asima OS Manager sets automatic unlock up again afterwards. Updates of the Secure Boot databases don't need this: automatic unlock follows them by itself.",
            "warn",
        ));
    }
    page(p, children)
}

fn key_word(kind: &str) -> &'static str {
    match kind {
        "passphrase" => "the new passphrase",
        "recovery-key" => "the new recovery key",
        "tpm" => "automatic unlock",
        "tpm-pin" => "unlock with a PIN",
        "remove-tpm" => "automatic unlock turned off",
        _ => "a key change",
    }
}

// ─────────────────────────────────────────────────────────────── Biometrics

fn biometrics_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Sign-in & Biometrics",
        "Sign in with your finger or face. Your biometric data never leaves this device.",
    )];
    // Fingerprint
    let f = &app.finger;
    let enrolled = if app.demo {
        &app.demo_finger_enrolled
    } else {
        &f.enrolled
    };
    let enrolling = if app.demo {
        app.demo_finger_enrolling
    } else {
        f.enrolling
    };
    let mut fp_body: Vec<Element<'a, Message>> = Vec::new();
    if enrolling {
        fp_body.push(
            row![
                ring(
                    p,
                    if f.stages > 0 {
                        f.stage as f32 / f.stages as f32
                    } else {
                        0.0
                    },
                    "◉".into(),
                    "fingerprint".into(),
                    "accent",
                ),
                column![
                    ui::ui_text(
                        p,
                        format!(
                            "Setting up your {}",
                            engines::finger_title(&f.finger).to_lowercase()
                        ),
                        ui::TEXT_LG,
                        Weight::Semibold,
                        Tone::Normal
                    ),
                    ui::wrapping_text(
                        p,
                        if app.demo {
                            app.demo_finger_message.clone()
                        } else {
                            f.message.clone()
                        },
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted
                    ),
                    ui::progress(
                        p,
                        if f.stages > 0 {
                            f.stage as f32 / f.stages as f32
                        } else {
                            0.0
                        },
                        "accent"
                    ),
                    ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::FingerCancel)),
                ]
                .spacing(8)
                .width(Length::Fill),
            ]
            .spacing(20)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
    } else {
        if !enrolled.is_empty() {
            let mut chips_row = Row::new().spacing(8);
            for id in enrolled {
                chips_row = chips_row.push(ui::pill(p, engines::finger_title(id), "ok"));
            }
            fp_body.push(chips_row.into());
        }
        if f.available {
            let free: Vec<(&str, &str)> = engines::FINGERS
                .iter()
                .filter(|(id, _)| !enrolled.contains(&id.to_string()))
                .copied()
                .collect();
            let selected = if free.iter().any(|(id, _)| *id == app.finger_choice) {
                app.finger_choice.clone()
            } else {
                free.first()
                    .map(|(id, _)| (*id).to_string())
                    .unwrap_or_default()
            };
            let options: Vec<String> = free.iter().map(|(_, t)| (*t).to_string()).collect();
            let selected_title = free
                .iter()
                .find(|(id, _)| *id == selected)
                .map(|(_, t)| (*t).to_string());
            let mut add_row = Row::new()
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            if !options.is_empty() {
                add_row = add_row.push(ui::dropdown(
                    p,
                    options,
                    selected_title,
                    move |title: String| {
                        let id = free
                            .iter()
                            .find(|(_, t)| *t == title)
                            .map(|(id, _)| (*id).to_string())
                            .unwrap_or_default();
                        Message::FingerChoice(id)
                    },
                ));
                add_row = add_row.push(ui::button(
                    p,
                    "Add this finger",
                    ButtonKind::Primary,
                    Some(Message::FingerEnroll),
                ));
            }
            if !enrolled.is_empty() {
                add_row = add_row.push(ui::button(
                    p,
                    "Remove all",
                    ButtonKind::Ghost,
                    Some(Message::FingerRemoveAll),
                ));
            }
            fp_body.push(add_row.into());
        }
    }
    children.push(ui::titled_card(
        p,
        "Fingerprint",
        if f.available {
            &f.reader
        } else {
            "No fingerprint reader found on this device"
        },
        "neutral",
        None,
        vec![ui::pill(
            p,
            if !enrolled.is_empty() {
                format!("{} finger(s)", enrolled.len())
            } else if f.available {
                "Not set up".into()
            } else {
                "No reader".into()
            },
            if !enrolled.is_empty() {
                "ok"
            } else {
                "neutral"
            },
        )],
        fp_body,
    ));
    // Face
    let fa = &app.face;
    let webcam = if app.demo {
        &app.demo_face_webcam
    } else {
        &fa.webcam
    };
    let face_sub = if fa.camera_kind == "infrared" {
        format!(
            "{} · infrared, so a photo can't fool it, and it works in the dark",
            fa.camera
        )
    } else if fa.camera_kind == "webcam" {
        format!(
            "{} · a normal webcam: it unlocks the screen and approves admin tasks after you look at it and blink twice",
            fa.camera
        )
    } else if !webcam.is_empty() {
        format!(
            "{webcam} can unlock the screen and approve admin tasks once you switch it on below"
        )
    } else {
        "No camera found on this device".into()
    };
    let faces = if app.demo {
        &app.demo_face_faces
    } else {
        &fa.faces
    };
    let face_enrolling = if app.demo {
        app.demo_face_enrolling
    } else {
        fa.enrolling
    };
    let mut face_body: Vec<Element<'a, Message>> = Vec::new();
    if face_enrolling {
        face_body.push(
            row![
                ring(
                    p,
                    if app.demo {
                        app.demo_face_progress as f32
                    } else {
                        fa.progress as f32
                    },
                    "◎".into(),
                    "scanning".into(),
                    "accent",
                ),
                column![
                    ui::ui_text(
                        p,
                        "Setting up face sign-in",
                        ui::TEXT_LG,
                        Weight::Semibold,
                        Tone::Normal
                    ),
                    ui::wrapping_text(
                        p,
                        if app.demo {
                            engines::face_message(&app.demo_face_hint)
                        } else {
                            fa.message.clone()
                        },
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted,
                    ),
                    ui::progress(
                        p,
                        if app.demo {
                            app.demo_face_progress as f32
                        } else {
                            fa.progress as f32
                        },
                        "accent",
                    ),
                    ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::FaceCancel)),
                ]
                .spacing(8)
                .width(Length::Fill),
            ]
            .spacing(20)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
    } else if !fa.camera.is_empty() {
        if !faces.is_empty() {
            let mut chips_row = Row::new().spacing(8);
            for name in faces {
                chips_row = chips_row.push(ui::pill(p, name.clone(), "ok"));
            }
            face_body.push(chips_row.into());
        }
        face_body.push(ui::wrapping_text(
            p,
            if !faces.is_empty() {
                "Look at the screen to sign in or unlock. Add an alternative look if you often wear something that changes how you look, like glasses."
            } else {
                "Sign in just by looking at the screen. Setting up takes about ten seconds."
            },
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
        let mut buttons = Row::new().spacing(8).align_y(Alignment::Center);
        if faces.len() < 2 {
            buttons = buttons.push(ui::button(
                p,
                if !faces.is_empty() {
                    "Add an alternative look"
                } else {
                    "Set up face sign-in"
                },
                if faces.is_empty() {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                if fa.service {
                    Some(Message::FaceEnroll)
                } else {
                    None
                },
            ));
        }
        if !faces.is_empty() {
            buttons = buttons.push(ui::button(
                p,
                "Remove face data",
                ButtonKind::Ghost,
                Some(Message::FaceRemoveAll),
            ));
        }
        face_body.push(buttons.into());
    } else {
        face_body.push(ui::wrapping_text(
            p,
            "Face sign-in needs a camera: an infrared one, the kind laptops have for Windows Hello, or a normal webcam that you switch on here.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
        if !webcam.is_empty() {
            face_body.push(toggle_row(
                p,
                "Use this webcam for face unlock",
                "A normal webcam is easier to fool than an infrared camera: blink twice; it never signs you in at the login screen.",
                app.biometrics.use_webcam,
                Message::BioToggle("useWebcam", !app.biometrics.use_webcam),
            ));
        }
    }
    if !fa.camera.is_empty() && !fa.service {
        face_body.push(ui::banner(
            p,
            "Your camera is ready for it",
            "Face sign-in needs the Asima OS face service (asimaos-faced), which isn't available on this computer.",
            "info",
        ));
    }
    children.push(ui::titled_card(
        p,
        "Face sign-in",
        &face_sub,
        "neutral",
        None,
        vec![ui::pill(
            p,
            if !faces.is_empty() {
                "Ready"
            } else if fa.camera.is_empty() {
                if !webcam.is_empty() {
                    "Off"
                } else {
                    "No camera"
                }
            } else if !fa.service {
                "Not on this computer"
            } else {
                "Not set up"
            },
            if !faces.is_empty() { "ok" } else { "neutral" },
        )],
        face_body,
    ));
    // Where biometrics work
    let mut where_body: Vec<Element<'a, Message>> = vec![toggle_row(
        p,
        "Signing in",
        "At the login screen, by face with an infrared camera. After a restart, the first sign-in always asks for your password.",
        app.biometrics.use_login,
        Message::BioToggle("useLogin", !app.biometrics.use_login),
    )];
    where_body.push(toggle_row(
        p,
        "Unlocking the screen",
        "On the lock screen, press Enter with the password field empty: the camera looks, then the fingerprint reader waits a moment.",
        app.biometrics.use_unlock,
        Message::BioToggle("useUnlock", !app.biometrics.use_unlock),
    ));
    where_body.push(ui::list_row(
        p,
        "Approving admin tasks",
        "Tap the fingerprint or face button in the password dialog when an app asks. Typing the password always works too.",
        "In the dialog",
        "neutral",
    ));
    children.push(ui::titled_card(
        p,
        "Use your finger or face for",
        "",
        "info",
        None,
        vec![],
        where_body,
    ));
    children.push(ui::banner(
        p,
        "Private by design",
        "Fingerprint and face templates stay on this device, readable only by the system. A factory reset deletes them.",
        "ok",
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Shield

const SHIELD_ZONES: [(&str, &str, &str); 4] = [
    (
        "public",
        "Public",
        "Invisible to other devices. For cafés, airports, hotels and unknown Wi-Fi.",
    ),
    (
        "home",
        "Home",
        "Trusted network. Your other devices can find this one.",
    ),
    (
        "developer",
        "Developer",
        "Everything from Home, plus what development needs.",
    ),
    (
        "open",
        "Not secure",
        "Shield stops nothing. Only for a network you trust completely, or for testing.",
    ),
];

fn shield_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Shield",
        "Asima OS's firewall. Each network keeps its own zone: how visible this device is on it.",
    )];
    if !app.shield.managed {
        children.push(ui::banner(
            p,
            "Showing the saved setting",
            "Switching zones needs the Asima OS Manager service (asimaos-managerd), which isn't available on this computer.",
            "info",
        ));
    }
    let chosen = app
        .pwd_inputs
        .get("shield-uuid")
        .cloned()
        .unwrap_or_default();
    let net = app
        .shield
        .networks
        .iter()
        .find(|n| n.uuid == chosen)
        .or_else(|| app.shield.networks.first());
    let mut this_card: Vec<Element<'a, Message>> = Vec::new();
    if let Some(n) = net {
        if app.shield.networks.len() > 1 {
            let options: Vec<(String, String)> = app
                .shield
                .networks
                .iter()
                .map(|n| (n.uuid.clone(), n.name.clone()))
                .collect();
            this_card.push(chips(
                p,
                options,
                n.uuid.clone(),
                Message::ChooseShieldNetwork,
            ));
        }
    } else {
        this_card.push(ui::wrapping_text(
            p,
            "Each network you join keeps the zone you choose for it here.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let title = match net {
        Some(n) => format!("This network: {}", n.name),
        None => "No network connected".to_string(),
    };
    let subtitle: String = match net {
        None => "Each network you join keeps the zone you choose for it here.".into(),
        Some(n) if n.own => "It keeps the zone chosen below whenever you're on it.".into(),
        Some(_) => "New here: it has the zone for other networks until you choose one.".into(),
    };
    children.push(ui::titled_card(
        p,
        &title,
        &subtitle,
        "neutral",
        None,
        vec![],
        this_card,
    ));
    if net.is_some() {
        let current_zone = net.map(|n| n.zone.clone()).unwrap_or_default();
        let mut zone_els = Vec::new();
        for (id, title, detail) in SHIELD_ZONES {
            let selected = current_zone == id;
            let glyph = match id {
                "public" => "▣",
                "home" => "⌂",
                "developer" => "⌘",
                _ => "⚠",
            };
            let mut body: Vec<Element<'a, Message>> = vec![ui::wrapping_text(
                p,
                detail.to_string(),
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            )];
            let allows: &[&str] = match id {
                "public" => &["Nothing can connect to this device"],
                "home" => &[
                    "Your phone, with KDE Connect or an app like it",
                    "Finding printers and other devices",
                    "Game streaming (Steam Link, Moonlight)",
                ],
                "developer" => &[
                    "Everything in Home",
                    "Containers and virtual machines on the network",
                    "Local dev servers (ports 3000–9000)",
                ],
                _ => &["Every device on the network can reach every service on this one"],
            };
            for a in allows {
                body.push(ui::ui_text(
                    p,
                    format!("✓ {a}"),
                    ui::TEXT_SM,
                    Weight::Normal,
                    Tone::Muted,
                ));
            }
            zone_els.push(select_card(
                p,
                glyph,
                if selected { "accent" } else { "info" },
                title.to_string(),
                String::new(),
                body,
                selected,
                if id == "open" { "warn" } else { "accent" },
                Message::ShieldZone(id, true),
            ));
        }
        let mut it = zone_els.into_iter();
        let mut grid_rows = Vec::new();
        while let Some(first) = it.next() {
            let second = it.next();
            let mut r = row![].spacing(14).width(Length::Fill);
            r = r.push(container(first).width(Length::Fill));
            if let Some(s) = second {
                r = r.push(container(s).width(Length::Fill));
            }
            grid_rows.push(r.into());
        }
        for r in grid_rows {
            children.push(r);
        }
    }
    // Other networks
    let mut other_body: Vec<Element<'a, Message>> = vec![ui::wrapping_text(
        p,
        "New networks, and the ones you haven't chosen a zone for, get this zone.",
        ui::TEXT_SM,
        Weight::Normal,
        Tone::Muted,
    )];
    other_body.push(chips(
        p,
        SHIELD_ZONES
            .iter()
            .map(|(id, title, _)| ((*id).to_string(), (*title).to_string()))
            .collect(),
        app.shield.zone.clone(),
        |id| match id.as_str() {
            "public" => Message::ShieldZone("public", false),
            "home" => Message::ShieldZone("home", false),
            "developer" => Message::ShieldZone("developer", false),
            _ => Message::ShieldZone("open", false),
        },
    ));
    for (i, r) in app.shield.remembered.iter().enumerate() {
        let zone_title = SHIELD_ZONES
            .iter()
            .find(|z| z.0 == r.zone)
            .map(|z| z.1)
            .unwrap_or(&r.zone);
        other_body.push(
            row![
                container(
                    column![
                        ui::ui_text(p, r.name.clone(), ui::TEXT_MD, Weight::Medium, Tone::Normal),
                        ui::ui_text(
                            p,
                            format!("Remembered: {zone_title}"),
                            ui::TEXT_SM,
                            Weight::Normal,
                            Tone::Muted
                        ),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill),
                ui::button(
                    p,
                    "Forget",
                    ButtonKind::Ghost,
                    Some(Message::ForgetNetwork(r.uuid.clone()))
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
        if i + 1 < app.shield.remembered.len() {
            other_body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "Other networks",
        "",
        "neutral",
        None,
        vec![],
        other_body,
    ));
    let vpn_text = if app.shield.vpn.is_empty() {
        "No VPN is connected.".to_string()
    } else {
        format!("In use: {}", app.shield.vpn.join(", "))
    };
    let mut vpn_body: Vec<Element<'a, Message>> = vec![toggle_row(
        p,
        "VPN kill-switch",
        "If the VPN drops, block all internet traffic until it's back, so nothing leaks.",
        app.shield.kill_switch,
        Message::KillSwitch(!app.shield.kill_switch),
    )];
    if app.shield.kill_switch && app.shield.vpn.is_empty() {
        vpn_body.push(ui::banner(
            p,
            "Nothing reaches the internet",
            "The kill-switch is on and no VPN is connected. Connect one, or switch the kill-switch off.",
            "warn",
        ));
    }
    children.push(ui::titled_card(
        p,
        "VPN",
        &vpn_text,
        if app.shield.vpn.is_empty() {
            "info"
        } else {
            "ok"
        },
        None,
        vec![],
        vpn_body,
    ));
    if let Some(stopped) = app.shield.stopped {
        children.push(ui::list_row(
            p,
            "Stopped since the computer started",
            "Attempts from other devices to connect to this one",
            format!("{stopped} attempt(s)"),
            "info",
        ));
    }
    children.push(ui::banner(
        p,
        "One firewall, no surprises",
        "Shield is the only firewall on Asima OS. Apps from Flathub can't open ports by themselves.",
        "ok",
    ));
    page(p, children)
}

#[allow(clippy::too_many_arguments)]
fn select_card<'a>(
    p: Palette,
    glyph: &'static str,
    glyph_tone: &'static str,
    title: String,
    subtitle: String,
    extra: Vec<Element<'a, Message>>,
    selected: bool,
    border_tone: &'static str,
    msg: Message,
) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let mut head = row![]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    head = head.push(ui::icon_tile(p, glyph, glyph_tone));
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
    .style(move |_| iced::widget::container::Style {
        background: Some(iced::Background::Color(if selected {
            p.accent()
        } else {
            Color::TRANSPARENT
        })),
        border: iced::Border {
            color: if selected {
                p.accent()
            } else {
                p.border_strong()
            },
            width: if selected { 0.0 } else { 2.0 },
            radius: 999.0.into(),
        },
        ..iced::widget::container::Style::default()
    });
    head = head.push(marker);
    body.push(head.into());
    if !subtitle.is_empty() {
        body.push(ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    body.extend(extra);
    let inner = container(column(body).spacing(6).width(Length::Fill))
        .padding(16.0)
        .width(Length::Fill);
    let b = iced::widget::button(inner)
        .width(Length::Fill)
        .padding(0)
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if selected {
                    p.accent_soft()
                } else if hovered {
                    p.surface_hover()
                } else {
                    p.surface()
                })),
                text_color: p.text(),
                border: iced::Border {
                    color: if selected {
                        p.tone_color(border_tone)
                    } else {
                        p.border()
                    },
                    width: if selected { 2.0 } else { 1.0 },
                    radius: ui::RADIUS_L.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })
        .on_press(msg);
    b.into()
}

// ─────────────────────────────────────────────────────────────── Ports

fn ports_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![header_actions(
        p,
        "Ports",
        "What listens for connections: your programs, your containers and the system's services.",
        vec![ui::button(
            p,
            "Refresh",
            ButtonKind::Secondary,
            Some(Message::ReadPorts),
        )],
    )];
    children.push(banner_with(
        p,
        "info",
        "Other devices reach only what Shield allows",
        "“This computer only” ports can't be reached from the network at all. For the others, Shield's zone for the network decides; the Developer zone opens the common development ports.",
        vec![ui::button(
            p,
            "Open Shield",
            ButtonKind::Secondary,
            Some(Message::Navigate("shield")),
        )],
    ));
    let groups = [
        ("yours", "Your programs"),
        ("container", "Your containers"),
        ("system", "The system"),
    ];
    for (kind, title) in groups {
        let list: Vec<&PortInfo> = app.ports.iter().filter(|p| p.kind == kind).collect();
        if list.is_empty() {
            continue;
        }
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for (i, port) in list.iter().enumerate() {
            let title_text = if port.program.is_empty() {
                "A system service".to_string()
            } else {
                port.program.clone()
            };
            let mut r = row![]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            r = r.push(
                container(
                    column![
                        ui::ui_text(p, title_text, ui::TEXT_MD, Weight::Medium, Tone::Normal),
                        ui::ui_text(
                            p,
                            format!("{} {}", port.protocol.to_uppercase(), port.port),
                            ui::TEXT_SM,
                            Weight::Normal,
                            Tone::Muted
                        ),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill),
            );
            r = r.push(ui::ui_text(
                p,
                if port.local {
                    "This computer only"
                } else {
                    "Network"
                },
                ui::TEXT_SM,
                Weight::Semibold,
                if port.local {
                    Tone::Muted
                } else {
                    Tone::Accent
                },
            ));
            if port.protocol == "tcp" && port.kind != "system" {
                r = r.push(ui::button(
                    p,
                    "Open",
                    ButtonKind::Ghost,
                    Some(Message::HostOpenUrl(format!(
                        "http://localhost:{}",
                        port.port
                    ))),
                ));
            }
            body.push(r.into());
            if i + 1 < list.len() {
                body.push(divider(p));
            }
        }
        children.push(ui::titled_card(p, title, "", "info", None, vec![], body));
    }
    if app.ports.is_empty() {
        children.push(ui::ui_text(
            p,
            "Nothing listens for connections right now.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Reset

fn reset_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let version = display_version_pub(app.maint["version"].as_str().unwrap_or(""));
    let encrypted = app.maint["security"]["encrypted"]
        .as_bool()
        .unwrap_or(false);
    let prepared = if app.demo {
        app.demo_reset_prepared
    } else {
        app.reset_prepared
    };
    let recovery_key = if app.demo {
        app.demo_reset_key.clone()
    } else {
        app.reset_key.clone()
    };
    let mut children: Vec<Element<'a, Message>> = vec![header(
        p,
        "Reset",
        &format!(
            "Return this computer to a fresh installation of Asima OS {version}, as if it had just been installed."
        ),
    )];
    children.push(ui::card(
        p,
        column![
            ui::ui_text(
                p,
                "Everything is deleted. Nothing is kept.",
                ui::TEXT_LG,
                Weight::Semibold,
                Tone::Normal
            ),
            ui::wrapping_text(
                p,
                format!("Afterwards the computer is exactly like a new installation of Asima OS {version} and starts with its set-up, just like resetting a phone. This cannot be undone."),
                ui::TEXT_MD,
                Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(6),
    ));
    children.push(banner_with(
        p,
        "info",
        "Only the settings misbehave?",
        "Reset settings puts them back to the defaults and keeps your files, accounts and apps.",
        vec![ui::button(
            p,
            "Reset settings",
            ButtonKind::Ghost,
            Some(Message::Navigate("changes")),
        )],
    ));
    let deleted = [
        (
            "All users and their files",
            "Documents, pictures, downloads: everything in /home",
        ),
        (
            "All snapshots",
            "Including the daily snapshots of your files",
        ),
        (
            "Apps, containers and virtual machines",
            "Flatpak apps, Podman and Distrobox containers, VMs",
        ),
        (
            "All settings",
            "System and desktop settings, Wi-Fi passwords, accounts",
        ),
        (
            "Language, keyboard, time zone and computer name",
            "Back to what Asima OS ships: English, the US keyboard, UTC",
        ),
        (
            "Old passphrases and keys",
            "The old passphrase, recovery key and automatic unlock stop working",
        ),
    ];
    let mut del_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, (t, d)) in deleted.iter().enumerate() {
        del_body.push(ui::list_row(p, *t, *d, "", "neutral"));
        if i + 1 < deleted.len() {
            del_body.push(divider(p));
        }
    }
    let mut kept_body: Vec<Element<'a, Message>> = vec![
        ui::list_row(
            p,
            format!("Asima OS {version}"),
            "Freshly installed; the set-up asks for your account at the first start",
            "",
            "ok",
        ),
        row![
            container(
                column![
                    ui::ui_text(p, "Copy your files first?".to_string(), ui::TEXT_MD, Weight::Medium, Tone::Normal),
                    ui::wrapping_text(
                        p,
                        "Other drives are never touched: Pika Backup, in Asima Setup, keeps copies there",
                        ui::TEXT_SM,
                        Weight::Normal,
                        Tone::Muted
                    ),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
            ui::button(
                p,
                "Open Asima Setup",
                ButtonKind::Ghost,
                Some(Message::OpenApp("asimaos-setup-asima --page maintenance")),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into(),
    ];
    let _ = &mut kept_body;
    children.push(
        row![
            container(ui::titled_card(
                p,
                "Deleted",
                "",
                "error",
                None,
                vec![],
                del_body
            ))
            .width(Length::Fill),
            container(ui::titled_card(
                p,
                "Kept",
                "",
                "ok",
                None,
                vec![],
                kept_body
            ))
            .width(Length::Fill),
        ]
        .spacing(20)
        .width(Length::Fill)
        .into(),
    );
    // Step 1: fresh system setup
    if !prepared {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        if encrypted {
            let mut kb_opts: Vec<(String, String)> = vec![("us".into(), "English (US)".into())];
            if !kb_opts.iter().any(|(id, _)| id == &app.startup_keyboard) {
                kb_opts.push((app.startup_keyboard.clone(), app.startup_keyboard.clone()));
            }
            body.push(ui::ui_text(
                p,
                "The fresh system starts with its set-up; on an encrypted disk its new passphrase and recovery key are made here first. Type the current disk passphrase or recovery key to allow it.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
            body.push(toggle_row(
                p,
                "New disk passphrase (set in the dialog)",
                "",
                false,
                Message::PrepareReset,
            ));
            body.push(chips(
                p,
                kb_opts,
                app.startup_keyboard.clone(),
                Message::KeyboardPicked,
            ));
        } else {
            body.push(ui::wrapping_text(
                p,
                "After the reset, Asima OS starts with its set-up, which asks for your language, keyboard, time zone and account.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
        }
        body.push(ui::button(
            p,
            if encrypted {
                "Continue: make the new recovery key"
            } else {
                "Continue"
            },
            ButtonKind::Primary,
            Some(Message::PrepareReset),
        ));
        children.push(ui::titled_card(
            p,
            if encrypted {
                "The fresh system's disk passphrase"
            } else {
                "Before the reset"
            },
            "",
            "accent",
            None,
            vec![],
            body,
        ));
    } else {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        if !recovery_key.is_empty() {
            let mut rows: Vec<Element<'a, Message>> = Vec::new();
            for chunk in recovery_key.split('-').collect::<Vec<_>>().chunks(4) {
                let mut r = Row::new().spacing(16).align_y(Alignment::Center);
                for g in chunk {
                    r = r.push(
                        text((*g).to_string())
                            .size(ui::TEXT_XL)
                            .font(ui::mono())
                            .color(p.text()),
                    );
                }
                rows.push(
                    container(r)
                        .width(Length::Fill)
                        .align_x(Alignment::Center)
                        .into(),
                );
            }
            body.push(ui::card(p, column(rows).spacing(8).width(Length::Fill)));
            body.push(ui::wrapping_text(
                p,
                "It unlocks the disk if the new passphrase is forgotten. It is shown only now: write it down, or save it away from this computer.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
            let saved = app
                .pwd_inputs
                .get("reset-saved")
                .map(|s| s == "true")
                .unwrap_or(false);
            body.push(toggle_row(
                p,
                "I have saved the new recovery key somewhere safe",
                "",
                saved,
                Message::ToggleResetSaved,
            ));
        }
        let saved = recovery_key.is_empty()
            || app
                .pwd_inputs
                .get("reset-saved")
                .map(|s| s == "true")
                .unwrap_or(false);
        let ok_word = app.confirm_word.trim().to_uppercase() == "RESET";
        body.push(ui::text_input_field(
            p,
            "Type RESET to confirm",
            &app.confirm_word,
            Message::ConfirmWord,
            !ok_word && !app.confirm_word.is_empty(),
        ));
        let mut r = row![ui::button(
            p,
            "Reset and restart",
            ButtonKind::Danger,
            if ok_word && saved {
                Some(Message::ConfirmFactoryReset)
            } else {
                None
            },
        ),]
        .spacing(10);
        r = r.push(ui::button(
            p,
            "Start over",
            ButtonKind::Ghost,
            Some(Message::CancelFactoryReset),
        ));
        body.push(r.into());
        children.push(ui::titled_card(
            p,
            if recovery_key.is_empty() {
                "Ready to reset"
            } else {
                "The fresh system's recovery key"
            },
            "",
            if recovery_key.is_empty() {
                "error"
            } else {
                "accent"
            },
            None,
            vec![],
            body,
        ));
    }
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── About

fn about_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let app_card = column![
        ui::ui_text(p, "Asima OS Manager", ui::TEXT_XL, Weight::Semibold, Tone::Normal),
        ui::ui_text(
            p,
            format!("Version {}", env!("ASIMAOS_APPS_VERSION")),
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted
        ),
        ui::wrapping_text(
            p,
            "This computer and its system in one place: health, versions, security, snapshots and resets; power and battery, display, sign-in, hardware, disk use, Shield and the ports.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(4);
    let computer = vec![
        ui::list_row(p, "Model", "", app.device.model.clone(), "neutral"),
        ui::list_row(p, "Type", "", app.device.type_label.clone(), "neutral"),
        ui::list_row(p, "Processor", "", app.device.cpu.clone(), "neutral"),
        ui::list_row(p, "System", "", app.device.os.clone(), "neutral"),
    ];
    page(
        p,
        vec![
            header(p, "About", ""),
            ui::card(p, app_card),
            ui::titled_card(p, "This computer", "", "neutral", None, vec![], computer),
        ],
    )
}

// ─────────────────────────────────────────────────────────────── overlays

fn confirm_layer<'a>(app: &App, p: Palette, c: &Confirm) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            c.title.clone(),
            ui::TEXT_XL,
            Weight::Semibold,
            Tone::Normal,
        ),
        ui::wrapping_text(p, c.text.clone(), ui::TEXT_MD, Weight::Normal, Tone::Muted),
    ];
    let mut ok = true;
    if c.secret {
        body.push(ui::password_field(
            p,
            if matches!(c.action, ConfirmAction::ChangePassphrase) {
                "Current passphrase or recovery key"
            } else {
                "Disk passphrase or recovery key"
            },
            &app.confirm_secret,
            Message::ConfirmSecret,
            false,
        ));
        if app.confirm_secret.is_empty() {
            ok = false;
        }
    }
    if c.new_secret {
        body.push(ui::password_field(
            p,
            if matches!(c.action, ConfirmAction::ChangePassphrase) {
                "New passphrase (at least 8 characters)"
            } else {
                "New PIN (at least 4 characters)"
            },
            &app.confirm_new_secret,
            Message::ConfirmNewSecret,
            false,
        ));
        if app.confirm_new_secret.chars().count() < c.new_secret_min {
            ok = false;
        }
    }
    let buttons = row![
        ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::ConfirmCancel)),
        ui::button(
            p,
            c.confirm_text.clone(),
            if c.tone == "error" || c.tone == "warn" {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
            if ok { Some(Message::ConfirmYes) } else { None },
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    body.push(
        container(buttons)
            .width(Length::Fill)
            .align_x(Alignment::End)
            .into(),
    );
    let card = ui::card(p, column(body).spacing(14).width(Length::Fill));
    let centered = container(card)
        .width(Length::Fixed(560.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    container(centered)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(ui::alpha(p.window(), 0.78))),
            ..iced::widget::container::Style::default()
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
