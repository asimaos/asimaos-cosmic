//! The password dialog's screen (Main.qml): heading, message, identity choice, password field,
//! error, biometric buttons and the Cancel / Approve row.

use crate::App;
use asimaos_ui as ui;
use asimaos_ui::{ButtonKind, Palette, Tone};
use iced::widget::{column, row, Space};
use iced::{Alignment, Element, Length};

#[derive(Debug, Clone)]
pub enum Message {
    Password(String),
    Submit,
    Cancel,
    Identity(usize),
    Biometric(String),
    Tick,
    Quit,
}

fn palette(app: &App) -> Palette {
    if app.dark {
        Palette::dark()
    } else {
        Palette::light()
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = palette(app);
    let st = &app.state;
    let who = st
        .identities
        .get(st.identity)
        .map(|(u, n)| (u.clone(), n.clone()))
        .unwrap_or_default();
    let can_type = st.waiting && st.checking.is_empty();

    let title = ui::ui_text(
        p,
        "An app needs your permission",
        ui::TEXT_LG,
        iced::font::Weight::Semibold,
        Tone::Normal,
    );
    let subtitle = if st.identities.len() > 1 {
        "Approve as an administrator".to_string()
    } else {
        format!("Approve as {} ({})", who.1, who.0)
    };
    let head = row![
        ui::ui_text(
            p,
            "🔒",
            ui::TEXT_XL,
            iced::font::Weight::Normal,
            Tone::Accent
        ),
        column![
            title,
            ui::wrapping_text(
                p,
                subtitle,
                ui::TEXT_SM,
                iced::font::Weight::Normal,
                Tone::Muted
            ),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let mut body: Vec<Element<'_, Message>> = vec![head.into()];
    body.push(ui::wrapping_text(
        p,
        st.message.clone(),
        ui::TEXT_MD,
        iced::font::Weight::Normal,
        Tone::Normal,
    ));

    if st.identities.len() > 1 {
        let names: Vec<String> = st
            .identities
            .iter()
            .map(|(u, n)| format!("{n} ({u})"))
            .collect();
        let selected = names.get(st.identity).cloned();
        body.push(ui::dropdown(p, names, selected, |name| {
            let idx = app
                .state
                .identities
                .iter()
                .position(|(u, n)| format!("{n} ({u})") == name)
                .unwrap_or(0);
            Message::Identity(idx)
        }));
    }

    body.push(ui::password_field(
        p,
        "Password",
        &app.password,
        Message::Password,
        !st.error.is_empty(),
    ));

    if !st.error.is_empty() {
        body.push(ui::wrapping_text(
            p,
            st.error.clone(),
            ui::TEXT_SM,
            iced::font::Weight::Normal,
            Tone::Error,
        ));
    }

    if !st.methods.is_empty() {
        body.push(ui::ui_text(
            p,
            "Or approve with",
            ui::TEXT_XS,
            iced::font::Weight::Normal,
            Tone::Subtle,
        ));
        let mut buttons = row![].spacing(10);
        for kind in &st.methods {
            let active = st.checking == *kind;
            let label = if *kind == "face" {
                if active {
                    "Look at the camera…"
                } else {
                    "Face"
                }
            } else if active {
                "Touch the reader…"
            } else {
                "Fingerprint"
            };
            buttons = buttons.push(ui::button(
                p,
                label,
                if active {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                if st.active && (st.checking.is_empty() || active) {
                    Some(Message::Biometric(kind.clone()))
                } else {
                    None
                },
            ));
        }
        body.push(buttons.into());
    }

    let footer = row![
        ui::ui_text(
            p,
            st.action_id.clone(),
            ui::TEXT_XS,
            iced::font::Weight::Normal,
            Tone::Subtle
        ),
        Space::new().width(Length::Fill),
        ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::Cancel)),
        ui::button(
            p,
            "Approve",
            ButtonKind::Primary,
            if can_type && !app.password.is_empty() {
                Some(Message::Submit)
            } else {
                None
            },
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    body.push(footer.into());

    let inner = column(body).spacing(14).padding(24).width(Length::Fill);
    iced::widget::container(
        iced::widget::container(inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| iced::widget::container::Style {
                background: Some(iced::Background::Color(p.window())),
                ..iced::widget::container::Style::default()
            }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
