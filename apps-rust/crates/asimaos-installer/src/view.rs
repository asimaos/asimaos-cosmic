//! Asima OS Installer's pages in iced, with Asima UI: Welcome, Disk, Encryption, Summary,
//! Install and Done, plus "Repair this computer" (Disk, what to do, run). Mirrors the Qt/QML
//! pages in apps/asimaos-installer.

use crate::model::{display_version_of, App, Confirm, Page, Requirement, Step};
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::font::Weight;
use iced::widget::{column, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum Message {
    Next,
    Back,
    Go(Page),
    Quit,
    OpenRepair,
    FindRepairDisks,
    PickDisk(String),
    RefreshDisks,
    Encrypt(bool),
    KeyboardPicked(String),
    Passphrase(String),
    PassphraseRepeat(String),
    PickRepairDisk(String),
    RepairPassphrase(String),
    PickRepairStick,
    PickRepairAccount,
    ConfirmWord(String),
    ConfirmCancel,
    ConfirmYes,
    CopyKey,
    SaveKey,
    SaveKeyChosen(Option<PathBuf>),
    Saved(bool),
    Restart,
    DismissToast,
    EngineLine(bool, String),
    EngineExit(bool, i32),
    EngineSpawnError(bool, String),
    ShowDone,
    Tick,
    ScreenshotTick,
    ScreenshotSaved,
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let repairing = app.page.repairing();
    let step_labels: Vec<String> = if repairing {
        vec!["Disk".into(), "What to do".into(), "Repair".into()]
    } else {
        vec![
            "Welcome".into(),
            "Disk".into(),
            "Encryption".into(),
            "Summary".into(),
            "Install".into(),
        ]
    };
    let current = app.page.step_index();
    let finished =
        app.page == Page::Done || (app.page == Page::RepairRun && app.repair.state == "ok");
    let subtitle = if repairing {
        let v = if !app.repair.stick.is_empty() {
            app.repair.stick.as_str()
        } else {
            app.system.version.as_str()
        };
        format!("Repair · {}", display_version_of(v))
    } else if app.demo {
        "Installer · demo".into()
    } else {
        format!("Installer · {}", display_version_of(&app.system.version))
    };
    let footnote = if repairing {
        if app.page == Page::RepairRun && app.repair.state == "working" {
            "Please keep the computer switched on.".to_string()
        } else {
            "Nobody's files are touched.".to_string()
        }
    } else if current < 4 {
        "Nothing on your disks changes until you press Install.".to_string()
    } else if app.page == Page::Done || app.install.state == "done" {
        if app.encrypt {
            "Your disk is encrypted with your passphrase.".into()
        } else {
            "Asima OS is on your disk.".into()
        }
    } else if app.install.state == "error" {
        "Your other disks were not touched.".into()
    } else {
        "Please keep the computer switched on.".into()
    };
    let rail = ui::wizard_rail(
        p,
        "Asima OS",
        subtitle,
        step_labels,
        current,
        finished,
        footnote,
    );
    let page_el: Element<'_, Message> = match app.page {
        Page::Welcome => welcome_page(app, p),
        Page::Disk => disk_page(app, p),
        Page::Encryption => encryption_page(app, p),
        Page::Summary => summary_page(app, p),
        Page::Install => install_page(app, p),
        Page::Done => done_page(app, p),
        Page::RepairDisk => repair_disk_page(app, p),
        Page::RepairChoice => repair_choice_page(app, p),
        Page::RepairRun => repair_run_page(app, p),
    };
    let area = iced::widget::container(page_el)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.window())),
            ..iced::widget::container::Style::default()
        });
    let base: Element<'_, Message> =
        iced::widget::container(row![rail, area].width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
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

fn header<'a>(p: Palette, title: &str, subtitle: &str) -> Element<'a, Message> {
    column![
        ui::title(p, title),
        if subtitle.is_empty() {
            Space::new().height(Length::Fixed(0.0)).into()
        } else {
            ui::wrapping_text(p, subtitle, ui::TEXT_LG - 1.0, Weight::Normal, Tone::Muted)
        },
    ]
    .spacing(8)
    .into()
}

fn wizard_page<'a>(
    p: Palette,
    title: &str,
    subtitle: &str,
    content: Vec<Element<'a, Message>>,
    footer: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = vec![header(p, title, subtitle)];
    col.extend(content);
    let inner = column(col).spacing(20).width(Length::Fill);
    let centered = iced::widget::container(
        iced::widget::container(inner)
            .max_width(880.0)
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 44.0,
                right: 48.0,
                bottom: 40.0,
                left: 48.0,
            }),
    )
    .width(Length::Fill)
    .align_x(Alignment::Center);
    column![
        scrollable(iced::widget::container(centered).width(Length::Fill)).height(Length::Fill),
        footer,
    ]
    .spacing(0)
    .height(Length::Fill)
    .into()
}

fn button<'a>(
    p: Palette,
    label: impl Into<String>,
    kind: ButtonKind,
    enabled: bool,
    msg: Message,
) -> Element<'a, Message> {
    ui::button(p, label, kind, if enabled { Some(msg) } else { None })
}

fn footer_bar<'a>(
    p: Palette,
    left: Vec<Element<'a, Message>>,
    hint: String,
    right: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut bar = row![]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    for el in left {
        bar = bar.push(el);
    }
    if !hint.is_empty() {
        bar = bar.push(ui::ui_text(
            p,
            hint,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    bar = bar.push(Space::new().width(Length::Fill));
    for el in right {
        bar = bar.push(el);
    }
    iced::widget::container(bar)
        .width(Length::Fill)
        .padding(iced::Padding::from([14.0, 24.0]))
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.surface())),
            border: iced::Border {
                color: p.border(),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..iced::widget::container::Style::default()
        })
        .into()
}

fn empty_footer<'a>() -> Element<'a, Message> {
    Space::new().height(Length::Fixed(0.0)).into()
}

fn plain_card<'a>(p: Palette, body: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    ui::card(p, column(body).spacing(8).width(Length::Fill))
}

#[allow(clippy::too_many_arguments)]
fn select_card<'a>(
    p: Palette,
    title: String,
    subtitle: String,
    detail: String,
    selected: bool,
    locked_label: &str,
    disabled_label: &str,
    disabled_reason: &str,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let marker = iced::widget::container(
        text(if selected { "✓" } else { "" })
            .size(13.0)
            .font(ui::bold())
            .color(p.text_on_accent()),
    )
    .width(Length::Fixed(22.0))
    .height(Length::Fixed(22.0))
    .center_x(Length::Fixed(22.0))
    .center_y(Length::Fixed(22.0))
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
            width: 2.0,
            radius: 999.0.into(),
        },
        ..iced::widget::container::Style::default()
    });
    let title_el: Element<'a, Message> =
        ui::ui_text(p, title, ui::TEXT_LG, Weight::Semibold, Tone::Normal);
    let mut top = row![
        marker,
        iced::widget::container(title_el).width(Length::Fill)
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if !locked_label.is_empty() {
        top = top.push(ui::pill(p, locked_label, "accent"));
    }
    if !disabled_label.is_empty() {
        top = top.push(ui::pill(p, disabled_label, "warn"));
    }
    body.push(top.into());
    if !subtitle.is_empty() {
        body.push(ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !detail.is_empty() {
        body.push(ui::wrapping_text(
            p,
            detail,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !disabled_reason.is_empty() {
        body.push(ui::wrapping_text(
            p,
            disabled_reason,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Warn,
        ));
    }
    let inner = iced::widget::container(column(body).spacing(5).width(Length::Fill))
        .padding(16.0)
        .width(Length::Fill);
    let enabled = on_press.is_some();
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
    match on_press {
        Some(m) => b.on_press(m).into(),
        None => b.into(),
    }
}

// ─────────────────────────────────────────────────────────────── welcome

fn welcome_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let feature = |title: &str, body: &str, tone: &'static str| -> Element<'a, Message> {
        ui::titled_card(p, title, body, tone, None, vec![], vec![])
    };
    let cards = row![
        iced::widget::container(feature(
            "Never breaks",
            "Two versions are kept. If an update fails, Asima OS goes back by itself.",
            "accent",
        ))
        .width(Length::Fill),
        iced::widget::container(feature(
            "Private by default",
            "The whole disk is encrypted. System files can't be changed behind your back.",
            "ok",
        ))
        .width(Length::Fill),
        iced::widget::container(feature(
            "Work and play",
            "Developer tools, containers and gaming, ready when you are.",
            "info",
        ))
        .width(Length::Fill),
    ]
    .spacing(16);

    let reqs = app.requirements();
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for chunk in reqs.chunks(2) {
        let mut r = row![].spacing(28).width(Length::Fill);
        for req in chunk {
            r = r.push(iced::widget::container(requirement_row(p, req)).width(Length::Fill));
        }
        if chunk.len() == 1 {
            r = r.push(Space::new().width(Length::Fill));
        }
        rows.push(r.into());
    }
    let computer = ui::titled_card(
        p,
        "This computer",
        "Checked automatically",
        "info",
        None,
        vec![],
        rows,
    );

    let can = app.welcome_can_continue();
    let hint = if can {
        String::new()
    } else {
        "This computer can't run Asima OS yet; see below.".into()
    };
    let footer = footer_bar(
        p,
        vec![
            button(
                p,
                "Try Asima OS first",
                ButtonKind::Ghost,
                true,
                Message::Quit,
            ),
            button(
                p,
                "Repair an installed Asima OS",
                ButtonKind::Ghost,
                true,
                Message::OpenRepair,
            ),
        ],
        hint,
        vec![button(
            p,
            "Install Asima OS",
            ButtonKind::Primary,
            can,
            Message::Next,
        )],
    );
    wizard_page(
        p,
        "Welcome to Asima OS",
        "A secure system that keeps itself working, for work and for play. Installing takes about ten minutes.",
        vec![cards.into(), computer],
        footer,
    )
}

fn requirement_row<'a>(p: Palette, r: &Requirement) -> Element<'a, Message> {
    ui::list_row(
        p,
        r.title.clone(),
        r.detail.clone(),
        r.value.clone(),
        r.tone,
    )
}

// ─────────────────────────────────────────────────────────────── disk

fn disk_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = Vec::new();
    for d in &app.disks {
        let subtitle = [
            ui::bytes(d.size),
            d.transport_label.clone(),
            if d.serial.is_empty() {
                String::new()
            } else {
                format!("serial …{}", tail_chars(&d.serial, 4))
            },
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
        let detail = format!("Contains: {}", d.contents);
        children.push(select_card(
            p,
            d.model.clone(),
            subtitle,
            detail,
            app.disk == d.path,
            "",
            if d.usable { "" } else { d.label.as_str() },
            if d.usable { "" } else { d.reason.as_str() },
            if d.usable {
                Some(Message::PickDisk(d.path.clone()))
            } else {
                None
            },
        ));
    }
    if app.disks.is_empty() {
        children.push(ui::banner(
            p,
            "No disks found",
            "Connect a disk with at least 48 GB, then press Refresh.",
            "error",
        ));
    }
    let chosen = app.chosen_disk();
    if chosen.usable {
        let body = if chosen.contents == "Empty" {
            "This disk looks empty.".to_string()
        } else {
            format!(
                "It contains: {}. Copy anything you need to another disk first.",
                chosen.contents
            )
        };
        children.push(ui::banner(
            p,
            format!("Everything on {} will be erased", chosen.model),
            body,
            "error",
        ));
    }
    children.push(ui::banner(
        p,
        "Want to keep Windows or another system?",
        "Asima OS doesn't share a disk with other systems. Install it on a second disk and choose which one to start in your firmware's boot menu.",
        "info",
    ));
    let footer = footer_bar(
        p,
        vec![
            button(p, "Refresh", ButtonKind::Ghost, true, Message::RefreshDisks),
            button(p, "Back", ButtonKind::Ghost, true, Message::Back),
        ],
        String::new(),
        vec![button(
            p,
            "Continue",
            ButtonKind::Primary,
            chosen.usable,
            Message::Next,
        )],
    );
    wizard_page(
        p,
        "Where should Asima OS go?",
        "Asima OS uses a whole disk. Everything on the disk you choose will be erased.",
        children,
        footer,
    )
}

fn tail_chars(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= n {
        return s.to_string();
    }
    chars[chars.len() - n..].iter().collect()
}

// ─────────────────────────────────────────────────────────────── encryption

fn encryption_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let switch: Element<'a, Message> = iced::widget::checkbox(app.encrypt)
        .label(if app.encrypt { "On" } else { "Off" })
        .on_toggle(Message::Encrypt)
        .text_size(ui::TEXT_MD)
        .font(ui::font())
        .size(20.0)
        .into();
    if !app.encrypt {
        body.push(ui::banner(
            p,
            "Encryption can't be added later",
            "Turning it on afterwards means installing Asima OS again. Everything else works the same without it.",
            "warn",
        ));
    } else {
        let keyboard_titles: Vec<String> = app.keyboards.iter().map(|(_, t)| t.clone()).collect();
        let selected = app
            .keyboards
            .iter()
            .find(|(id, _)| id == &app.keyboard)
            .map(|(_, t)| t.clone())
            .or_else(|| Some(app.keyboard.clone()));
        let kb_row: Element<'a, Message> = row![
            ui::ui_text(
                p,
                "Your keyboard",
                ui::TEXT_MD,
                Weight::Medium,
                Tone::Normal
            ),
            iced::widget::container(ui::dropdown(
                p,
                keyboard_titles,
                selected,
                Message::KeyboardPicked,
            ))
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into();
        body.push(kb_row);
        body.push(ui::password_field(
            p,
            format!(
                "Disk passphrase (at least {} characters)",
                crate::model::MIN_PASSPHRASE
            ),
            &app.passphrase,
            Message::Passphrase,
            false,
        ));
        let score = App::password_strength(&app.passphrase);
        if !app.passphrase.is_empty() {
            let (word, tone) = App::strength_word(score);
            let strength_row: Element<'a, Message> = row![
                iced::widget::container(ui::progress(p, (score as f32 / 4.0).max(0.08), tone,))
                    .width(Length::Fill),
                ui::ui_text(
                    p,
                    word,
                    ui::TEXT_SM,
                    Weight::Semibold,
                    match tone {
                        "error" => Tone::Error,
                        "warn" => Tone::Warn,
                        _ => Tone::Ok,
                    },
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into();
            body.push(strength_row);
        }
        let mismatch = !app.passphrase_repeat.is_empty() && app.passphrase_repeat != app.passphrase;
        body.push(ui::password_field(
            p,
            "Repeat the passphrase",
            &app.passphrase_repeat,
            Message::PassphraseRepeat,
            mismatch,
        ));
        if mismatch {
            body.push(ui::wrapping_text(
                p,
                "The passphrases don't match yet.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Error,
            ));
        } else {
            body.push(ui::wrapping_text(
                p,
                "Tip: a few unrelated words make a passphrase that is long and easy to remember.",
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ));
        }
    }
    let card = ui::titled_card(
        p,
        "Encrypt this disk",
        if app.encrypt {
            "Recommended. Without the passphrase, nobody can read anything on this disk."
        } else {
            "Off: anyone who has this disk can read your files."
        },
        if app.encrypt { "accent" } else { "warn" },
        None,
        vec![switch],
        body,
    );

    let mut children: Vec<Element<'a, Message>> = vec![card];
    if app.encrypt {
        children.push(ui::banner(
            p,
            "Typed with this keyboard at every start",
            "Choose the layout printed on your keyboard. The passphrase is typed with it here and every time the computer starts, whatever keyboard you choose for the desktop later.",
            "info",
        ));
        children.push(ui::banner(
            p,
            "A recovery key is created too",
            "If you ever forget the passphrase, the recovery key unlocks the disk. You'll write it down at the end.",
            "accent",
        ));
        if app.system.tpm {
            children.push(ui::banner(
                p,
                "No typing at every start, if you like",
                "After installing, Asima OS Manager → Security can let this computer's security chip (TPM 2.0) unlock the disk by itself.",
                "info",
            ));
        }
    }
    let ready = app.encryption_ready();
    let footer = footer_bar(
        p,
        vec![button(p, "Back", ButtonKind::Ghost, true, Message::Back)],
        String::new(),
        vec![button(
            p,
            "Continue",
            ButtonKind::Primary,
            ready,
            Message::Next,
        )],
    );
    wizard_page(
        p,
        "Protect your data",
        "Encryption keeps your files private if this computer is lost or stolen. It is on unless you switch it off.",
        children,
        footer,
    )
}

// ─────────────────────────────────────────────────────────────── summary

fn summary_row<'a>(
    p: Palette,
    title: String,
    subtitle: String,
    value: String,
    tone: &'static str,
    change: Page,
) -> Element<'a, Message> {
    let mut left: Vec<Element<'a, Message>> = vec![ui::ui_text(
        p,
        title,
        ui::TEXT_MD,
        Weight::Medium,
        Tone::Normal,
    )];
    if !subtitle.is_empty() {
        left.push(ui::wrapping_text(
            p,
            subtitle,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut r = row![
        iced::widget::container(column(left).spacing(2).width(Length::Fill)).width(Length::Fill)
    ]
    .spacing(16)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if !value.is_empty() {
        r = r.push(ui::ui_text(
            p,
            value,
            ui::TEXT_SM,
            Weight::Semibold,
            match tone {
                "error" => Tone::Error,
                "warn" => Tone::Warn,
                _ => Tone::Muted,
            },
        ));
    }
    r = r.push(button(
        p,
        "Change",
        ButtonKind::Ghost,
        true,
        Message::Go(change),
    ));
    iced::widget::container(r)
        .padding(iced::Padding::from([12.0, 0.0]))
        .width(Length::Fill)
        .into()
}

fn summary_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let d = app.chosen_disk();
    let disk_sub = format!(
        "{}  ·  {}  ·  contains {}",
        d.model,
        ui::bytes(d.size),
        d.contents
    );
    let enc_sub = if !app.encrypt {
        "Off: the disk is not encrypted".to_string()
    } else {
        format!(
            "On · its passphrase, typed with {} · recovery key",
            app.keyboard_title(&app.keyboard)
        )
    };
    let card = plain_card(
        p,
        vec![
            summary_row(
                p,
                "Disk".into(),
                disk_sub,
                "Will be erased".into(),
                "error",
                Page::Disk,
            ),
            ui::gap(0.0),
            summary_row(
                p,
                "Encryption".into(),
                enc_sub,
                if app.encrypt {
                    String::new()
                } else {
                    "Not encrypted".into()
                },
                if app.encrypt { "neutral" } else { "warn" },
                Page::Encryption,
            ),
        ],
    );
    let children = vec![
        card,
        ui::banner(
            p,
            "At the first start",
            "Asima OS asks for your language, keyboard, time zone, computer name and account, before anyone signs in.",
            "accent",
        ),
        ui::banner(
            p,
            "Afterwards",
            if app.encrypt {
                "Asima OS Manager → Security sets up Secure Boot and, if you like, lets this computer unlock the disk by itself."
            } else {
                "Asima OS Manager → Security sets up Secure Boot."
            },
            "info",
        ),
    ];
    let valid = app.chosen_disk().usable && app.encryption_ready();
    let hint = if !app.encryption_ready() {
        "Set a disk passphrase first".to_string()
    } else {
        String::new()
    };
    let footer = footer_bar(
        p,
        vec![button(p, "Back", ButtonKind::Ghost, true, Message::Back)],
        hint,
        vec![button(
            p,
            "Erase and install",
            ButtonKind::Danger,
            valid,
            Message::Next,
        )],
    );
    wizard_page(
        p,
        "Ready to install",
        "Check your choices. Nothing on your disks changes until you press Erase and install.",
        children,
        footer,
    )
}

// ─────────────────────────────────────────────────────────────── install

struct Tip {
    glyph: &'static str,
    tone: &'static str,
    title: &'static str,
    text: &'static str,
}

const TIPS: [Tip; 4] = [
    Tip {
        glyph: "↺",
        tone: "accent",
        title: "Two versions, always",
        text: "Every update keeps the previous version. If one fails to start, Asima OS goes back by itself.",
    },
    Tip {
        glyph: "◷",
        tone: "info",
        title: "Snapshots every night",
        text: "Deleted a file by mistake? Yesterday's copy is in Asima OS Manager under Snapshots.",
    },
    Tip {
        glyph: "✓",
        tone: "ok",
        title: "Locked down, not locked in",
        text: "System files are verified on every read, while apps, containers and VMs stay yours to install.",
    },
    Tip {
        glyph: "▶",
        tone: "info",
        title: "Ready to play",
        text: "Asima App Center installs Steam, Heroic or Lutris. Your graphics drivers are already set up.",
    },
];

fn to_ui_steps(steps: &[Step]) -> Vec<ui::Step> {
    steps
        .iter()
        .map(|s| ui::Step {
            title: s.title.clone(),
            detail: s.detail.clone(),
            state: s.state.clone(),
        })
        .collect()
}

fn install_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let job = &app.install;
    let failed = job.state == "error";
    let progress = job.progress;
    let title = if failed {
        "The installation stopped"
    } else {
        "Installing Asima OS"
    };
    let subtitle = if failed {
        "Your other disks were not touched.".to_string()
    } else {
        "This takes five to ten minutes. You can watch, or take a short break.".to_string()
    };
    let heading_text = if failed {
        "Stopped"
    } else if progress >= 1.0 {
        "Done"
    } else {
        "Installing…"
    };
    let pct = format!("{} %", (progress * 100.0).round() as i32);
    let top = row![
        iced::widget::container(
            column![
                ui::ui_text(p, heading_text, ui::TEXT_LG, Weight::Semibold, Tone::Normal),
                ui::ui_text(
                    p,
                    job.detail.clone(),
                    ui::TEXT_SM,
                    Weight::Normal,
                    Tone::Muted
                ),
            ]
            .spacing(2)
            .width(Length::Fill)
        )
        .width(Length::Fill),
        ui::ui_text(
            p,
            pct,
            ui::TEXT_2XL,
            Weight::Bold,
            if failed { Tone::Error } else { Tone::Accent },
        ),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let mut card_body: Vec<Element<'a, Message>> = vec![
        top.into(),
        ui::progress(p, progress as f32, if failed { "error" } else { "accent" }),
        ui::step_list(p, &to_ui_steps(&job.steps)),
    ];
    if failed {
        card_body.push(ui::banner(p, "What happened", job.error.clone(), "error"));
    }
    let card = ui::card(p, column(card_body).spacing(16).width(Length::Fill));

    let mut children: Vec<Element<'a, Message>> = vec![card];
    if !failed {
        let tip = &TIPS[app.tip % TIPS.len()];
        let mut tip_row: iced::widget::Row<'a, Message> =
            row![ui::icon_tile(p, tip.glyph, tip.tone)]
                .spacing(16)
                .align_y(Alignment::Start)
                .width(Length::Fill);
        tip_row = tip_row.push(
            column![
                ui::ui_text(
                    p,
                    "Did you know?",
                    ui::TEXT_XS,
                    Weight::Semibold,
                    Tone::Subtle
                ),
                ui::ui_text(p, tip.title, ui::TEXT_LG, Weight::Semibold, Tone::Normal),
                ui::wrapping_text(p, tip.text, ui::TEXT_MD, Weight::Normal, Tone::Muted),
            ]
            .spacing(4)
            .width(Length::Fill),
        );
        let mut dots: iced::widget::Row<'a, Message> = row![].spacing(6);
        for i in 0..TIPS.len() {
            let active = i == app.tip % TIPS.len();
            let dot = iced::widget::container(Space::new().height(6.0))
                .width(Length::Fixed(if active { 18.0 } else { 6.0 }))
                .style(move |_| iced::widget::container::Style {
                    background: Some(iced::Background::Color(if active {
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
            dots = dots.push(dot);
        }
        let tip_row_el: Element<'a, Message> = tip_row.into();
        let dots_el: Element<'a, Message> = iced::widget::container(dots)
            .width(Length::Fill)
            .align_x(Alignment::End)
            .into();
        let tip_card = ui::card(
            p,
            column![tip_row_el, dots_el].spacing(8).width(Length::Fill),
        );
        children.push(tip_card);
    }
    let footer: Element<'a, Message> = if failed {
        footer_bar(
            p,
            vec![button(
                p,
                "Back to summary",
                ButtonKind::Ghost,
                true,
                Message::Go(Page::Summary),
            )],
            String::new(),
            vec![button(
                p,
                "Try again",
                ButtonKind::Primary,
                true,
                Message::Next,
            )],
        )
    } else {
        empty_footer()
    };
    wizard_page(p, title, &subtitle, children, footer)
}

// ─────────────────────────────────────────────────────────────── done

fn done_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let key = app.install.recovery_key.clone();
    let fake_key = app.demo || app.install.dry_run;
    let mut children: Vec<Element<'a, Message>> = Vec::new();
    if app.encrypt {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        let groups: Vec<&str> = if key.is_empty() {
            Vec::new()
        } else {
            key.split('-').collect()
        };
        let mut grid_rows: Vec<Element<'a, Message>> = Vec::new();
        for chunk in groups.chunks(4) {
            let mut r = row![].spacing(26).align_y(Alignment::Center);
            for g in chunk {
                r = r.push(
                    text(g.to_string())
                        .size(22.0)
                        .font(ui::mono())
                        .color(p.text()),
                );
            }
            grid_rows.push(
                iced::widget::container(r)
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
                    .into(),
            );
        }
        let key_box = iced::widget::container(
            iced::widget::container(column(grid_rows).spacing(14).width(Length::Fill))
                .padding(20.0)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.surface_alt())),
            border: iced::Border {
                color: p.border(),
                width: 1.0,
                radius: (ui::RADIUS_L - 2.0).into(),
            },
            ..iced::widget::container::Style::default()
        });
        body.push(key_box.into());
        body.push(
            row![
                button(
                    p,
                    "Copy",
                    ButtonKind::Secondary,
                    !key.is_empty(),
                    Message::CopyKey
                ),
                button(
                    p,
                    "Save to a file…",
                    ButtonKind::Secondary,
                    !key.is_empty(),
                    Message::SaveKey,
                ),
            ]
            .spacing(10)
            .into(),
        );
        body.push(
            iced::widget::container(Space::new().height(1.0))
                .width(Length::Fill)
                .style(move |_| iced::widget::container::Style {
                    background: Some(iced::Background::Color(p.border())),
                    ..iced::widget::container::Style::default()
                })
                .into(),
        );
        let saved = iced::widget::checkbox(app.saved_key)
            .label("I have saved my recovery key somewhere safe")
            .on_toggle(Message::Saved)
            .text_size(ui::TEXT_MD)
            .font(ui::font())
            .size(20.0);
        body.push(saved.into());
        let mut actions: Vec<Element<'a, Message>> = Vec::new();
        if fake_key {
            actions.push(ui::pill(p, "Demo key, not real", "warn"));
        }
        let card = ui::titled_card(
            p,
            "Your recovery key",
            "If you ever forget your passphrase, this key unlocks your disk. It is shown only now: write it down, or save it somewhere other than this computer.",
            "accent",
            None,
            actions,
            body,
        );
        children.push(card);
    }
    children.push(ui::banner(
        p,
        "Remove the USB stick",
        if app.encrypt {
            "Take out the USB stick when the screen goes dark. Asima OS then starts from your disk, asks for your passphrase, and sets itself up with you: language, keyboard, time zone and your account."
        } else {
            "Take out the USB stick when the screen goes dark. Asima OS then starts from your disk and sets itself up with you: language, keyboard, time zone and your account."
        },
        "info",
    ));
    let ready = !app.encrypt || app.saved_key;
    let hint = if !app.encrypt || app.saved_key {
        String::new()
    } else {
        "Save your recovery key first".to_string()
    };
    let footer = footer_bar(
        p,
        vec![],
        hint,
        vec![button(
            p,
            "Restart now",
            ButtonKind::Primary,
            ready,
            Message::Restart,
        )],
    );
    wizard_page(
        p,
        "Asima OS is installed",
        if app.encrypt {
            "One last, important step: keep your recovery key safe."
        } else {
            "Restart, and your new system is ready."
        },
        children,
        footer,
    )
}

// ─────────────────────────────────────────────────────────────── repair

fn repair_disk_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let r = &app.repair;
    let looking = r.phase == "disks" && r.state == "working";
    let opening = r.phase == "probe" && r.state == "working";
    let chosen = r.disks.iter().find(|d| d.path == app.repair_disk).cloned();
    let mut children: Vec<Element<'a, Message>> = Vec::new();
    if looking {
        children.push(
            row![ui::ui_text(
                p,
                "Looking for Asima OS on this computer's disks…",
                ui::TEXT_MD,
                Weight::Normal,
                Tone::Muted,
            )]
            .into(),
        );
    }
    for d in &r.disks {
        let subtitle = [d.path.clone(), d.size.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        let detail = if d.encrypted {
            "Encrypted: it opens with its passphrase or recovery key".into()
        } else {
            "Not encrypted".into()
        };
        children.push(select_card(
            p,
            if d.model.is_empty() {
                d.path.clone()
            } else {
                d.model.clone()
            },
            subtitle,
            detail,
            app.repair_disk == d.path,
            "",
            "",
            "",
            Some(Message::PickRepairDisk(d.path.clone())),
        ));
    }
    if r.phase == "disks" && r.state == "ok" && r.disks.is_empty() {
        children.push(ui::banner(
            p,
            "No disk with Asima OS was found",
            "Connect the disk Asima OS is on, then look again. To start afresh, install Asima OS instead.",
            "warn",
        ));
        children.push(
            row![button(
                p,
                "Look again",
                ButtonKind::Ghost,
                true,
                Message::FindRepairDisks,
            )]
            .into(),
        );
    }
    let encrypted = chosen.as_ref().map(|d| d.encrypted).unwrap_or(false);
    if encrypted {
        children.push(ui::ui_text(
            p,
            "Passphrase or recovery key",
            ui::TEXT_SM,
            Weight::Semibold,
            Tone::Normal,
        ));
        children.push(ui::password_field(
            p,
            "The disk's passphrase, or its recovery key",
            &app.repair_passphrase,
            Message::RepairPassphrase,
            false,
        ));
        children.push(ui::wrapping_text(
            p,
            "The keyboard layout here is the USB stick's; a recovery key is typed the same on every layout.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if (r.phase == "probe" || r.phase == "disks") && r.state == "error" {
        children.push(ui::banner(
            p,
            "The disk could not be opened",
            r.message.clone(),
            "error",
        ));
    }
    let can = chosen.is_some() && !opening && (!encrypted || !app.repair_passphrase.is_empty());
    let footer = footer_bar(
        p,
        vec![button(p, "Back", ButtonKind::Ghost, true, Message::Back)],
        String::new(),
        vec![button(
            p,
            if opening { "Opening…" } else { "Continue" },
            ButtonKind::Primary,
            can,
            Message::Next,
        )],
    );
    wizard_page(
        p,
        "Repair this computer",
        "Asima OS starts again, and nobody's files are touched. Choose the disk Asima OS is on.",
        children,
        footer,
    )
}

fn compare_versions(a: &str, b: &str) -> i32 {
    let x: Vec<i64> = a.split('.').map(|v| v.parse().unwrap_or(0)).collect();
    let y: Vec<i64> = b.split('.').map(|v| v.parse().unwrap_or(0)).collect();
    let n = x.len().max(y.len());
    for i in 0..n {
        let xv = x.get(i).copied().unwrap_or(0);
        let yv = y.get(i).copied().unwrap_or(0);
        if xv != yv {
            return if xv < yv { -1 } else { 1 };
        }
    }
    0
}

fn repair_choice_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let probe = app.repair.probe.clone().unwrap_or_default();
    let versions = &probe.versions;
    let newest = versions.first().cloned().unwrap_or_default();
    let stick = if !probe.stick.is_empty() {
        probe.stick.clone()
    } else {
        app.repair.stick.clone()
    };
    let must_install = versions.is_empty();
    let stick_vs_disk = if newest.is_empty() {
        1
    } else {
        compare_versions(&stick, &newest)
    };
    let versions_text = if versions.is_empty() {
        "None that can start".to_string()
    } else {
        versions
            .iter()
            .map(|v| display_version_of(v))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let settings_text = if probe.settings.is_empty() {
        "Not known".to_string()
    } else {
        format!("Asima OS {}", display_version_of(&probe.settings))
    };
    let snapshot_text = if probe.snapshot.is_empty() {
        "None".to_string()
    } else {
        probe.snapshot.clone()
    };
    let disk_card = ui::titled_card(
        p,
        "On this disk",
        "",
        "neutral",
        None,
        vec![],
        vec![
            ui::list_row(
                p,
                "Versions of Asima OS",
                "",
                versions_text,
                if versions.is_empty() { "warn" } else { "ok" },
            ),
            ui::list_row(p, "Settings come from", "", settings_text, "neutral"),
            ui::list_row(
                p,
                "Newest snapshot of the settings and accounts",
                "",
                snapshot_text,
                "neutral",
            ),
        ],
    );
    let startup = select_card(
        p,
        "Put back the start-up".into(),
        String::new(),
        "The boot partition is checked; the boot loader, each version's boot image, Asima Rescue and the start menu are written again.".into(),
        true,
        "",
        "",
        "",
        None,
    );
    let stick_detail = if must_install {
        "No version on this disk can start, so this one is installed. Files and settings stay."
            .to_string()
    } else if stick_vs_disk > 0 {
        format!(
            "Newer than {} on the disk: it becomes the version that starts, with {} as its backup. Files and settings stay, and its first start brings the settings up to date.",
            display_version_of(&newest),
            display_version_of(&newest)
        )
    } else if stick_vs_disk == 0 {
        "The same version as on the disk: a fresh copy of it. Files and settings stay.".to_string()
    } else {
        format!(
            "Older than {} on the disk: going back. Files stay; settings a newer version changed may need Reset settings afterwards (Asima OS Manager → System changes).",
            display_version_of(&newest)
        )
    };
    let stick_card = select_card(
        p,
        format!(
            "Install Asima OS {} from this USB stick",
            display_version_of(&stick)
        ),
        String::new(),
        stick_detail,
        app.repair_install_stick,
        if must_install { "Needed" } else { "" },
        "",
        "",
        if must_install {
            None
        } else {
            Some(Message::PickRepairStick)
        },
    );
    let snapshot_missing = probe.snapshot.is_empty();
    let account_card = select_card(
        p,
        "Bring back the settings and accounts".into(),
        String::new(),
        format!(
            "As they were in the newest snapshot ({}, UTC). The ones there now are kept aside on the disk, not deleted.",
            probe.snapshot
        ),
        app.repair_restore_account,
        "",
        "",
        if snapshot_missing {
            "There is no snapshot of the settings and accounts on this disk."
        } else {
            ""
        },
        if snapshot_missing {
            None
        } else {
            Some(Message::PickRepairAccount)
        },
    );
    let footer = footer_bar(
        p,
        vec![button(p, "Back", ButtonKind::Ghost, true, Message::Back)],
        String::new(),
        vec![button(
            p,
            "Repair",
            ButtonKind::Primary,
            true,
            Message::Next,
        )],
    );
    wizard_page(
        p,
        "What should the repair do?",
        &format!(
            "Asima OS on {}. Your files stay as they are, whatever you choose.",
            app.repair_disk
        ),
        vec![disk_card, startup, stick_card, account_card],
        footer,
    )
}

fn repair_run_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let r = &app.repair;
    let failed = r.state == "error";
    let done = r.state == "ok";
    let title = if failed {
        "The repair stopped"
    } else if done {
        "Asima OS is repaired"
    } else {
        "Repairing Asima OS"
    };
    let subtitle = if failed {
        "Your files were not touched.".to_string()
    } else if done {
        format!(
            "Asima OS {} starts again. Take out the USB stick and restart.",
            display_version_of(&r.version)
        )
    } else {
        "This takes a minute, or a few when this USB stick's version is installed.".to_string()
    };
    let card = ui::card(p, ui::step_list(p, &to_ui_steps(&r.steps)));
    let mut children: Vec<Element<'a, Message>> = vec![card];
    if failed {
        children.push(ui::banner(p, "What happened", r.message.clone(), "error"));
    }
    if !r.log.is_empty() {
        children.push(ui::titled_card(
            p,
            "Details",
            "",
            "neutral",
            None,
            vec![],
            vec![ui::wrapping_text(
                p,
                r.log.join("\n"),
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            )],
        ));
    }
    let footer: Element<'a, Message> = if failed {
        footer_bar(
            p,
            vec![button(
                p,
                "Back to the choices",
                ButtonKind::Ghost,
                true,
                Message::Go(Page::RepairChoice),
            )],
            String::new(),
            vec![button(
                p,
                "Try again",
                ButtonKind::Primary,
                true,
                Message::Next,
            )],
        )
    } else if done {
        footer_bar(
            p,
            vec![],
            String::new(),
            vec![button(
                p,
                "Restart",
                ButtonKind::Primary,
                true,
                Message::Restart,
            )],
        )
    } else {
        empty_footer()
    };
    wizard_page(p, title, &subtitle, children, footer)
}

// ─────────────────────────────────────────────────────────────── overlays

fn confirm_layer<'a>(app: &App, p: Palette, c: &Confirm) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = vec![
        ui::ui_text(
            p,
            c.title.clone(),
            ui::TEXT_XL,
            Weight::Semibold,
            Tone::Normal,
        ),
        ui::wrapping_text(p, c.text.clone(), ui::TEXT_MD, Weight::Normal, Tone::Muted),
    ];
    let ok = c.required_word.is_empty() || app.confirm_word == c.required_word;
    if !c.required_word.is_empty() {
        col.push(ui::wrapping_text(
            p,
            format!("Type {} to confirm.", c.required_word),
            ui::TEXT_SM,
            Weight::Semibold,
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
    let buttons = row![
        button(p, "Cancel", ButtonKind::Ghost, true, Message::ConfirmCancel),
        button(
            p,
            c.confirm_text.clone(),
            if c.tone == "error" {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
            ok,
            Message::ConfirmYes,
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    col.push(
        iced::widget::container(buttons)
            .width(Length::Fill)
            .align_x(Alignment::End)
            .into(),
    );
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

fn toast_layer<'a>(p: Palette, msg: &str, tone: &str) -> Element<'a, Message> {
    let tone = match tone {
        "ok" => "ok",
        "warn" => "warn",
        "error" => "error",
        _ => "info",
    };
    let card = ui::banner(p, msg.to_string(), String::new(), tone);
    iced::widget::container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .padding(24)
        .into()
}
