//! The Asima Updater's screens, drawn with Asima UI (`asimaos-ui`) in iced: the same layout and
//! words as the Qt app's Main.qml / UpdatesPage.qml.

use crate::model::{App, Check, Page, UpdateState};
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::widget::{column, row, Space};
use iced::{Alignment, Element, Length};

#[derive(Debug, Clone)]
pub enum Message {
    Page(Page),
    Refresh,
    ChooseFile,
    FileChosen(Option<std::path::PathBuf>),
    Install,
    ConfirmInstall,
    CancelConfirm,
    RestartNow,
    ClearUpdate,
    DismissToast,
    DemoTick,
    StatusUpdate(serde_json::Value),
    VerifyDone(std::path::PathBuf, String, f64, serde_json::Value),
    ServiceUnavailable,
    InstallStarted(Result<String, String>),
    JobProgress(String, f64, String, String),
    JobFinished(String, bool, String),
    FileDropped(std::path::PathBuf),
    InstallDirect,
    OpenVersions,
    ScreenshotTick,
    ScreenshotSaved,
    Tick,
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let current = if app.page == Page::About {
        "about"
    } else {
        "updates"
    };
    let sidebar = ui::sidebar(
        p,
        "Asima Updater",
        format!("Asima OS {}", app.system.version),
        Some("updater"),
        current,
        vec![
            (
                "updates",
                "Updates".into(),
                Some(Message::Page(Page::Updates)),
            ),
            ("about", "About".into(), Some(Message::Page(Page::About))),
        ],
        vec![sidebar_footer(app, p)],
    );
    let content: Element<'_, Message> = match app.page {
        Page::About => about_page(app, p),
        _ => updates_page(app, p),
    };
    let base: Element<'_, Message> = ui::shell(p, sidebar, content);
    let mut layers: Vec<Element<'_, Message>> = vec![base];
    if let Some(c) = &app.confirm {
        layers.push(confirm_layer(app, p, c));
    }
    if let Some(t) = &app.toast {
        layers.push(toast_layer(p, t));
    }
    if layers.len() == 1 {
        layers.pop().unwrap()
    } else {
        iced::widget::stack(layers).into()
    }
}

/// The confirm dialog (ConfirmDialog.qml): a dimmed backdrop and a centred card.
fn confirm_layer<'a>(app: &App, p: Palette, c: &crate::model::Confirm) -> Element<'a, Message> {
    let _ = app;
    let buttons = row![
        ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::CancelConfirm)),
        ui::button(
            p,
            c.confirm_text.clone(),
            if c.tone == "error" {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
            Some(Message::Install),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    let right = iced::widget::container(buttons)
        .width(Length::Fill)
        .align_x(iced::Alignment::End);
    let content = column![
        ui::ui_text(
            p,
            c.title.clone(),
            ui::TEXT_XL,
            iced::font::Weight::Semibold,
            Tone::Normal
        ),
        ui::wrapping_text(
            p,
            c.text.clone(),
            ui::TEXT_MD,
            iced::font::Weight::Normal,
            Tone::Muted
        ),
        right,
    ]
    .spacing(16)
    .width(Length::Fill);
    let card = ui::card(p, content);
    let centered = iced::widget::container(card)
        .width(Length::Fixed(520.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    iced::widget::container(centered)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(ui::alpha(p.window(), 0.72))),
            ..iced::widget::container::Style::default()
        })
        .into()
}

/// A short feedback message at the bottom of the window (Toast.qml).
fn toast_layer<'a>(p: Palette, t: &crate::model::Toast) -> Element<'a, Message> {
    let tone = match t.tone.as_str() {
        "ok" => "ok",
        "warn" => "warn",
        "error" => "error",
        _ => "info",
    };
    let card = ui::banner(p, t.message.clone(), String::new(), leak_tone(tone));
    iced::widget::container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(iced::Alignment::End)
        .padding(24)
        .into()
}

fn sidebar_footer<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let title = if !app.system.pending_version.is_empty() {
        format!("Next start: {}", app.system.pending_version)
    } else if !app.system.previous_version.is_empty() {
        format!("Backup: {}", app.system.previous_version)
    } else {
        "No backup version yet".into()
    };
    let mut col: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            title,
            ui::TEXT_SM,
            iced::font::Weight::Semibold,
            Tone::Normal,
        ),
        ui::ui_text(
            p,
            if app.demo {
                "Demo data".to_string()
            } else {
                app.system.hostname.clone()
            },
            ui::TEXT_XS,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
    ];
    let inner: Element<'a, Message> = column(col.drain(..)).spacing(2).into();
    ui::card(p, inner)
}

fn page_header<'a>(p: Palette, title: &str, subtitle: &str) -> Element<'a, Message> {
    column![
        ui::title(p, title),
        ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_MD,
            iced::font::Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(6)
    .into()
}

fn updates_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    body.push(page_header(
        p,
        "Updates",
        "Install an Asima OS update from a file: newer, older or another flavour. Damaged files are refused; you confirm before anything changes.",
    ));
    body.push(installed_card(app, p));
    body.push(gap(ui::S1));
    match app.update.state {
        UpdateState::Idle => body.push(idle_card(app, p)),
        _ => body.push(chosen_card(app, p)),
    }
    ui::page(p, body)
}

fn installed_card<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut right = row![].spacing(10).align_y(Alignment::Center);
    right = right.push(ui::pill(p, "Installed", "ok"));
    right = right.push(ui::button(
        p,
        "Versions",
        ButtonKind::Ghost,
        Some(Message::OpenVersions),
    ));
    let mut line = row![].spacing(10).align_y(Alignment::Center);
    line = line.push(ui::ui_text(
        p,
        format!("Asima OS {}", app.system.version),
        ui::TEXT_LG,
        iced::font::Weight::Semibold,
        Tone::Normal,
    ));
    line = line.push(ui::pill(p, "Installed", "ok"));
    let detail = if !app.system.pending_version.is_empty() {
        format!(
            "Asima OS {} is installed and starts after a restart",
            app.system.pending_version
        )
    } else if !app.system.previous_version.is_empty() {
        format!(
            "Backup version {} stays in the start menu, so you can go back",
            app.system.previous_version
        )
    } else {
        "No backup version yet: it appears after your first update".into()
    };
    let left = column![
        line,
        ui::wrapping_text(
            p,
            detail,
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(3)
    .width(Length::Fill);
    let row_in: Element<'a, Message> = row![ui::mark(44.0, None), left, right]
        .spacing(14)
        .align_y(Alignment::Center)
        .into();
    ui::card(p, row_in)
}

fn idle_card<'a>(_app: &App, p: Palette) -> Element<'a, Message> {
    let mut dropped: Vec<Element<'a, Message>> = vec![
        ui::ui_text(p, "Drop an Asima OS update file here", ui::TEXT_LG, iced::font::Weight::Semibold, Tone::Normal),
        ui::wrapping_text(
            p,
            "Signed, unsigned and other builders' files are accepted after you confirm; damaged files and broken keys are refused.",
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
        gap(ui::S2),
        ui::button(p, "Choose file…", ButtonKind::Primary, Some(Message::ChooseFile)),
    ];
    let zone = iced::widget::container(
        column(dropped.drain(..))
            .spacing(8)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(24)
    .center_x(Length::Fill)
    .style(move |_| iced::widget::container::Style {
        background: Some(iced::Background::Color(p.surface_alt())),
        border: iced::Border {
            color: p.border_strong(),
            width: 1.5,
            radius: ui::RADIUS_M.into(),
        },
        ..iced::widget::container::Style::default()
    });
    let title = "Install from a file";
    let subtitle = "Update files end in .aosupd. Asima OS checks every part of the file, the keys (when present), the version and the free space before anything changes.";
    ui::titled_card(
        p,
        title,
        subtitle,
        "accent",
        None,
        vec![],
        vec![zone.into()],
    )
}

fn chosen_card<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let up = &app.update;
    let head = format!("Asima OS {}", up.version);
    let sub = if up.file_size > 0.0 {
        format!("{} · {}", up.file_name, ui::bytes(up.file_size))
    } else {
        up.file_name.clone()
    };
    let (tone, icon_bytes) = match up.state {
        UpdateState::Error => ("error", None),
        UpdateState::Done => ("ok", None),
        _ => ("accent", None),
    };
    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    let (word, pill_tone) = match up.state {
        UpdateState::Ready => ("Verified", "ok"),
        UpdateState::Installing => ("Installing", "accent"),
        UpdateState::Done => ("Installed", "ok"),
        UpdateState::Error => ("Rejected", "error"),
        UpdateState::Idle => ("", "ok"),
    };
    if !word.is_empty() {
        actions.push(ui::pill(p, word, pill_tone));
    }
    let mut body: Vec<Element<'a, Message>> = Vec::new();

    // Ready: only checks that need attention (the Updater only installs; what's new is in Asima Hub).
    if up.state == UpdateState::Ready {
        let attention: Vec<&Check> = up.checks.iter().filter(|c| c.tone != "ok").collect();
        if !attention.is_empty() {
            let mut rows: Vec<Element<'a, Message>> = Vec::new();
            for c in attention {
                rows.push(ui::list_row(
                    p,
                    c.title.clone(),
                    c.detail.clone(),
                    c.value.clone(),
                    leak_tone(&c.tone),
                ));
            }
            body.push(column(rows).spacing(2).into());
        }
    }

    if up.state == UpdateState::Ready {
        let mut btns = row![].spacing(10).align_y(Alignment::Center);
        let label = app.action_label();
        btns = btns.push(ui::button(
            p,
            label,
            ButtonKind::Primary,
            if up.blocked {
                None
            } else {
                Some(Message::ConfirmInstall)
            },
        ));
        btns = btns.push(ui::button(
            p,
            "Choose another file",
            ButtonKind::Ghost,
            Some(Message::ChooseFile),
        ));
        btns = btns.push(ui::spacer());
        btns = btns.push(ui::ui_text(
            p,
            format!("Needs {} · about 5 minutes", ui::bytes(up.unpacked_size)),
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ));
        body.push(btns.into());
    }

    if up.state == UpdateState::Installing {
        let mut line = row![].spacing(10).align_y(Alignment::Center);
        line = line.push(ui::ui_text(
            p,
            "Installing…",
            ui::TEXT_MD,
            iced::font::Weight::Semibold,
            Tone::Normal,
        ));
        line = line.push(ui::spacer());
        line = line.push(ui::ui_text(
            p,
            format!("{} %", (up.progress * 100.0).round() as i64),
            ui::TEXT_MD,
            iced::font::Weight::Bold,
            Tone::Accent,
        ));
        body.push(line.into());
        body.push(ui::progress(p, up.progress as f32, "accent"));
    }

    if up.state == UpdateState::Done {
        let text = if up.flavour_change {
            format!(
                "Restart to switch to Asima OS {}. Your settings are reset on the first start and the old version is removed; your files stay.",
                up.version
            )
        } else {
            format!(
                "Restart to start using Asima OS {}. If it doesn't start properly, your computer goes back to {} by itself.",
                up.version, app.system.version
            )
        };
        body.push(ui::banner(p, "Ready to restart", text, "ok"));
        let mut btns = row![].spacing(10);
        btns = btns.push(ui::button(
            p,
            "Restart now",
            ButtonKind::Primary,
            Some(Message::RestartNow),
        ));
        btns = btns.push(ui::button(
            p,
            "Later",
            ButtonKind::Ghost,
            Some(Message::ClearUpdate),
        ));
        body.push(btns.into());
    }

    if up.state == UpdateState::Installing || up.state == UpdateState::Done {
        body.push(ui::step_list(p, &up.steps));
    }

    if up.state == UpdateState::Installing {
        body.push(ui::banner(
            p,
            "You can keep working",
            "The update is written next to the running system. Please don't turn the computer off.",
            "info",
        ));
    }

    if up.state == UpdateState::Error {
        body.push(ui::banner(
            p,
            up.error_title.clone(),
            up.error_text.clone(),
            "error",
        ));
        let mut btns = row![].spacing(10);
        btns = btns.push(ui::button(
            p,
            "Choose another file",
            ButtonKind::Primary,
            Some(Message::ChooseFile),
        ));
        btns = btns.push(ui::button(
            p,
            "Dismiss",
            ButtonKind::Ghost,
            Some(Message::ClearUpdate),
        ));
        body.push(btns.into());
    }

    ui::titled_card(p, head, sub, tone, icon_bytes, actions, body)
}

/// The tone names come from the service report; they are one of a small fixed set, so the
/// 'static reference the pill/list row needs is resolved through this table.
fn leak_tone(tone: &str) -> &'static str {
    match tone {
        "ok" => "ok",
        "warn" => "warn",
        "error" => "error",
        _ => "info",
    }
}

fn about_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let summary = "Installs new versions of Asima OS from update files.";
    let app_card = column![
        ui::ui_text(p, "Asima Updater", ui::TEXT_XL, iced::font::Weight::Semibold, Tone::Normal),
        ui::ui_text(p, format!("Version {}", env!("ASIMAOS_APPS_VERSION")), ui::TEXT_MD, iced::font::Weight::Normal, Tone::Muted),
        ui::wrapping_text(
            p,
            "Made by the Asima OS team. Free software under the GNU General Public License, version 3 or later.",
            ui::TEXT_XS,
            iced::font::Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(4);
    let release = if app.system.release.is_empty() {
        "—".to_string()
    } else {
        app.system.release.clone()
    };
    let build = if app.system.version.is_empty() {
        "—".to_string()
    } else {
        app.system.version.clone()
    };
    let computer: Vec<Element<'a, Message>> = vec![
        ui::list_row(p, "System", "", app.system.name.clone(), "neutral"),
        ui::list_row(p, "Release", "", release, "neutral"),
        ui::list_row(p, "Version", "", build, "neutral"),
    ];
    let computer_card = ui::titled_card(p, "This computer", "", "neutral", None, vec![], computer);
    let mut body: Vec<Element<'a, Message>> = vec![
        page_header(p, "About", summary),
        ui::card(p, app_card),
        computer_card,
    ];
    body.push(ui::card(
        p,
        ui::wrapping_text(
            p,
            "Updates come as signed .aosupd files. No page in this app checks for updates online: files come from a USB stick, another Asima OS PC on your network, or Asima Setup and the Asima Hub app.",
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
    ));
    ui::page(p, body)
}

fn gap<'a>(h: f32) -> Element<'a, Message> {
    Space::new().height(Length::Fixed(h)).into()
}
