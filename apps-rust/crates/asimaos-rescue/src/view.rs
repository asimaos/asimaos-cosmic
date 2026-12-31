//! Asima Rescue's screens in Asima UI: the same tools, words and order as the Qt pages
//! (HomePage.qml … JobPage.qml). Keyboard-first: Tab/arrows move, Enter opens, Esc goes back.

use crate::model::{App, Confirm, Page};
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::widget::{column, row, scrollable, Space};
use iced::{Alignment, Element, Length};

#[derive(Debug, Clone)]
pub enum Message {
    Back,
    Activate(&'static str),
    PowerOff,
    Restart,
    CloseConfirm,
    ConfirmYes,
    ConfirmOther,
    UnlockInput(String),
    UnlockSubmit,
    Snapshot(String),
    SettingsSnapshot(String),
    UpdateFile(String),
    Trust(bool),
    AdminName(String),
    AdminPassword(String),
    ResetPass(String),
    ResetRepeat(String),
    ConfirmWord(String),
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let header = header(app, p);
    let body: Element<'_, Message> = match app.page {
        Page::Home => home(app, p),
        Page::Unlock => unlock(app, p),
        Page::Disk => disk(app, p),
        Page::Restore => restore(app, p),
        Page::Settings => settings(app, p),
        Page::Reinstall => reinstall(app, p),
        Page::Keys => keys(app, p),
        Page::Reset => reset_page(app, p),
        Page::Wipe => wipe(app, p),
        Page::Job => job_page(app, p),
    };
    let content = column![
        header,
        iced::widget::container(body)
            .width(Length::Fill)
            .height(Length::Fill)
    ]
    .spacing(0)
    .width(Length::Fill)
    .height(Length::Fill);
    let base: Element<'_, Message> = iced::widget::container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.window())),
            ..iced::widget::container::Style::default()
        })
        .into();
    let mut layers: Vec<Element<'_, Message>> = vec![base];
    if let Some(c) = &app.confirm {
        layers.push(confirm_layer(app, p, c));
    }
    if let Some((msg, tone)) = &app.toast {
        let t = match tone.as_str() {
            "ok" => "ok",
            "error" => "error",
            "warn" => "warn",
            _ => "info",
        };
        layers.push(
            iced::widget::container(ui::banner(p, msg.clone(), String::new(), t))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(Alignment::End)
                .padding(24)
                .into(),
        );
    }
    if layers.len() == 1 {
        layers.pop().unwrap()
    } else {
        iced::widget::stack(layers).into()
    }
}

fn header<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let st = &app.status;
    let (pill, tone) = if !st.encrypted {
        ("Disk not encrypted".to_string(), "neutral")
    } else if st.locked() {
        ("Disk locked".to_string(), "warn")
    } else {
        ("Disk unlocked".to_string(), "ok")
    };
    let mut bar = row![
        ui::mark(34.0, None),
        column![
            ui::ui_text(
                p,
                "Asima Rescue",
                ui::TEXT_LG,
                iced::font::Weight::Semibold,
                Tone::Normal
            ),
            ui::ui_text(
                p,
                format!("Repairs Asima OS {} without starting it", st.version),
                ui::TEXT_SM,
                iced::font::Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(0),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    bar = bar.push(Space::new().width(Length::Fill));
    bar = bar.push(ui::pill(p, pill, leak(tone)));
    if app.page != Page::Home {
        let back = app.page != Page::Job || app.job.state != "running";
        bar = bar.push(ui::button(
            p,
            "Back",
            ButtonKind::Ghost,
            if back { Some(Message::Back) } else { None },
        ));
    }
    bar = bar.push(ui::button(
        p,
        "Power off",
        ButtonKind::Ghost,
        Some(Message::PowerOff),
    ));
    bar = bar.push(ui::button(
        p,
        "Restart",
        ButtonKind::Secondary,
        Some(Message::Restart),
    ));
    iced::widget::container(
        iced::widget::container(bar)
            .width(Length::Fill)
            .padding(iced::Padding::from([12.0, 28.0])),
    )
    .width(Length::Fill)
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

fn leak(tone: &'static str) -> &'static str {
    tone
}

fn scroll_wrap<'a>(children: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let inner = column(children).spacing(20).width(Length::Fill);
    let centered = iced::widget::container(inner)
        .max_width(1100.0)
        .width(Length::Fill)
        .padding(iced::Padding {
            top: 28.0,
            right: 36.0,
            bottom: 36.0,
            left: 36.0,
        });
    scrollable(
        iced::widget::container(
            iced::widget::container(centered)
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn home<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let st = &app.status;
    let mut tools: Vec<(&'static str, &'static str, &'static str, String)> = vec![
        ("restart", "ok", "Start Asima OS again", "Sometimes a second try is all it needs.".into()),
        (
            "previous",
            "ok",
            "Start the previous version",
            format!("Asima OS {}, once or from now on. Your files and settings are the same.", st.previous_version),
        ),
        (
            "disk",
            "info",
            "Check and repair the disk",
            "File system, both Asima OS versions, boot files and free space.".into(),
        ),
        (
            "restore",
            "info",
            "Restore my files",
            "Put your home folder back to a snapshot. Today's files are kept too.".into(),
        ),
        (
            "settings",
            "info",
            "Bring back the settings and accounts",
            "When signing in or starting broke after a change: the settings as a snapshot kept them.".into(),
        ),
        (
            "reinstall",
            "accent",
            "Reinstall Asima OS",
            "From an update file on a USB stick. Your files and settings stay.".into(),
        ),
        (
            "keys",
            "accent",
            "Secure Boot and unlock",
            "Approve the Asima OS key again, or turn off automatic unlock.".into(),
        ),
        (
            "reset",
            "error",
            "Factory reset",
            format!("A fresh Asima OS {}. Everything else is deleted.", st.version),
        ),
        (
            "wipe",
            "error",
            "Erase the whole disk",
            "Everything, Asima OS included: before selling or giving away this computer.".into(),
        ),
    ];
    tools.retain(|(k, _, _, _)| *k != "previous" || !st.previous_version.is_empty());
    let mut children: Vec<Element<'a, Message>> = Vec::new();
    if !st.reason.is_empty() {
        children.push(ui::banner(p, "Why you're here", st.reason.clone(), "warn"));
    }
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for chunk in tools.chunks(2) {
        let mut r = row![].spacing(16);
        for (key, tone, title, text) in chunk {
            let k = *key;
            r = r.push(tool_tile(p, k, tone, title, text.clone()));
        }
        if chunk.len() == 1 {
            r = r.push(Space::new().width(Length::Fill));
        }
        rows.push(r.into());
    }
    children.extend(rows);
    children.push(ui::ui_text(
        p,
        "Tab or the arrow keys move between tools; Enter opens one; Esc goes back.",
        ui::TEXT_SM,
        iced::font::Weight::Normal,
        Tone::Subtle,
    ));
    scroll_wrap(children)
}

fn tool_tile<'a>(
    p: Palette,
    key: &'static str,
    tone: &'static str,
    title: &str,
    text: String,
) -> Element<'a, Message> {
    let inner = column![
        ui::ui_text(
            p,
            title.to_string(),
            ui::TEXT_LG,
            iced::font::Weight::Semibold,
            Tone::Normal
        ),
        ui::wrapping_text(
            p,
            text,
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(4)
    .width(Length::Fill);
    let card = iced::widget::button(
        iced::widget::container(inner)
            .padding(18.0)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(0)
    .on_press(Message::Activate(key))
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
    });
    iced::widget::container(card).width(Length::Fill).into()
}

fn unlock<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let keyboard = app.keyboard_label();
    let note = if !app.unlock_problem.is_empty() {
        app.unlock_problem.clone()
    } else if keyboard == "US" {
        "Rescue uses the US keyboard layout, the one this computer starts with: letters and digits work the same on most keyboards, some symbols may not.".into()
    } else {
        format!("Rescue uses the keyboard layout this computer starts with ({keyboard}): type the passphrase as you do at every start.")
    };
    let body: Vec<Element<'a, Message>> = vec![
        ui::password_field(
            p,
            "Passphrase or recovery key",
            &app.unlock_secret,
            Message::UnlockInput,
            !app.unlock_problem.is_empty(),
        ),
        ui::wrapping_text(
            p,
            note,
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            if !app.unlock_problem.is_empty() {
                Tone::Error
            } else {
                Tone::Muted
            },
        ),
        ui::button(
            p,
            "Unlock",
            ButtonKind::Primary,
            if app.unlock_secret.is_empty() || app.unlock_busy {
                None
            } else {
                Some(Message::UnlockSubmit)
            },
        ),
    ];
    let card = ui::titled_card(
        p,
        "Passphrase or recovery key",
        "The recovery key is the 64 letters you saved when Asima OS was installed; dashes are optional.",
        "accent",
        None,
        vec![],
        body,
    );
    let wrapped = iced::widget::container(card).max_width(640.0);
    scroll_wrap(vec![wrapped.into()])
}

fn disk<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let st = &app.status;
    let tight = st.free_bytes < 3e9;
    let used = if st.total_bytes > 0.0 {
        1.0 - st.free_bytes / st.total_bytes
    } else {
        0.0
    };
    let stat = |label: &str, value: String, caption: String| -> Element<'a, Message> {
        let inner = column![
            ui::ui_text(
                p,
                label.to_string(),
                ui::TEXT_XS,
                iced::font::Weight::Normal,
                Tone::Muted
            ),
            ui::ui_text(
                p,
                value,
                ui::TEXT_XL,
                iced::font::Weight::Bold,
                Tone::Normal
            ),
            ui::wrapping_text(
                p,
                caption,
                ui::TEXT_XS,
                iced::font::Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(2);
        ui::card(p, inner)
    };
    let row1 = row![
        stat(
            "Disk",
            if st.disk_model.is_empty() {
                "–".into()
            } else {
                st.disk_model.clone()
            },
            format!(
                "{} · {}",
                ui::bytes(st.disk_size),
                if st.encrypted {
                    "encrypted"
                } else {
                    "not encrypted"
                }
            )
        ),
        stat(
            "Free space",
            ui::bytes(st.free_bytes),
            if tight {
                "Nearly full: Asima OS may not start".into()
            } else {
                "Enough to start".into()
            }
        ),
        stat(
            "Asima OS versions",
            st.version.clone(),
            if st.previous_version.is_empty() {
                String::new()
            } else {
                format!("Previous: {}", st.previous_version)
            }
        ),
    ]
    .spacing(16);
    let check_body: Vec<Element<'a, Message>> = vec![
        ui::wrapping_text(
            p,
            "The file system, both Asima OS versions (signatures and integrity), the boot files and the free space. Takes a few minutes; nothing is changed.",
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
        ui::button(p, "Check the disk", ButtonKind::Primary, Some(Message::Activate("check"))),
    ];
    let check = ui::titled_card(p, "Check everything", "", "info", None, vec![], check_body);
    let free_body: Vec<Element<'a, Message>> = vec![
        ui::wrapping_text(
            p,
            if st.reserve_bytes > 0.0 {
                format!(
                    "Asima OS keeps {} aside for exactly this moment. Releasing it lets the system start; delete some files afterwards.",
                    ui::bytes(st.reserve_bytes)
                )
            } else {
                "The emergency space is already in use. Delete files, or restore an older snapshot."
                    .into()
            },
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
        ui::button(
            p,
            format!("Release {}", ui::bytes(st.reserve_bytes)),
            if tight {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            if st.reserve_bytes > 0.0 {
                Some(Message::Activate("free-space"))
            } else {
                None
            },
        ),
    ];
    let free = ui::titled_card(
        p,
        "Free emergency space",
        "",
        if tight { "warn" } else { "info" },
        None,
        vec![],
        free_body,
    );
    let repair_body: Vec<Element<'a, Message>> = vec![
        ui::wrapping_text(
            p,
            "Only if the check reports file system errors. A snapshot of your files is taken first when possible.",
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
        ui::button(p, "Repair", ButtonKind::Secondary, Some(Message::Activate("repair"))),
    ];
    let repair = ui::titled_card(
        p,
        "Repair the file system",
        "",
        "warn",
        None,
        vec![],
        repair_body,
    );
    let usage = if st.total_bytes > 0.0 {
        vec![ui::progress(p, used as f32, "accent")]
    } else {
        vec![]
    };
    scroll_wrap(vec![
        row1.into(),
        column(usage).into(),
        check,
        row![free, repair].spacing(20).into(),
    ])
}

fn snapshot_list<'a>(
    p: Palette,
    items: &[crate::model::Snapshot],
    chosen: &str,
    on_pick: fn(String) -> Message,
    update_label: &str,
    daily_label: &str,
    with_size: bool,
) -> Vec<Element<'a, Message>> {
    let mut out: Vec<Element<'a, Message>> = Vec::new();
    for s in items {
        let selected = s.id == chosen;
        let kind = if s.kind == "update" {
            update_label
        } else {
            daily_label
        };
        let sub = if with_size && s.size >= 0.0 {
            format!("{kind} · {} changed since", ui::bytes(s.size))
        } else {
            kind.to_string()
        };
        let label = format!("{} — {}", s.title, sub);
        let id = s.id.clone();
        out.push(option_row(p, label, selected, on_pick(id)));
    }
    if out.is_empty() {
        out.push(ui::ui_text(
            p,
            "There are no snapshots on this disk.",
            ui::TEXT_MD,
            iced::font::Weight::Normal,
            Tone::Muted,
        ));
    }
    out
}

fn option_row<'a>(p: Palette, label: String, selected: bool, msg: Message) -> Element<'a, Message> {
    let content = iced::widget::container(ui::wrapping_text(
        p,
        label,
        ui::TEXT_MD,
        if selected {
            iced::font::Weight::Semibold
        } else {
            iced::font::Weight::Medium
        },
        Tone::Normal,
    ))
    .width(Length::Fill)
    .padding(iced::Padding::from([10.0, 14.0]));
    let bg = if selected {
        p.accent_soft()
    } else {
        p.surface()
    };
    iced::widget::button(content)
        .width(Length::Fill)
        .padding(0)
        .on_press(msg)
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if hovered && !selected {
                    p.surface_hover()
                } else {
                    bg
                })),
                text_color: p.text(),
                border: iced::Border {
                    color: if selected { p.accent() } else { p.border() },
                    width: if selected { 2.0 } else { 1.0 },
                    radius: ui::RADIUS_M.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })
        .into()
}

fn restore<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let list = snapshot_list(
        p,
        &app.snapshots,
        &app.chosen_snapshot,
        Message::Snapshot,
        "Taken before an update",
        "Snapshot of your files",
        true,
    );
    let has = app.snapshots.iter().any(|s| s.id == app.chosen_snapshot);
    let btn = ui::button(
        p,
        "Restore from this snapshot",
        ButtonKind::Primary,
        if has {
            Some(Message::Activate("restore"))
        } else {
            None
        },
    );
    let mut children = list;
    children.push(btn);
    scroll_wrap(vec![page_header(p, "Restore my files", "Your home folder goes back to how it was at the snapshot. Today's files are kept as a snapshot first, so nothing is lost."), column(children).spacing(8).into()])
}

fn settings<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let list = snapshot_list(
        p,
        &app.settings_snapshots,
        &app.chosen_settings,
        Message::SettingsSnapshot,
        "Taken before an update",
        "Taken with the snapshot of your files",
        false,
    );
    let has = app
        .settings_snapshots
        .iter()
        .any(|s| s.id == app.chosen_settings);
    let btn = ui::button(
        p,
        "Bring them back",
        ButtonKind::Primary,
        if has {
            Some(Message::Activate("restore-settings"))
        } else {
            None
        },
    );
    let mut children = list;
    children.push(btn);
    scroll_wrap(vec![page_header(p, "Bring back the settings and accounts", "The system's settings and the accounts go back to how they were at the snapshot: for when signing in or starting stopped working after a change. Your files stay as they are; today's settings are kept as a snapshot first."), column(children).spacing(8).into()])
}

fn page_header<'a>(p: Palette, title: &str, subtitle: &str) -> Element<'a, Message> {
    column![
        ui::title(p, title),
        ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_LG - 1.0,
            iced::font::Weight::Normal,
            Tone::Muted
        ),
    ]
    .spacing(6)
    .into()
}

fn reinstall<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = Vec::new();
    for f in &app.update_files {
        let selected = f.path == app.chosen_file;
        let title = if f.flavour_change {
            format!(
                "Asima OS {} ({})",
                f.version,
                if f.product.is_empty() {
                    "other flavour"
                } else {
                    &f.product
                }
            )
        } else if f.unsigned {
            format!("Asima OS {} (no signature)", f.version)
        } else if !f.foreign.is_empty() {
            format!("{} (built by someone else)", f.version)
        } else {
            format!("Asima OS {}", f.version)
        };
        let mut sub = String::new();
        if f.older {
            sub.push_str("Older than the installed version · ");
        }
        if f.flavour_change {
            sub.push_str("Switches flavour · ");
        }
        sub.push_str(&format!("On {} · {}", f.device, ui::bytes(f.size)));
        let label = format!("{title} — {sub}");
        let path = f.path.clone();
        children.push(option_row(p, label, selected, Message::UpdateFile(path)));
    }
    let current = app.update_files.iter().find(|f| f.path == app.chosen_file);
    if children.is_empty() {
        children.push(ui::banner(
            p,
            "No update file found",
            "Copy a .aosupd update file onto a USB stick on another computer (from the Asima OS website), plug it in here, then look again.",
            "info",
        ));
    }
    if let Some(f) = current {
        let untrusted = !f.foreign.is_empty() || f.unsigned;
        if f.older {
            children.push(ui::banner(
                p,
                format!("This is an older version than the one installed ({})", app.status.version),
                "Your files stay. Settings that a newer version changed may not all work in the older one. Pick the newest file you have if you can.",
                "warn",
            ));
        }
        if f.flavour_change {
            children.push(ui::banner(
                p,
                "This changes the flavour",
                format!(
                    "Installs {} over {}. Your settings are reset on the first start and the old version is removed after it starts well; your files stay.",
                    if f.product.is_empty() { &f.version } else { &f.product },
                    if app.status.version.is_empty() { "the installed flavour" } else { &app.status.version }
                ),
                "warn",
            ));
        }
        if f.unsigned {
            children.push(ui::banner(
                p,
                "This file has no signature or key",
                "Asima OS can't tell who made it. Every part's checksum and the file's structure are still checked. Install it only if you trust where it came from.",
                "warn",
            ));
        }
        if !f.foreign.is_empty() {
            children.push(ui::banner(
                p,
                "This version wasn't made by Asima OS",
                format!("Someone else built and signed it with their own key:\n{}\nInstall it only if you know and trust who made it.", f.signer),
                "warn",
            ));
        }
        if untrusted {
            children.push(trust_row(p, app, f.unsigned));
        }
    }
    if !app.status.encrypted {
        children.push(admin_proof(p, app));
    }
    children.push(ui::banner(
        p,
        "Damaged files and broken keys are refused",
        "Before anything is written, the file's structure and every part's checksum are checked. A key known to be broken is refused.",
        "info",
    ));
    if let Some(f) = current {
        let untrusted = !f.foreign.is_empty() || f.unsigned;
        let ready = (!untrusted || app.trust_checked)
            && (app.status.encrypted
                || (!app.admin_name.is_empty() && !app.admin_password.is_empty()));
        let label = if f.flavour_change {
            format!("Switch to {}", f.version)
        } else if f.older {
            format!("Install Asima OS {}", f.version)
        } else if f.unsigned {
            format!("Install unsigned Asima OS {}", f.version)
        } else {
            format!("Install Asima OS {}", f.version)
        };
        children.push(ui::button(
            p,
            label,
            ButtonKind::Primary,
            if ready {
                Some(Message::Activate("reinstall"))
            } else {
                None
            },
        ));
    }
    scroll_wrap(vec![page_header(p, "Install or reinstall Asima OS", "Writes a fresh copy of Asima OS from an update file. Your files stay; a flavour switch resets the settings and removes the old version."), column(children).spacing(12).into()])
}

fn trust_row<'a>(_p: Palette, app: &App, unsigned: bool) -> Element<'a, Message> {
    let text = if unsigned {
        "I understand this file is unsigned and trust where it came from"
    } else {
        "I know who made it and trust this key"
    };
    iced::widget::checkbox(app.trust_checked)
        .label(text)
        .on_toggle(Message::Trust)
        .text_size(ui::TEXT_MD)
        .font(ui::font())
        .size(20.0)
        .into()
}

fn admin_proof<'a>(p: Palette, app: &App) -> Element<'a, Message> {
    let body: Vec<Element<'a, Message>> = vec![
        ui::wrapping_text(
            p,
            "This disk isn't encrypted, so an administrator of Asima OS on it signs in here first: the name and password used to sign in to the computer.",
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
        row![
            ui::text_input_field(p, "Administrator's username", &app.admin_name, Message::AdminName, false),
            ui::password_field(p, "Password", &app.admin_password, Message::AdminPassword, false),
        ]
        .spacing(16)
        .into(),
    ];
    ui::titled_card(
        p,
        "Show that this computer is yours",
        "",
        "warn",
        None,
        vec![],
        body,
    )
}

fn keys<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let st = &app.status;
    let mut left_actions = vec![ui::pill(
        p,
        if st.secure_boot == "on" {
            "Secure Boot on"
        } else {
            "Secure Boot off"
        },
        if st.secure_boot == "on" {
            "ok"
        } else {
            "neutral"
        },
    )];
    left_actions.push(ui::button(
        p,
        "Approve the Asima OS key",
        ButtonKind::Primary,
        Some(Message::Activate("approve-key")),
    ));
    let left = ui::titled_card(
        p,
        "Approve the Asima OS key again",
        "After a firmware reset the computer can forget the Asima OS key, and Secure Boot then refuses Asima OS. You get a code to type on the blue screen at the next start.",
        "accent",
        None,
        left_actions,
        vec![],
    );
    let mut right_actions = vec![ui::pill(
        p,
        if st.tpm_enrolled { "On" } else { "Off" },
        if st.tpm_enrolled { "ok" } else { "neutral" },
    )];
    right_actions.push(ui::button(
        p,
        if st.locked() {
            "Unlock the disk first"
        } else {
            "Turn off automatic unlock"
        },
        ButtonKind::Secondary,
        if st.tpm_enrolled {
            Some(Message::Activate("remove-tpm"))
        } else {
            None
        },
    ));
    let right = ui::titled_card(
        p,
        "Turn off automatic unlock",
        "If the disk keeps asking for the recovery key, the security chip's unlock may be stale. Turning it off means typing your passphrase at every start, until you set it up again in Asima OS Manager → Security.",
        "warn",
        None,
        right_actions,
        vec![],
    );
    if st.encrypted {
        scroll_wrap(vec![
            page_header(p, "Secure Boot and unlock", "For when the computer refuses to start Asima OS, or the disk no longer unlocks by itself."),
            row![left, right].spacing(20).into(),
        ])
    } else {
        scroll_wrap(vec![
            page_header(p, "Secure Boot and unlock", "For when the computer refuses to start Asima OS, or the disk no longer unlocks by itself."),
            left,
        ])
    }
}

fn reset_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let st = &app.status;
    let keyboard = app.keyboard_label();
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if st.encrypted {
        body.push(ui::password_field(
            p,
            "New disk passphrase (at least 8 characters)",
            &app.reset_pass,
            Message::ResetPass,
            false,
        ));
        body.push(ui::password_field(
            p,
            "Repeat the passphrase",
            &app.reset_repeat,
            Message::ResetRepeat,
            !app.reset_repeat.is_empty() && app.reset_repeat != app.reset_pass,
        ));
        body.push(ui::wrapping_text(
            p,
            format!("Type the new passphrase with the keyboard layout {keyboard}, the one Rescue uses and the computer starts with."),
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut children: Vec<Element<'a, Message>> = Vec::new();
    children.push(ui::titled_card(
        p,
        if st.encrypted { "The fresh system's disk passphrase" } else { "After the reset" },
        if st.encrypted {
            format!("It unlocks the disk at every start, typed with the keyboard layout this computer starts with ({keyboard}); the reset keeps it. A new recovery key is shown at the end. Then Asima OS's set-up asks for your language, keyboard, time zone and account.")
        } else {
            "Asima OS starts with its set-up, which asks for your language, keyboard, time zone and account.".into()
        },
        "accent",
        None,
        vec![],
        body,
    ));
    if !st.encrypted {
        children.push(admin_proof(p, app));
    }
    children.push(ui::banner(p, "This can't be undone", format!("Backups on other drives are not touched. Everything on this disk except Asima OS {} is deleted.", st.version), "error"));
    let ready = if st.encrypted {
        app.reset_pass.chars().count() >= 8 && app.reset_pass == app.reset_repeat
    } else {
        !app.admin_name.is_empty() && !app.admin_password.is_empty()
    };
    children.push(ui::button(
        p,
        "Reset this computer",
        ButtonKind::Danger,
        if ready {
            Some(Message::Activate("factory-reset"))
        } else {
            None
        },
    ));
    scroll_wrap(vec![page_header(p, "Factory reset", &format!("Asima OS {} starts fresh. Every file, app, setting and snapshot on this computer is deleted.", st.version)), column(children).spacing(14).into()])
}

fn wipe<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let st = &app.status;
    let tail = st.serial_tail();
    let hero = ui::card(
        p,
        column![
            ui::ui_text(
                p,
                st.disk_model.clone(),
                ui::TEXT_XL,
                iced::font::Weight::Semibold,
                Tone::Normal
            ),
            ui::wrapping_text(
                p,
                format!(
                    "{} · serial …{} · everything on it is erased",
                    ui::bytes(st.disk_size),
                    tail
                ),
                ui::TEXT_MD,
                iced::font::Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(4),
    );
    let mut rows = vec![ui::heading(p, "How it's erased")];
    if st.encrypted {
        rows.push(ui::list_row(p, "1. The encryption keys are destroyed", "From that moment the data can't be read by anyone, even with the old passphrase or recovery key.", "", "neutral"));
        rows.push(ui::list_row(
            p,
            "2. Every block of the disk is erased",
            "The SSD's own erase command where it has one, so even spare areas are cleared.",
            "",
            "neutral",
        ));
    } else {
        rows.push(ui::list_row(
            p,
            "Every block of the disk is erased",
            "The SSD's own erase command where it has one, so even spare areas are cleared.",
            "",
            "neutral",
        ));
    }
    let how = ui::card(p, column(rows).spacing(4));
    let mut children: Vec<Element<'a, Message>> = vec![
        page_header(p, "Erase the whole disk", "For selling or giving away this computer. Afterwards nothing is left on the disk, not even Asima OS."),
        hero,
        how,
        ui::banner(p, "The computer won't start until an operating system is installed again", "To use it yourself afterwards, install Asima OS from a USB stick.", "warn"),
    ];
    if !st.encrypted {
        children.push(admin_proof(p, app));
    }
    let ready = st.encrypted || (!app.admin_name.is_empty() && !app.admin_password.is_empty());
    children.push(ui::button(
        p,
        "Erase the whole disk",
        ButtonKind::Danger,
        if ready {
            Some(Message::Activate("wipe"))
        } else {
            None
        },
    ));
    scroll_wrap(children)
}

fn job_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let job = &app.job;
    let running = job.state == "running";
    let failed = job.state == "error";
    let done = job.state == "done";
    let subtitle = if running {
        "Please keep the computer switched on.".to_string()
    } else if failed {
        "It stopped before finishing.".to_string()
    } else {
        "Finished.".to_string()
    };
    let heading = if failed {
        "Stopped".to_string()
    } else if done {
        "Done".to_string()
    } else if job.detail.is_empty() {
        "Working…".into()
    } else {
        job.detail.clone()
    };
    let pct = format!("{} %", (job.progress * 100.0).round() as i64);
    let mut card_rows: Vec<Element<'a, Message>> = vec![
        row![
            ui::ui_text(
                p,
                heading,
                ui::TEXT_LG,
                iced::font::Weight::Semibold,
                Tone::Normal
            ),
            Space::new().width(Length::Fill),
            ui::ui_text(
                p,
                pct,
                ui::TEXT_2XL,
                iced::font::Weight::Bold,
                if failed {
                    Tone::Error
                } else if done {
                    Tone::Ok
                } else {
                    Tone::Accent
                }
            ),
        ]
        .align_y(Alignment::Center)
        .into(),
        ui::progress(
            p,
            job.progress as f32,
            if failed {
                "error"
            } else if done {
                "ok"
            } else {
                "accent"
            },
        ),
    ];
    if !job.steps.is_empty() {
        let steps: Vec<ui::Step> = job
            .steps
            .iter()
            .map(|s| ui::Step {
                title: s.title.clone(),
                detail: s.detail.clone(),
                state: s.state.clone(),
            })
            .collect();
        card_rows.push(ui::step_list(p, &steps));
    }
    if !job.message.is_empty() {
        let tone = if failed { "error" } else { "ok" };
        card_rows.push(ui::banner(
            p,
            if failed { "The job stopped" } else { "Result" },
            job.message.clone(),
            tone,
        ));
    }
    if !job.code.is_empty() {
        card_rows.push(ui::banner(
            p,
            "Code for the blue screen",
            format!(
                "At the next start, type {} on the MokManager screen to approve the Asima OS key.",
                job.code
            ),
            "info",
        ));
    }
    if !job.recovery_key.is_empty() {
        card_rows.push(ui::banner(
            p,
            "The disk's new recovery key",
            job.recovery_key.clone(),
            "warn",
        ));
    }
    if failed && !job.details.is_empty() {
        card_rows.push(ui::card(
            p,
            ui::wrapping_text(
                p,
                job.details.clone(),
                ui::TEXT_XS,
                iced::font::Weight::Normal,
                Tone::Muted,
            ),
        ));
    }
    let mut body: Vec<Element<'a, Message>> = vec![ui::card(p, column(card_rows).spacing(14))];
    if done {
        body.push(ui::button(
            p,
            "Back to the tools",
            ButtonKind::Primary,
            Some(Message::Back),
        ));
    }
    scroll_wrap(vec![
        page_header(p, &job.title, &subtitle),
        column(body).spacing(14).into(),
    ])
}

fn confirm_layer<'a>(app: &App, p: Palette, c: &Confirm) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            c.title.clone(),
            ui::TEXT_XL,
            iced::font::Weight::Semibold,
            Tone::Normal,
        ),
        ui::wrapping_text(
            p,
            c.text.clone(),
            ui::TEXT_MD,
            iced::font::Weight::Normal,
            Tone::Muted,
        ),
    ];
    let ok = app.confirm_word_ok();
    if !c.required_word.is_empty() {
        col.push(ui::wrapping_text(
            p,
            format!("Type {} to confirm.", c.required_word),
            ui::TEXT_SM,
            iced::font::Weight::Semibold,
            Tone::Error,
        ));
        col.push(ui::text_input_field(
            p,
            c.required_word.clone(),
            &app.confirm_word,
            Message::ConfirmWord,
            !ok && !app.confirm_word.is_empty(),
        ));
    }
    let mut buttons = row![ui::button(
        p,
        "Cancel",
        ButtonKind::Ghost,
        Some(Message::CloseConfirm)
    )];
    if !c.other_text.is_empty() {
        buttons = buttons.push(ui::button(
            p,
            c.other_text.clone(),
            ButtonKind::Secondary,
            Some(Message::ConfirmOther),
        ));
    }
    buttons = buttons.push(ui::button(
        p,
        c.confirm_text.clone(),
        if c.tone == "error" {
            ButtonKind::Danger
        } else {
            ButtonKind::Primary
        },
        if ok { Some(Message::ConfirmYes) } else { None },
    ));
    let right = iced::widget::container(buttons.spacing(10))
        .width(Length::Fill)
        .align_x(Alignment::End);
    col.push(right.into());
    let card = ui::card(p, column(col).spacing(14).width(Length::Fill));
    let centered = iced::widget::container(card)
        .width(Length::Fixed(560.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    iced::widget::container(centered)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(ui::alpha(p.window(), 0.78))),
            ..iced::widget::container::Style::default()
        })
        .into()
}
