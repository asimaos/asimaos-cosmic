//! Asima UI for the Rust Cosmic apps (D87): the same design tokens and the same look as the Asima UI
//! design system (apps/DESIGN.md; the Qt/QML reference is Main's apps/ui/Theme.qml), drawn with iced's software renderer (tiny-skia).
//! Every colour, size and radius comes from here, so the Qt apps (Main, and Cosmic until each app is
//! ported) and the Rust apps look the same.

use iced::font::Weight;
use iced::widget::text::Wrapping;
use iced::widget::{
    button as btn, container, pick_list, progress_bar, scrollable, text, text_input, Column, Row,
    Space, Svg,
};
use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Padding, Shadow, Theme, Vector,
};

pub mod assets {
    pub const MARK: &[u8] = include_bytes!("../assets/asimaos-mark.svg");
    pub const UPDATER: &[u8] = include_bytes!("../assets/apps/updater.svg");
    pub const MANAGER: &[u8] = include_bytes!("../assets/apps/manager.svg");
    pub const GAMING: &[u8] = include_bytes!("../assets/apps/gaming.svg");
    pub const SETUP_ASIMA: &[u8] = include_bytes!("../assets/apps/setupasima.svg");
    pub const APPCENTER: &[u8] = include_bytes!("../assets/apps/appcenter.svg");
    pub const HUB: &[u8] = include_bytes!("../assets/apps/hub.svg");

    pub fn app(icon: &str) -> Option<&'static [u8]> {
        match icon {
            "updater" => Some(UPDATER),
            "manager" => Some(MANAGER),
            "gaming" => Some(GAMING),
            "setupasima" => Some(SETUP_ASIMA),
            "appcenter" => Some(APPCENTER),
            "hub" => Some(HUB),
            _ => None,
        }
    }
}

fn c(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0) as f32 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0) as f32 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0) as f32 / 255.0;
    Color::from_rgb(r, g, b)
}

/// An opaque colour with the same hue at a chosen alpha.
pub fn alpha(color: Color, opacity: f32) -> Color {
    Color {
        a: opacity,
        ..color
    }
}

/// The Asima UI tokens, light or dark (apps/DESIGN.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Palette {
    pub dark: bool,
}

impl Palette {
    pub const fn light() -> Self {
        Self { dark: false }
    }
    pub const fn dark() -> Self {
        Self { dark: true }
    }
    /// "light" or "dark" (a theme mode; "system" resolves to the desktop's scheme).
    pub fn from_mode(mode: &str) -> Self {
        if mode == "dark" {
            Self::dark()
        } else {
            Self::light()
        }
    }

    // Brand "Asima Blue" (D17).
    pub fn brand(&self) -> Color {
        c("#0A6CD6")
    }
    pub fn brand_hover(&self) -> Color {
        c("#085DBA")
    }
    pub fn brand_pressed(&self) -> Color {
        c("#064E9C")
    }
    pub fn brand_from(&self) -> Color {
        c("#38BDF8")
    }
    pub fn brand_mid(&self) -> Color {
        c("#2F80ED")
    }
    pub fn brand_to(&self) -> Color {
        c("#1E3FAE")
    }

    // Surfaces.
    pub fn window(&self) -> Color {
        if self.dark {
            c("#0E1015")
        } else {
            c("#F3F4F7")
        }
    }
    pub fn sidebar(&self) -> Color {
        if self.dark {
            c("#12151B")
        } else {
            c("#FAFAFC")
        }
    }
    pub fn surface(&self) -> Color {
        if self.dark {
            c("#171B22")
        } else {
            c("#FFFFFF")
        }
    }
    pub fn surface_alt(&self) -> Color {
        if self.dark {
            c("#1D222B")
        } else {
            c("#F5F6F8")
        }
    }
    pub fn surface_hover(&self) -> Color {
        if self.dark {
            c("#232935")
        } else {
            c("#EEF0F3")
        }
    }
    pub fn border(&self) -> Color {
        if self.dark {
            c("#262C37")
        } else {
            c("#E4E7EC")
        }
    }
    pub fn border_strong(&self) -> Color {
        if self.dark {
            c("#353D4B")
        } else {
            c("#D0D5DD")
        }
    }

    // Text.
    pub fn text(&self) -> Color {
        if self.dark {
            c("#EDF0F5")
        } else {
            c("#12151B")
        }
    }
    pub fn text_muted(&self) -> Color {
        if self.dark {
            c("#A5ADBB")
        } else {
            c("#5B6371")
        }
    }
    pub fn text_subtle(&self) -> Color {
        if self.dark {
            c("#717A8A")
        } else {
            c("#8B929F")
        }
    }
    pub fn text_on_accent(&self) -> Color {
        c("#FFFFFF")
    }

    pub fn accent(&self) -> Color {
        self.brand()
    }
    pub fn accent_text(&self) -> Color {
        if self.dark {
            c("#5CB8FF")
        } else {
            c("#0960BF")
        }
    }
    pub fn accent_soft(&self) -> Color {
        if self.dark {
            c("#10233A")
        } else {
            c("#E6F2FD")
        }
    }

    // Status.
    pub fn ok(&self) -> Color {
        if self.dark {
            c("#4ADE80")
        } else {
            c("#15803D")
        }
    }
    pub fn ok_soft(&self) -> Color {
        if self.dark {
            c("#132A1D")
        } else {
            c("#E6F6EC")
        }
    }
    pub fn warn(&self) -> Color {
        if self.dark {
            c("#FACC15")
        } else {
            c("#A16207")
        }
    }
    pub fn warn_soft(&self) -> Color {
        if self.dark {
            c("#2B250C")
        } else {
            c("#FEF7D6")
        }
    }
    pub fn error(&self) -> Color {
        if self.dark {
            c("#F87171")
        } else {
            c("#C81E1E")
        }
    }
    pub fn error_soft(&self) -> Color {
        if self.dark {
            c("#311719")
        } else {
            c("#FDECEC")
        }
    }
    pub fn error_fill(&self) -> Color {
        if self.dark {
            c("#DC2626")
        } else {
            c("#C81E1E")
        }
    }
    pub fn info(&self) -> Color {
        if self.dark {
            c("#A5B4FC")
        } else {
            c("#4F46E5")
        }
    }
    pub fn info_soft(&self) -> Color {
        if self.dark {
            c("#1B1D3A")
        } else {
            c("#EEF0FE")
        }
    }

    /// A status tone's colour: ok, warn, error, info, accent, neutral / other.
    pub fn tone_color(&self, tone: &str) -> Color {
        match tone {
            "ok" => self.ok(),
            "warn" => self.warn(),
            "error" => self.error(),
            "info" => self.info(),
            "accent" => self.accent_text(),
            _ => self.text_muted(),
        }
    }

    /// A status tone's soft background: ok, warn, error, info, accent, neutral / other.
    pub fn tone_soft(&self, tone: &str) -> Color {
        match tone {
            "ok" => self.ok_soft(),
            "warn" => self.warn_soft(),
            "error" => self.error_soft(),
            "info" => self.info_soft(),
            "accent" => self.accent_soft(),
            _ => self.surface_alt(),
        }
    }

    /// iced's theme for the built-in widgets: light or dark, with the palette's colours.
    pub fn theme(&self) -> Theme {
        if self.dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }
}

pub const FONT_NAME: &str = "Noto Sans";
pub const MONO_NAME: &str = "Noto Sans Mono";

pub fn font() -> Font {
    Font::with_name(FONT_NAME)
}
pub fn semibold() -> Font {
    Font {
        weight: Weight::Semibold,
        ..Font::with_name(FONT_NAME)
    }
}
pub fn bold() -> Font {
    Font {
        weight: Weight::Bold,
        ..Font::with_name(FONT_NAME)
    }
}
pub fn mono() -> Font {
    Font::with_name(MONO_NAME)
}

/// Hero gradient (Theme.qml heroFrom/Mid/To) for the wizard rail.
pub fn hero_gradient(p: Palette) -> iced::Background {
    let from = if p.dark { c("#0675B8") } else { c("#0A8FD9") };
    let mid = if p.dark { c("#1D4ED8") } else { c("#2563EB") };
    let to = if p.dark { c("#172554") } else { c("#1E3A8A") };
    iced::Background::Gradient(
        iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2)
            .add_stop(0.0, from)
            .add_stop(0.55, mid)
            .add_stop(1.0, to)
            .into(),
    )
}

// Spacing (4 px grid), shape (apps/DESIGN.md).
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 20.0;
pub const S6: f32 = 24.0;
pub const S8: f32 = 32.0;
pub const RADIUS_S: f32 = 8.0;
pub const RADIUS_M: f32 = 10.0;
pub const RADIUS_L: f32 = 16.0;
pub const RADIUS_XL: f32 = 22.0;

// Type sizes.
pub const TEXT_XS: f32 = 12.0;
pub const TEXT_SM: f32 = 13.0;
pub const TEXT_MD: f32 = 14.0;
pub const TEXT_LG: f32 = 16.0;
pub const TEXT_XL: f32 = 20.0;
pub const TEXT_2XL: f32 = 26.0;
pub const TEXT_3XL: f32 = 32.0;

/// Text tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Muted,
    Subtle,
    Accent,
    Ok,
    Warn,
    Error,
    Info,
    OnAccent,
}

impl Tone {
    fn color(self, p: &Palette) -> Color {
        match self {
            Tone::Normal => p.text(),
            Tone::Muted => p.text_muted(),
            Tone::Subtle => p.text_subtle(),
            Tone::Accent => p.accent_text(),
            Tone::Ok => p.ok(),
            Tone::Warn => p.warn(),
            Tone::Error => p.error(),
            Tone::Info => p.info(),
            Tone::OnAccent => p.text_on_accent(),
        }
    }
}

/// A text with the Asima UI type scale.
pub fn ui_text<'a, Message: 'a>(
    palette: Palette,
    content: impl Into<String>,
    size: f32,
    weight: Weight,
    tone: Tone,
) -> Element<'a, Message> {
    text(content.into())
        .size(size)
        .font(Font { weight, ..font() })
        .color(tone.color(&palette))
        .shaping(iced::widget::text::Shaping::Advanced)
        .into()
}

/// Wrapping text (paragraphs, subtitles, card text).
pub fn wrapping_text<'a, Message: 'a>(
    palette: Palette,
    content: impl Into<String>,
    size: f32,
    weight: Weight,
    tone: Tone,
) -> Element<'a, Message> {
    text(content.into())
        .size(size)
        .font(Font { weight, ..font() })
        .color(tone.color(&palette))
        .wrapping(Wrapping::WordOrGlyph)
        .shaping(iced::widget::text::Shaping::Advanced)
        .width(Length::Fill)
        .into()
}

pub fn heading<'a, Message: 'a>(p: Palette, s: impl Into<String>) -> Element<'a, Message> {
    ui_text(p, s, TEXT_LG, Weight::Semibold, Tone::Normal)
}

pub fn title<'a, Message: 'a>(p: Palette, s: impl Into<String>) -> Element<'a, Message> {
    ui_text(p, s, TEXT_2XL, Weight::Semibold, Tone::Normal)
}

/// The Asima OS mark, or an app's icon (`assets::app`), in the Asima Blue tile.
pub fn mark<'a, Message: 'a>(size: f32, icon: Option<&str>) -> Element<'a, Message> {
    let bytes = icon.and_then(assets::app).unwrap_or(assets::MARK);
    Svg::new(iced::widget::svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

/// A rounded card: the shell every card uses.
pub fn card<'a, Message: 'a>(
    palette: Palette,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(content)
        .padding(S5)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.surface())),
            border: Border {
                color: palette.border(),
                width: 1.0,
                radius: RADIUS_L.into(),
            },
            shadow: Shadow {
                color: Color::TRANSPARENT,
                offset: Vector::ZERO,
                blur_radius: 0.0,
            },
            ..container::Style::default()
        })
        .into()
}

/// A card with a title, subtitle, tone-coloured icon tile and optional actions, like `Card.qml`.
pub fn titled_card<'a, Message: 'a>(
    palette: Palette,
    title_text: impl Into<String>,
    subtitle: impl Into<String>,
    tone: &'static str,
    icon_svg: Option<&'static [u8]>,
    actions: Vec<Element<'a, Message>>,
    body: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut content: Vec<Element<'a, Message>> = Vec::new();
    let mut head: Vec<Element<'a, Message>> = Vec::new();
    if let Some(svg) = icon_svg {
        let svg_el: Element<'a, Message> = Svg::new(iced::widget::svg::Handle::from_memory(svg))
            .width(Length::Fixed(22.0))
            .height(Length::Fixed(22.0))
            .style(move |_theme: &Theme, _status| iced::widget::svg::Style {
                color: Some(palette.tone_color(tone)),
            })
            .into();
        head.push(
            container(svg_el)
                .padding(9.0)
                .style(move |_| container::Style {
                    background: Some(Background::Color(palette.tone_soft(tone))),
                    border: Border {
                        radius: RADIUS_M.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into(),
        );
    }
    let mut titles: Vec<Element<'a, Message>> = Vec::new();
    titles.push(wrapping_text(
        palette,
        title_text,
        TEXT_LG,
        Weight::Semibold,
        Tone::Normal,
    ));
    let sub = subtitle.into();
    if !sub.is_empty() {
        titles.push(wrapping_text(
            palette,
            sub,
            TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !head.is_empty() {
        let mut top = Row::new()
            .spacing(S3)
            .align_y(Alignment::Start)
            .width(Length::Fill);
        for el in head {
            top = top.push(el);
        }
        top = top.push(Column::with_children(titles).spacing(3).width(Length::Fill));
        for el in actions {
            top = top.push(el);
        }
        content.push(top.into());
    } else {
        let mut top = Row::new()
            .spacing(S3)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        top = top.push(Column::with_children(titles).spacing(3).width(Length::Fill));
        for el in actions {
            top = top.push(el);
        }
        content.push(top.into());
    }
    content.extend(body);
    let inner: Element<'a, Message> = Column::with_children(content).spacing(S4).into();
    card(palette, inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// `DButton`: the primary, secondary, ghost and danger buttons.
pub fn button<'a, Message: 'a + Clone>(
    palette: Palette,
    label: impl Into<String>,
    kind: ButtonKind,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let label = label.into();
    let b = btn(text(label)
        .size(TEXT_MD)
        .font(Font {
            weight: Weight::Medium,
            ..font()
        })
        .shaping(iced::widget::text::Shaping::Advanced))
    .padding(Padding::from([9.0, 16.0]))
    .style(move |_theme: &Theme, status: btn::Status| {
        let hovered = matches!(status, btn::Status::Hovered | btn::Status::Pressed);
        let pressed = status == btn::Status::Pressed;
        let disabled = status == btn::Status::Disabled;
        let (bg, fg, border_color, border_width) = match kind {
            ButtonKind::Primary => (
                if disabled {
                    alpha(palette.brand(), 0.45)
                } else if pressed {
                    palette.brand_pressed()
                } else if hovered {
                    palette.brand_hover()
                } else {
                    palette.brand()
                },
                palette.text_on_accent(),
                palette.brand(),
                0.0,
            ),
            ButtonKind::Secondary => (
                if disabled {
                    palette.surface_alt()
                } else if hovered {
                    palette.surface_hover()
                } else {
                    palette.surface()
                },
                if disabled {
                    palette.text_subtle()
                } else {
                    palette.text()
                },
                palette.border_strong(),
                1.0,
            ),
            ButtonKind::Ghost => (
                if !disabled && hovered {
                    palette.surface_hover()
                } else {
                    Color::TRANSPARENT
                },
                if disabled {
                    palette.text_subtle()
                } else {
                    palette.text()
                },
                Color::TRANSPARENT,
                0.0,
            ),
            ButtonKind::Danger => (
                if disabled {
                    alpha(palette.error_fill(), 0.45)
                } else if pressed {
                    alpha(palette.error_fill(), 0.85)
                } else if hovered {
                    alpha(palette.error_fill(), 0.9)
                } else {
                    palette.error_fill()
                },
                palette.text_on_accent(),
                palette.error_fill(),
                0.0,
            ),
        };
        btn::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_color,
                width: border_width,
                radius: RADIUS_M.into(),
            },
            ..btn::Style::default()
        }
    });
    match on_press {
        Some(msg) => b.on_press(msg).into(),
        None => b.into(),
    }
}

/// `StatusPill`: state at a glance.
pub fn pill<'a, Message: 'a>(
    palette: Palette,
    label: impl Into<String>,
    tone: &'static str,
) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(TEXT_XS)
            .font(semibold())
            .color(palette.tone_color(tone)),
    )
    .padding(Padding::from([3.0, 10.0]))
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.tone_soft(tone))),
        border: Border {
            radius: 999.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    })
    .into()
}

/// `ListRow`: a row with a title, a subtitle and a value.
pub fn list_row<'a, Message: 'a>(
    palette: Palette,
    title_text: impl Into<String>,
    subtitle: impl Into<String>,
    value: impl Into<String>,
    tone: &'static str,
) -> Element<'a, Message> {
    let mut left: Vec<Element<'a, Message>> = Vec::new();
    left.push(titled_line(palette, title_text));
    let sub = subtitle.into();
    if !sub.is_empty() {
        left.push(wrapping_text(
            palette,
            sub,
            TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut row = Row::new()
        .spacing(S4)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    row = row.push(Column::with_children(left).spacing(2).width(Length::Fill));
    let v = value.into();
    if !v.is_empty() {
        row = row.push(
            text(v)
                .size(TEXT_SM)
                .font(semibold())
                .color(palette.tone_color(tone)),
        );
    }
    container(row)
        .padding(Padding::from([10.0, 0.0]))
        .width(Length::Fill)
        .into()
}

fn titled_line<'a, Message: 'a>(p: Palette, s: impl Into<String>) -> Element<'a, Message> {
    ui_text(p, s, TEXT_MD, Weight::Medium, Tone::Normal)
}

/// `InfoBanner`: an inline info, warning, error or success message.
pub fn banner<'a, Message: 'a>(
    palette: Palette,
    title_text: impl Into<String>,
    body: impl Into<String>,
    tone: &'static str,
) -> Element<'a, Message> {
    let title_text = title_text.into();
    let body = body.into();
    let mut col: Vec<Element<'a, Message>> = vec![ui_text(
        palette,
        title_text,
        TEXT_MD,
        Weight::Semibold,
        Tone::Normal,
    )];
    if !body.is_empty() {
        col.push(wrapping_text(
            palette,
            body,
            TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    container(Column::with_children(col).spacing(3))
        .padding(Padding::from([12.0, 14.0]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.tone_soft(tone))),
            border: Border {
                color: alpha(palette.tone_color(tone), 0.35),
                width: 1.0,
                radius: RADIUS_M.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// `DProgressBar`: a rounded progress bar in the given tone (accent by default).
pub fn progress<'a, Message: 'a>(
    palette: Palette,
    value: f32,
    tone: &'static str,
) -> Element<'a, Message> {
    progress_bar(0.0..=1.0, value.clamp(0.0, 1.0))
        .girth(Length::Fixed(8.0))
        .style(move |_| progress_bar::Style {
            background: Background::Color(palette.border()),
            bar: Background::Color(palette.tone_color(tone)),
            border: Border {
                radius: 999.0.into(),
                ..Border::default()
            },
        })
        .into()
}

/// `StepList`: a multi-step progress list, like the updater's steps.
pub fn step_list<'a, Message: 'a>(palette: Palette, steps: &[crate::Step]) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for step in steps {
        let dot_color = match step.state.as_str() {
            "done" => palette.ok(),
            "active" => palette.brand(),
            "failed" => palette.error(),
            _ => palette.border_strong(),
        };
        let dot =
            container(Space::new().width(10.0).height(10.0)).style(move |_| container::Style {
                background: Some(Background::Color(dot_color)),
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            });
        let title_tone = match step.state.as_str() {
            "pending" => Tone::Muted,
            "failed" => Tone::Error,
            _ => Tone::Normal,
        };
        let mut texts: Vec<Element<'a, Message>> = vec![ui_text(
            palette,
            step.title.clone(),
            TEXT_SM,
            if step.state == "active" {
                Weight::Semibold
            } else {
                Weight::Normal
            },
            title_tone,
        )];
        if !step.detail.is_empty() {
            texts.push(wrapping_text(
                palette,
                step.detail.clone(),
                TEXT_XS,
                Weight::Normal,
                Tone::Muted,
            ));
        }
        rows.push(
            Row::new()
                .spacing(S3)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .push(dot)
                .push(Column::with_children(texts).spacing(1).width(Length::Fill))
                .into(),
        );
    }
    container(Column::with_children(rows).spacing(S2))
        .padding(S4)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.surface_alt())),
            border: Border {
                color: palette.border(),
                width: 1.0,
                radius: RADIUS_M.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// A step of a multi-step job.
#[derive(Debug, Clone, Default)]
pub struct Step {
    pub title: String,
    pub detail: String,
    pub state: String,
}

/// Bytes as people read them: 5.1 GB, 687 MB.
pub fn bytes(n: f64) -> String {
    if !n.is_finite() || n < 0.0 {
        return "–".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n;
    let mut i = 0;
    while v >= 1000.0 && i < units.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if v >= 100.0 || i == 0 {
        format!("{} {}", v.round() as i64, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}

/// A vertical gap.
pub fn gap<'a, Message: 'a>(height: f32) -> Element<'a, Message> {
    Space::new().height(Length::Fixed(height)).into()
}

/// A horizontal gap that takes the rest of the row.
pub fn spacer<'a, Message: 'a>() -> Element<'a, Message> {
    Space::new().width(Length::Fill).into()
}

/// A vertical scrollable page with a centered content column (max 1140 px), like `DPage.qml`.
pub fn page<'a, Message: 'a>(
    palette: Palette,
    children: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let col = Column::with_children(children)
        .spacing(S5)
        .width(Length::Fill);
    let centered = container(col)
        .max_width(1140.0)
        .width(Length::Fill)
        .padding(Padding {
            top: S5,
            right: S6,
            bottom: S8,
            left: S6,
        });
    container(scrollable(
        container(centered)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    ))
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.window())),
        ..container::Style::default()
    })
    .into()
}

/// `Sidebar`: the app's brand header, pages and footer.
pub fn sidebar<'a, Message: 'a + Clone>(
    palette: Palette,
    app_name: impl Into<String>,
    app_subtitle: impl Into<String>,
    app_icon: Option<&str>,
    current: &str,
    nav: Vec<(&'static str, String, Option<Message>)>,
    footer: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = Vec::new();
    let mut brand = Row::new()
        .spacing(S3)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    brand = brand.push(mark(38.0, app_icon));
    let mut names: Vec<Element<'a, Message>> = vec![ui_text(
        palette,
        app_name.into(),
        TEXT_LG,
        Weight::Semibold,
        Tone::Normal,
    )];
    let sub = app_subtitle.into();
    if !sub.is_empty() {
        names.push(ui_text(palette, sub, TEXT_XS, Weight::Normal, Tone::Muted));
    }
    brand = brand.push(Column::with_children(names).spacing(1).width(Length::Fill));
    col.push(container(brand).padding(Padding::from([0.0, 6.0])).into());
    col.push(gap(S4));
    for (key, label, msg) in nav {
        let active = key == current;
        let b = btn(text(label)
            .size(TEXT_MD)
            .font(Font {
                weight: if active {
                    Weight::Semibold
                } else {
                    Weight::Medium
                },
                ..font()
            })
            .color(if active {
                palette.accent_text()
            } else {
                palette.text()
            }))
        .width(Length::Fill)
        .padding(Padding::from([9.0, 12.0]))
        .style(move |_theme: &Theme, status: btn::Status| {
            let hovered = matches!(status, btn::Status::Hovered | btn::Status::Pressed);
            btn::Style {
                background: Some(Background::Color(if active {
                    palette.accent_soft()
                } else if hovered {
                    palette.surface_hover()
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if active {
                    palette.accent_text()
                } else {
                    palette.text()
                },
                border: Border {
                    radius: RADIUS_S.into(),
                    ..Border::default()
                },
                ..btn::Style::default()
            }
        });
        col.push(match msg {
            Some(m) => b.on_press(m).into(),
            None => b.into(),
        });
    }
    col.push(Space::new().height(Length::Fill).into());
    col.push(gap(S4));
    col.extend(footer);
    container(
        container(Column::with_children(col).spacing(4))
            .padding(S4)
            .width(Length::Fill),
    )
    .width(Length::Fixed(256.0))
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.sidebar())),
        border: Border {
            color: palette.border(),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

/// The full-window shell: sidebar + page area.
pub fn shell<'a, Message: 'a + Clone>(
    palette: Palette,
    sidebar_el: Element<'a, Message>,
    page_el: Element<'a, Message>,
) -> Element<'a, Message> {
    container(
        Row::new()
            .width(Length::Fill)
            .height(Length::Fill)
            .push(sidebar_el)
            .push(container(page_el).width(Length::Fill).height(Length::Fill)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.window())),
        ..container::Style::default()
    })
    .into()
}

/// `DTextField`: the single-line input with the Asima UI border and focus ring.
pub fn text_input_field<'a, Message: 'a + Clone>(
    palette: Palette,
    placeholder: impl Into<String>,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
    error: bool,
) -> Element<'a, Message> {
    let value = value.to_owned();
    text_input(&placeholder.into(), value.as_str())
        .on_input(on_input)
        .size(TEXT_MD)
        .font(font())
        .padding(Padding::from([10.0, 12.0]))
        .style(move |_theme: &Theme, status: text_input::Status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            let border_color = if error {
                palette.error()
            } else if focused {
                palette.accent()
            } else {
                palette.border_strong()
            };
            text_input::Style {
                background: Background::Color(palette.surface()),
                border: Border {
                    color: border_color,
                    width: if focused { 2.0 } else { 1.0 },
                    radius: RADIUS_M.into(),
                },
                icon: palette.text_muted(),
                placeholder: if error {
                    palette.error()
                } else {
                    palette.text_subtle()
                },
                value: palette.text(),
                selection: alpha(palette.brand(), 0.35),
            }
        })
        .into()
}

/// Like `text_input_field`, also sending `on_submit` when Enter is pressed (the search bar).
pub fn text_input_field_submit<'a, Message: 'a + Clone>(
    palette: Palette,
    placeholder: impl Into<String>,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Message,
    error: bool,
) -> Element<'a, Message> {
    let value = value.to_owned();
    text_input(&placeholder.into(), value.as_str())
        .on_input(on_input)
        .on_submit(on_submit)
        .size(TEXT_MD)
        .font(font())
        .padding(Padding::from([10.0, 12.0]))
        .style(move |_theme: &Theme, status: text_input::Status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            let border_color = if error {
                palette.error()
            } else if focused {
                palette.accent()
            } else {
                palette.border_strong()
            };
            text_input::Style {
                background: Background::Color(palette.surface()),
                border: Border {
                    color: border_color,
                    width: if focused { 2.0 } else { 1.0 },
                    radius: RADIUS_M.into(),
                },
                icon: palette.text_muted(),
                placeholder: if error {
                    palette.error()
                } else {
                    palette.text_subtle()
                },
                value: palette.text(),
                selection: alpha(palette.brand(), 0.35),
            }
        })
        .into()
}

/// A password input (the secure form of `text_input_field`).
pub fn password_field<'a, Message: 'a + Clone>(
    palette: Palette,
    placeholder: impl Into<String>,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
    error: bool,
) -> Element<'a, Message> {
    let value = value.to_owned();
    text_input(&placeholder.into(), value.as_str())
        .secure(true)
        .on_input(on_input)
        .size(TEXT_MD)
        .font(font())
        .padding(Padding::from([10.0, 12.0]))
        .style(move |_theme: &Theme, status: text_input::Status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            let border_color = if error {
                palette.error()
            } else if focused {
                palette.accent()
            } else {
                palette.border_strong()
            };
            text_input::Style {
                background: Background::Color(palette.surface()),
                border: Border {
                    color: border_color,
                    width: if focused { 2.0 } else { 1.0 },
                    radius: RADIUS_M.into(),
                },
                icon: palette.text_muted(),
                placeholder: if error {
                    palette.error()
                } else {
                    palette.text_subtle()
                },
                value: palette.text(),
                selection: alpha(palette.brand(), 0.35),
            }
        })
        .into()
}

/// `DComboBox`: a drop-down choice over a list of titles with ids.
pub fn dropdown<'a, Message: 'a + Clone, T>(
    palette: Palette,
    options: Vec<T>,
    selected: Option<T>,
    on_selected: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    pick_list(options, selected, on_selected)
        .text_size(TEXT_MD)
        .font(font())
        .width(Length::Fill)
        .padding(Padding::from([10.0, 12.0]))
        .placeholder("—")
        .style(move |_theme: &Theme, status: pick_list::Status| {
            let focused = matches!(status, pick_list::Status::Opened { .. });
            pick_list::Style {
                text_color: palette.text(),
                placeholder_color: palette.text_subtle(),
                handle_color: palette.text_muted(),
                background: Background::Color(palette.surface()),
                border: Border {
                    color: if focused {
                        palette.accent()
                    } else {
                        palette.border_strong()
                    },
                    width: if focused { 2.0 } else { 1.0 },
                    radius: RADIUS_M.into(),
                },
            }
        })
        .into()
}

/// `WizardRail`: the left rail of a guided flow (installer, Rescue, Initial Setup): the brand
/// header, numbered steps, and a footnote at the bottom. `finished`: every step is done.
pub fn wizard_rail<'a, Message: 'a>(
    palette: Palette,
    app_name: impl Into<String>,
    subtitle: impl Into<String>,
    steps: Vec<String>,
    current: usize,
    finished: bool,
    footnote: impl Into<String>,
) -> Element<'a, Message> {
    let white = Color::from_rgb(1.0, 1.0, 1.0);
    let white_text =
        |content: String, size: f32, weight: Weight, color: Color| -> Element<'a, Message> {
            text(content)
                .size(size)
                .font(Font { weight, ..font() })
                .color(color)
                .shaping(iced::widget::text::Shaping::Advanced)
                .into()
        };
    let mut col: Vec<Element<'a, Message>> = Vec::new();
    let mut brand = Row::new().spacing(12.0).align_y(Alignment::Center);
    brand = brand.push(mark(46.0, None));
    brand = brand.push(
        Column::with_children(vec![
            white_text(app_name.into(), TEXT_LG, Weight::Semibold, white),
            white_text(subtitle.into(), TEXT_XS, Weight::Normal, alpha(white, 0.82)),
        ])
        .spacing(1)
        .width(Length::Fill),
    );
    col.push(brand.into());
    col.push(gap(32.0));
    let count = steps.len();
    for (i, step) in steps.into_iter().enumerate() {
        let done = finished || i < current;
        let active = !finished && i == current;
        let dot_bg = if done {
            white
        } else if active {
            alpha(white, 0.2)
        } else {
            Color::TRANSPARENT
        };
        let dot_border = if done { white } else { alpha(white, 0.45) };
        let dot = container(
            text(if done {
                "✓".to_string()
            } else {
                (i + 1).to_string()
            })
            .size(12.0)
            .font(bold())
            .color(if done { palette.brand_to() } else { white }),
        )
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .center_x(Length::Fixed(28.0))
        .center_y(Length::Fixed(28.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(dot_bg)),
            border: Border {
                color: dot_border,
                width: if done { 0.0 } else { 2.0 },
                radius: 999.0.into(),
            },
            ..container::Style::default()
        });
        let label = text(step)
            .size(TEXT_LG)
            .font(Font {
                weight: if active { Weight::Bold } else { Weight::Medium },
                ..font()
            })
            .color(white);
        col.push(
            container(
                Row::new()
                    .spacing(14.0)
                    .align_y(Alignment::Center)
                    .push(dot)
                    .push(container(label).width(Length::Fill)),
            )
            .padding(Padding::from([6.0, 0.0]))
            .width(Length::Fill)
            .into(),
        );
        if i + 1 < count {
            col.push(
                container(Space::new().width(2.0).height(10.0))
                    .padding(Padding {
                        left: 13.0,
                        ..Padding::ZERO
                    })
                    .into(),
            );
        }
    }
    col.push(Space::new().height(Length::Fill).into());
    let foot = footnote.into();
    if !foot.is_empty() {
        col.push(
            container(
                text(foot)
                    .size(TEXT_SM)
                    .font(font())
                    .color(alpha(white, 0.9))
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    .shaping(iced::widget::text::Shaping::Advanced)
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .into(),
        );
    }
    container(
        container(Column::with_children(col).spacing(2.0))
            .padding(28.0)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(300.0))
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(hero_gradient(palette)),
        ..container::Style::default()
    })
    .into()
}

/// A small tone-coloured icon tile (an emoji-free glyph in a soft square), used in cards' headers.
pub fn icon_tile<'a, Message: 'a>(
    palette: Palette,
    glyph: &'static str,
    tone: &'static str,
) -> Element<'a, Message> {
    container(
        text(glyph)
            .size(18.0)
            .font(semibold())
            .color(palette.tone_color(tone)),
    )
    .width(Length::Fixed(38.0))
    .height(Length::Fixed(38.0))
    .center_x(Length::Fixed(38.0))
    .center_y(Length::Fixed(38.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.tone_soft(tone))),
        border: Border {
            radius: RADIUS_M.into(),
            ..Border::default()
        },
        ..container::Style::default()
    })
    .into()
}

/// The fixed footer bar of a wizard page (Back, hint, Continue), like `WizardPage.qml`.
pub fn wizard_footer<'a, Message: 'a + Clone>(
    palette: Palette,
    back: Option<Message>,
    hint: impl Into<String>,
    next_label: impl Into<String>,
    next: Option<Message>,
) -> Element<'a, Message> {
    let mut row = Row::new()
        .spacing(10.0)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    if let Some(m) = back {
        row = row.push(button(palette, "Back", ButtonKind::Ghost, Some(m)));
    }
    let hint = hint.into();
    if !hint.is_empty() {
        row = row.push(ui_text(palette, hint, TEXT_SM, Weight::Normal, Tone::Muted));
    }
    row = row.push(Space::new().width(Length::Fill));
    row = row.push(button(palette, next_label, ButtonKind::Primary, next));
    let inner: Element<'a, Message> = row.into();
    container(inner)
        .width(Length::Fill)
        .padding(Padding::from([14.0, 24.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.surface())),
            border: Border {
                color: palette.border(),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_match_the_qt_theme() {
        let d = Palette::dark();
        let l = Palette::light();
        assert_eq!(d.window(), c("#0E1015"));
        assert_eq!(l.window(), c("#F3F4F7"));
        assert_eq!(d.surface(), c("#171B22"));
        assert_eq!(l.surface(), c("#FFFFFF"));
        assert_eq!(d.brand(), c("#0A6CD6"));
        assert_eq!(d.ok(), c("#4ADE80"));
        assert_eq!(l.error(), c("#C81E1E"));
        assert_eq!(Palette::from_mode("light"), l);
    }

    #[test]
    fn bytes_are_humane() {
        assert_eq!(bytes(5_100_000_000.0), "5.1 GB");
        assert_eq!(bytes(512.0), "512 B");
        assert_eq!(bytes(-1.0), "–");
    }

    #[test]
    fn app_icons_are_embedded() {
        assert!(assets::app("updater").is_some());
        assert!(assets::app("manager").is_some());
        assert!(assets::app("nope").is_none());
    }
}
