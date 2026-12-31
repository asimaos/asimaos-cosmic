//! Initial Setup's pages in iced, with Asima UI: Language and keyboard, Account, Ready to start
//! (as apps/asimaos-setup's Main.qml / LanguagePage.qml / AccountPage.qml / FinishPage.qml).

use crate::model::{App, Page, ProgressState, MIN_PASSWORD};
use asimaos_ui as ui;
use asimaos_ui::{Palette, Tone};
use iced::widget::{column, row, scrollable, text, Row, Space};
use iced::{Alignment, Element, Length};

#[derive(Debug, Clone)]
pub enum Message {
    LanguageSearch(String),
    PickLanguage(String),
    KeyboardPicked(String),
    TimezoneSearch(String),
    PickTimezone(String),
    FullName(String),
    Username(String),
    Hostname(String),
    Password(String),
    PasswordRepeat(String),
    Next,
    Back,
    Finish,
    Progress(&'static str, String, String),
    QuitNow,
    ScreenshotTick,
    ScreenshotSaved,
    Tick,
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let steps = vec![
        "Language".to_string(),
        "Account".to_string(),
        "Finish".to_string(),
    ];
    let rail = ui::wizard_rail(
        p,
        "Asima OS",
        "Initial Setup",
        steps,
        app.page.index(),
        app.progress.state == ProgressState::Done,
        "Everything here can be changed later in Settings.",
    );
    let content: Element<'_, Message> = match app.page {
        Page::Language => language_page(app, p),
        Page::Account => account_page(app, p),
        Page::Finish => finish_page(app, p),
    };
    let area = iced::widget::container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(p.window())),
            ..iced::widget::container::Style::default()
        });
    iced::widget::container(
        Row::new()
            .width(Length::Fill)
            .height(Length::Fill)
            .push(rail)
            .push(area),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn header<'a>(p: Palette, title: &str, subtitle: &str) -> Element<'a, Message> {
    column![
        ui::title(p, title),
        if subtitle.is_empty() {
            Space::new().height(Length::Fixed(0.0)).into()
        } else {
            ui::wrapping_text(
                p,
                subtitle,
                ui::TEXT_LG - 1.0,
                iced::font::Weight::Normal,
                Tone::Muted,
            )
        },
    ]
    .spacing(8)
    .into()
}

/// The page wrapper: scrollable content (max 880 px) and the fixed footer bar.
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
                top: 52.0,
                right: 48.0,
                bottom: 48.0,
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

fn language_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let languages: Vec<Element<'a, Message>> = {
        let list = app.filtered_languages();
        let shown: Vec<&crate::model::Choice> = list.into_iter().take(200).collect();
        let mut rows: Vec<Element<'a, Message>> = shown
            .iter()
            .map(|c| {
                let selected = c.id == app.language;
                let label = if c.subtitle.is_empty() {
                    c.title.clone()
                } else {
                    format!("{} · {}", c.title, c.subtitle)
                };
                option_row(p, label, selected, Message::PickLanguage(c.id.clone()))
            })
            .collect();
        if rows.is_empty() {
            rows.push(ui::ui_text(
                p,
                "No language matches.",
                ui::TEXT_SM,
                iced::font::Weight::Normal,
                Tone::Muted,
            ));
        }
        rows
    };
    let language_card = ui::titled_card(
        p,
        "Language",
        "",
        "accent",
        None,
        vec![],
        vec![
            ui::text_input_field(
                p,
                "Search languages",
                &app.language_search,
                Message::LanguageSearch,
                false,
            ),
            iced::widget::container(scrollable(column(languages).spacing(2)))
                .height(Length::Fixed(342.0))
                .width(Length::Fill)
                .into(),
        ],
    );

    let keyboard_options: Vec<String> = app.keyboards.iter().map(|k| k.title.clone()).collect();
    let keyboard_selected = app
        .keyboards
        .iter()
        .find(|k| k.id == app.keyboard)
        .map(|k| k.title.clone());
    let keyboard_card = ui::titled_card(
        p,
        "Keyboard",
        "",
        "accent",
        None,
        vec![],
        vec![
            ui::dropdown(
                p,
                keyboard_options,
                keyboard_selected,
                Message::KeyboardPicked,
            ),
            ui::text_input_field(
                p,
                "Type here to test your keyboard",
                "",
                |_| Message::Tick,
                false,
            ),
            ui::ui_text(
                p,
                format!("{} — {}", app.keyboard, app.keyboard_info()),
                ui::TEXT_XS,
                iced::font::Weight::Normal,
                Tone::Muted,
            ),
        ],
    );

    let tz_rows: Vec<Element<'a, Message>> = {
        let list = app.filtered_timezones();
        let shown: Vec<&crate::model::Choice> = list.into_iter().take(500).collect();
        shown
            .iter()
            .map(|c| {
                let selected = c.id == app.timezone;
                let label = if c.subtitle.is_empty() {
                    c.title.clone()
                } else {
                    format!("{} · {}", c.title, c.subtitle)
                };
                option_row(p, label, selected, Message::PickTimezone(c.id.clone()))
            })
            .collect()
    };
    let (tz_title, _) = app.timezone_info();
    let timezone_card = ui::titled_card(
        p,
        "Time zone",
        "",
        "accent",
        None,
        vec![],
        vec![
            ui::text_input_field(
                p,
                "Search a city or country",
                &app.timezone_search,
                Message::TimezoneSearch,
                false,
            ),
            iced::widget::container(scrollable(column(tz_rows).spacing(2)))
                .height(Length::Fixed(150.0))
                .width(Length::Fill)
                .into(),
            ui::ui_text(
                p,
                format!(
                    "{tz_title}: it's {} there now",
                    crate::tz::local_time(&app.timezone)
                ),
                ui::TEXT_SM,
                iced::font::Weight::Normal,
                Tone::Muted,
            ),
        ],
    );

    let right = column![keyboard_card, timezone_card].spacing(20);
    let grid = row![language_card, right].spacing(20);
    let footer = ui::wizard_footer(p, None, "", "Continue", Some(Message::Next));
    wizard_page(
        p,
        "Language and keyboard",
        "Choose the language for Asima OS, how your keyboard is laid out, and where you are.",
        vec![grid.into()],
        footer,
    )
}

fn option_row<'a>(p: Palette, label: String, selected: bool, msg: Message) -> Element<'a, Message> {
    let text_el = text(label)
        .size(ui::TEXT_MD)
        .font(if selected {
            iced::Font {
                weight: iced::font::Weight::Semibold,
                ..ui::font()
            }
        } else {
            iced::Font {
                weight: iced::font::Weight::Medium,
                ..ui::font()
            }
        })
        .color(p.text());
    let content = iced::widget::container(text_el)
        .width(Length::Fill)
        .padding(iced::Padding::from([6.0, 10.0]));
    let bg = if selected {
        p.accent_soft()
    } else {
        iced::Color::TRANSPARENT
    };
    let b = iced::widget::button(content)
        .width(Length::Fill)
        .padding(0)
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
                    radius: ui::RADIUS_S.into(),
                    ..iced::Border::default()
                },
                ..iced::widget::button::Style::default()
            }
        });
    b.on_press(msg).into()
}

fn account_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let name_problem = app.username_problem(&app.username);
    let host_problem = app.hostname_problem(&app.hostname);
    let matches = app.password == app.password_repeat;

    let full = ui::text_input_field(p, "e.g. Asha Roy", &app.full_name, Message::FullName, false);
    let user = ui::text_input_field(
        p,
        "e.g. asha",
        &app.username,
        Message::Username,
        !app.username.is_empty() && !name_problem.is_empty(),
    );
    let name_hint = if !app.username.is_empty() && !name_problem.is_empty() {
        name_problem.clone()
    } else {
        format!(
            "Used to sign in and for your home folder (/home/{}).",
            if app.username.is_empty() {
                "…"
            } else {
                &app.username
            }
        )
    };
    let pass = ui::password_field(
        p,
        format!("Password (at least {MIN_PASSWORD} characters)"),
        &app.password,
        Message::Password,
        false,
    );
    let repeat = ui::password_field(
        p,
        "Repeat the password",
        &app.password_repeat,
        Message::PasswordRepeat,
        !app.password_repeat.is_empty() && !matches,
    );
    let pass_hint = if !app.password_repeat.is_empty() && !matches {
        "The passwords don't match yet.".to_string()
    } else {
        "You'll use it to sign in and to approve changes to the system.".to_string()
    };
    let account_body: Vec<Element<'a, Message>> = vec![
        row![
            column![
                ui::ui_text(
                    p,
                    "Your name",
                    ui::TEXT_SM,
                    iced::font::Weight::Semibold,
                    Tone::Normal
                ),
                full
            ]
            .spacing(6),
            column![
                ui::ui_text(
                    p,
                    "Username",
                    ui::TEXT_SM,
                    iced::font::Weight::Semibold,
                    Tone::Normal
                ),
                user
            ]
            .spacing(6),
        ]
        .spacing(16)
        .into(),
        ui::wrapping_text(
            p,
            name_hint,
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            if !name_problem.is_empty() && !app.username.is_empty() {
                Tone::Error
            } else {
                Tone::Muted
            },
        ),
        row![pass, repeat].spacing(16).into(),
        ui::wrapping_text(
            p,
            pass_hint,
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            if !matches && !app.password_repeat.is_empty() {
                Tone::Error
            } else {
                Tone::Muted
            },
        ),
    ];
    let account_card = ui::titled_card(p, "Your account", "", "accent", None, vec![], account_body);

    let host = ui::text_input_field(
        p,
        "computer name",
        &app.hostname,
        Message::Hostname,
        !host_problem.is_empty(),
    );
    let host_body: Vec<Element<'a, Message>> = vec![
        host,
        if host_problem.is_empty() {
            Space::new().height(Length::Fixed(0.0)).into()
        } else {
            ui::ui_text(
                p,
                host_problem,
                ui::TEXT_SM,
                iced::font::Weight::Normal,
                Tone::Error,
            )
        },
    ];
    let host_card = ui::titled_card(
        p,
        "Computer name",
        "How this computer appears to your phone, on your network and in Bluetooth.",
        "info",
        None,
        vec![],
        host_body,
    );

    let hint = if app.full_name.trim().is_empty() {
        "Enter your name".to_string()
    } else if app.password.chars().count() < MIN_PASSWORD {
        "Choose a password".to_string()
    } else {
        String::new()
    };
    let footer = ui::wizard_footer(
        p,
        Some(Message::Back),
        hint,
        "Continue",
        if app.account_ok() {
            Some(Message::Next)
        } else {
            None
        },
    );
    wizard_page(
        p,
        "Who will use this computer?",
        "Your account is the computer's administrator. You can add more people later in Settings.",
        vec![account_card, host_card],
        footer,
    )
}

fn finish_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let state = app.progress.state.clone();
    let working = state == ProgressState::Working;
    let done = state == ProgressState::Done;
    let title = if done {
        "Asima OS is ready"
    } else {
        "Ready to start"
    };
    let subtitle = if done {
        "Sign in with your password on the next screen."
    } else {
        "Asima OS sets this up now; it takes a few seconds."
    };
    let (tz_title, _) = app.timezone_info();
    let mut rows: Vec<Element<'a, Message>> = vec![
        ui::list_row(p, "Language", "", app.language_info(), "neutral"),
        ui::list_row(p, "Keyboard", "", app.keyboard_info(), "neutral"),
        ui::list_row(p, "Time zone", "", tz_title, "neutral"),
        ui::list_row(
            p,
            "Account",
            "",
            format!("{} ({})", app.full_name, app.username),
            "neutral",
        ),
        ui::list_row(p, "Computer name", "", app.hostname.clone(), "neutral"),
    ];
    rows.insert(0, ui::heading(p, "Your choices"));
    let choices_card = ui::card(p, column(rows).spacing(4));

    let mut body: Vec<Element<'a, Message>> = vec![choices_card];
    if working {
        let line = row![
            ui::ui_text(
                p,
                "◐",
                ui::TEXT_LG,
                iced::font::Weight::Semibold,
                Tone::Accent
            ),
            ui::ui_text(
                p,
                app.progress.step.clone(),
                ui::TEXT_MD,
                iced::font::Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        body.push(line.into());
    }
    if state == ProgressState::Error {
        body.push(ui::banner(
            p,
            "That didn't work",
            app.progress.message.clone(),
            "error",
        ));
    }
    if done {
        body.push(ui::banner(
            p,
            "All set",
            "The login screen comes next. Your files, apps and settings start from here.",
            "ok",
        ));
    }
    let next_label = if state == ProgressState::Error {
        "Try again"
    } else {
        "Start using Asima OS"
    };
    let footer = if done {
        ui::wizard_footer(p, None, "", "", None)
    } else {
        ui::wizard_footer(
            p,
            if working { None } else { Some(Message::Back) },
            "",
            next_label,
            if working { None } else { Some(Message::Finish) },
        )
    };
    wizard_page(p, title, subtitle, body, footer)
}
