//! Asima App Center's screens in Asima UI: the fixed search bar, the sidebar (Explore, the
//! categories, Installed, Updates, Sources, an app file, About), the two-column app cards per
//! kind, the queue, the details page and the Sources page (as Main.qml and the QML pages).

use crate::model::{App, Confirm, Page};
use asimaos_appcenter::types::{Details, Item, JobView, Permission, Row as DataRow, Source};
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
    CloseRequested(iced::window::Id),
    Navigate(&'static str),
    ShowCategory(String),
    SearchInput(String),
    SearchSubmit,
    RefreshInstalled,
    Install(Item),
    CancelPending(String),
    Open(Item),
    Remove(Item),
    Details(Item),
    CloseDetails,
    ConfirmCancel,
    ConfirmYes,
    CancelJob(usize),
    Tool(&'static str, &'static str),
    FreeUpSpace,
    SetSourceEnabled(String, bool),
    RemoteName(String),
    RemoteUrl(String),
    AddRemote,
    RemoveRemote(String, String),
    SetRemoteEnabled(String, String, bool),
    CatalogueEdit(String, String),
    SaveCatalogue(String),
    RemoveCatalogue(String),
    SetCatalogueFirst(String, bool),
    CheckUpdates,
    UpdateKind(&'static str),
    UpdateAll,
    OpenFlatpakSettings,
    OpenUrl(String),
    OpenUpdater,
    ClearHistory,
    KeepPrevious(bool),
    CachesInMemory(bool),
    ToggleFileCommand(bool),
    InstallFile,
    OpenSetup(&'static str),
    DismissToast,
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let main = if app.details_active() {
        details_page(app, p)
    } else {
        match app.page {
            Page::Store => store_page(app, p),
            Page::Installed => installed_page(app, p),
            Page::Updates => updates_page(app, p),
            Page::File => file_page(app, p),
            Page::Sources => sources_page(app, p),
            Page::About => about_page(app, p),
        }
    };
    let layout = row![
        sidebar(app, p),
        column![search_bar(app, p), main]
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill);
    let base: Element<'_, Message> = container(layout)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(p.window())),
            ..container::Style::default()
        })
        .into();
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

// ─────────────────────────────────────────────────────────────── shell widgets

fn sidebar<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut col: Vec<Element<'a, Message>> = Vec::new();
    let brand = row![
        ui::mark(38.0, Some("appcenter")),
        column![
            ui::ui_text(
                p,
                "Asima App Center",
                ui::TEXT_LG,
                Weight::Semibold,
                Tone::Normal
            ),
            ui::ui_text(
                p,
                "Every kind of app",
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

    let show_query = !app.ac.query.is_empty();
    let current_key = if app.page == Page::Store && !show_query {
        if app.category == "all" {
            "store".to_string()
        } else {
            format!("cat:{}", app.category)
        }
    } else if app.page == Page::Store {
        "store".into()
    } else {
        app.page.key().to_string()
    };

    let nav_item = |key: String,
                    label: String,
                    section: &str,
                    badge: Option<i32>,
                    msg: Message|
     -> Vec<Element<'a, Message>> {
        let mut out = Vec::new();
        if !section.is_empty() {
            out.push(ui::gap(6.0));
            out.push(
                container(ui::ui_text(
                    p,
                    section,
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
        let active = current_key == key;
        let mut label_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        label_row = label_row.push(
            container(
                text(label)
                    .size(ui::TEXT_MD)
                    .font(if active { ui::semibold() } else { ui::font() })
                    .color(if active { p.accent_text() } else { p.text() }),
            )
            .width(Length::Fill),
        );
        if let Some(n) = badge {
            if n > 0 {
                label_row = label_row.push(ui::pill(p, n.to_string(), "accent"));
            }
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
            .on_press(msg);
        out.push(b.into());
        out
    };

    col.extend(nav_item(
        "store".into(),
        "Explore".into(),
        "",
        None,
        Message::ShowCategory("all".into()),
    ));
    let mut first_category = true;
    for (id, title, _) in app.ac.purposes().into_iter().skip(1) {
        col.extend(nav_item(
            format!("cat:{id}"),
            title.to_string(),
            if first_category { "Categories" } else { "" },
            None,
            Message::ShowCategory(id.to_string()),
        ));
        first_category = false;
    }
    let updates_total = app.ac.updates.total;
    col.extend(nav_item(
        "installed".into(),
        "Installed".into(),
        "Your apps",
        None,
        Message::Navigate("installed"),
    ));
    col.extend(nav_item(
        "updates".into(),
        "Updates".into(),
        "",
        Some(updates_total),
        Message::Navigate("updates"),
    ));
    col.extend(nav_item(
        "sources".into(),
        "Sources".into(),
        "",
        None,
        Message::Navigate("sources"),
    ));
    if app.has_file() {
        col.extend(nav_item(
            "file".into(),
            "App file".into(),
            "",
            None,
            Message::Navigate("file"),
        ));
    }
    col.extend(nav_item(
        "about".into(),
        "About".into(),
        "",
        None,
        Message::Navigate("about"),
    ));

    col.push(Space::new().height(Length::Fill).into());
    col.push(ui::gap(8.0));
    let job = app.job();
    if job.busy {
        col.push(job_card(p, &job));
    }
    container(
        container(column(col).spacing(2).width(Length::Fill))
            .padding(16.0)
            .width(Length::Fill),
    )
    .width(Length::Fixed(256.0))
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(iced::Background::Color(p.sidebar())),
        border: iced::Border {
            color: p.border(),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn job_card<'a>(p: Palette, job: &JobView) -> Element<'a, Message> {
    let pct = job.percent;
    let mut head = row![]
        .spacing(6)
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
    let head_el: Element<'a, Message> = head.into();
    let content = column![
        head_el,
        ui::wrapping_text(p, detail, ui::TEXT_XS, Weight::Normal, Tone::Muted),
        ui::progress(p, if pct >= 0 { pct as f32 / 100.0 } else { 0.0 }, "accent"),
        container(row![ui::button(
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
                Some(Message::CancelJob(0))
            },
        )])
        .width(Length::Fill)
        .align_x(Alignment::End),
    ]
    .spacing(5)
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

fn search_bar<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let input = ui::text_input_field_submit(
        p,
        "Search every kind of app",
        &app.search_text,
        Message::SearchInput,
        Message::SearchSubmit,
        false,
    );
    let bar = row![
        Space::new().width(Length::Fill),
        container(input).width(Length::Fixed(560.0)),
        Space::new().width(Length::Fill),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);
    container(
        container(bar)
            .padding(iced::Padding::from([14.0, 24.0]))
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(iced::Background::Color(p.window())),
        border: iced::Border {
            color: p.border(),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn page_header<'a>(
    p: Palette,
    title: &str,
    subtitle: &str,
    actions: Vec<Element<'a, Message>>,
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
    if actions.is_empty() {
        texts
    } else {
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
}

fn page<'a>(p: Palette, children: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    ui::page(p, children)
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

fn switch_row<'a>(p: Palette, label: String, on: bool, msg: Message) -> Element<'a, Message> {
    row![
        container(ui::wrapping_text(
            p,
            label,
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

// ─────────────────────────────────────────────────────────────── Store

fn app_kind_title(app: &App, kind: &str) -> String {
    app.kinds()
        .into_iter()
        .find(|k| k.id == kind)
        .map(|k| k.title)
        .unwrap_or_else(|| kind.to_string())
}

fn app_card<'a>(app: &App, p: Palette, it: &Item, kind_title: &str) -> Element<'a, Message> {
    let pending = app.pending_action(it);
    let title = if it.name.is_empty() {
        it.id.clone()
    } else {
        it.name.clone()
    };
    let summary = if it.summary.is_empty() {
        if it.version.is_empty() {
            String::new()
        } else {
            format!("Version {}", it.version)
        }
    } else {
        it.summary.clone()
    };
    let mut head = row![]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    head = head.push(
        container(
            text(title.clone())
                .size(ui::TEXT_LG)
                .font(ui::semibold())
                .color(p.text())
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        )
        .width(Length::Fill),
    );
    if !kind_title.is_empty() {
        head = head.push(ui::pill(p, kind_title, "neutral"));
    }
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    body.push(head.into());
    if !summary.is_empty() {
        body.push(ui::wrapping_text(
            p,
            summary,
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut buttons = Row::new().spacing(6).align_y(Alignment::Center);
    if !it.installed && !it.needs_setup {
        buttons = buttons.push(ui::button(
            p,
            if pending == "install" {
                "Installing…"
            } else {
                "Install"
            },
            ButtonKind::Primary,
            if !it.missing && pending.is_empty() {
                Some(Message::Install(it.clone()))
            } else {
                None
            },
        ));
    }
    if !pending.is_empty() {
        buttons = buttons.push(ui::button(
            p,
            "Cancel",
            ButtonKind::Ghost,
            Some(Message::CancelPending(format!("{}:{}", it.kind, it.id))),
        ));
    }
    if !it.installed && it.needs_setup {
        buttons = buttons.push(ui::button(
            p,
            "Set up in Asima Setup",
            ButtonKind::Secondary,
            Some(Message::OpenSetup(kind_of(&it.kind))),
        ));
    }
    buttons = buttons.push(ui::button(
        p,
        "Details",
        ButtonKind::Ghost,
        Some(Message::Details(it.clone())),
    ));
    if it.installed {
        buttons = buttons.push(ui::button(
            p,
            "Open",
            ButtonKind::Secondary,
            Some(Message::Open(it.clone())),
        ));
    }
    if it.installed {
        buttons = buttons.push(ui::button(
            p,
            if pending == "remove" {
                "Removing…"
            } else {
                "Remove"
            },
            ButtonKind::Ghost,
            if pending.is_empty() {
                Some(Message::Remove(it.clone()))
            } else {
                None
            },
        ));
    }
    body.push(buttons.into());
    let inner = column(body).spacing(4).width(Length::Fill);
    let content = container(inner).padding(14.0).width(Length::Fill);
    container(content)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(p.surface())),
            border: iced::Border {
                color: p.border(),
                width: 1.0,
                radius: ui::RADIUS_L.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn tool_owned(s: &str) -> &'static str {
    match s {
        "unused" => "unused",
        "repair" => "repair",
        "cleanup" => "cleanup",
        "garbage" => "garbage",
        "launch" => "launch",
        "stop" => "stop",
        "fdroid" => "fdroid",
        "removeandroid" => "removeandroid",
        "faugus" => "faugus",
        _ => "unused",
    }
}

fn tool_str(kind: &str) -> &'static str {
    match kind {
        "flatpak" => "flatpak",
        "appimage" => "appimage",
        "nix" => "nix",
        "android" => "android",
        "windows" => "windows",
        _ => "flatpak",
    }
}

fn kind_of(kind: &str) -> &'static str {
    match kind {
        "flatpak" => "flatpak",
        "snap" => "snap",
        "appimage" => "appimage",
        "android" => "android",
        "windows" => "windows",
        "containers" => "containers",
        "nix" => "nix",
        "homebrew" => "homebrew",
        "python" => "python",
        "node" => "node",
        "rust" => "rust",
        "go" => "go",
        "conda" => "conda",
        _ => "flatpak",
    }
}

fn store_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let category_title = app
        .ac
        .purposes()
        .into_iter()
        .find(|(id, _, _)| *id == app.ac.purpose)
        .map(|(_, t, _)| t.to_string())
        .unwrap_or_default();
    let title = if !app.ac.query.is_empty() {
        format!("Results for “{}”", app.ac.query)
    } else if app.ac.purpose == "all" {
        "Explore".into()
    } else {
        category_title
    };
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        &title,
        "Every kind of software for Linux in one place: sandboxed apps, Android and Windows apps, and developer tools.",
        vec![],
    )];
    let loading = app.ac.rows.iter().any(|r| r.state == "loading");
    if loading {
        children.push(
            row![ui::ui_text(
                p,
                "Looking through the catalogues…",
                ui::TEXT_MD,
                Weight::Normal,
                Tone::Muted
            )]
            .into(),
        );
    }
    let groups: Vec<&DataRow> = app.ac.rows.iter().filter(|r| !r.items.is_empty()).collect();
    for (gi, group) in groups.iter().enumerate() {
        let mut header_el = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        header_el = header_el.push(ui::ui_text(
            p,
            group.title.clone(),
            ui::TEXT_MD,
            Weight::Semibold,
            Tone::Normal,
        ));
        header_el = header_el.push(
            container(ui::ui_text(
                p,
                group.subtitle.clone(),
                ui::TEXT_XS,
                Weight::Normal,
                Tone::Muted,
            ))
            .width(Length::Fill),
        );
        header_el = header_el.push(ui::pill(p, group.items.len().to_string(), "neutral"));
        let header_el: Element<'a, Message> = header_el.into();
        let mut cards = Vec::new();
        for it in &group.items {
            cards.push(app_card(app, p, it, &group.title));
        }
        let mut grid_rows: Vec<Element<'a, Message>> = Vec::new();
        let mut iter = cards.into_iter();
        while let Some(first) = iter.next() {
            let second = iter.next();
            let mut r = row![]
                .spacing(28)
                .width(Length::Fill)
                .align_y(Alignment::Start);
            r = r.push(container(first).width(Length::Fill));
            if let Some(second) = second {
                r = r.push(container(second).width(Length::Fill));
            } else {
                r = r.push(Space::new().width(Length::Fill));
            }
            grid_rows.push(r.into());
        }
        let mut col = column![header_el].spacing(12).width(Length::Fill);
        for r in grid_rows {
            col = col.push(r);
        }
        let _ = gi;
        children.push(col.into());
    }
    let total_items: usize = app.ac.rows.iter().map(|r| r.items.len()).sum();
    if !loading && total_items == 0 {
        children.push(ui::wrapping_text(
            p,
            if !app.ac.query.is_empty() {
                "Nothing found. Try another word, or a kind of software's own name for it."
            } else {
                "Nothing to show here yet."
            },
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let not_setup: Vec<&DataRow> = app.ac.rows.iter().filter(|r| r.state == "setup").collect();
    if !not_setup.is_empty() {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for (i, r) in not_setup.iter().enumerate() {
            let subtitle = if r.kind == "android" {
                "Downloads Android once (about 1 GB); then F-Droid's apps install here.".to_string()
            } else if r.kind == "windows" {
                "Faugus Launcher comes from Flathub and runs Windows programs and games with Proton."
                    .into()
            } else if r.kind == "snap" {
                "The Snap service starts by itself when it's first used; try again in a moment."
                    .into()
            } else {
                r.subtitle.clone()
            };
            let mut rr = row![]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            rr = rr.push(
                container(
                    column![
                        ui::ui_text(
                            p,
                            r.title.clone(),
                            ui::TEXT_MD,
                            Weight::Medium,
                            Tone::Normal
                        ),
                        ui::wrapping_text(p, subtitle, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill),
            );
            if r.kind != "snap" {
                rr = rr.push(ui::button(
                    p,
                    "Set up in Asima Setup",
                    ButtonKind::Secondary,
                    Some(Message::OpenSetup(kind_of(&r.kind))),
                ));
            }
            body.push(rr.into());
            if i + 1 < not_setup.len() {
                body.push(divider(p));
            }
        }
        children.push(ui::titled_card(
            p,
            "More kinds of software",
            "Set up once, then their apps appear here. Installing one of their apps sets them up too.",
            "info",
            None,
            vec![],
            body,
        ));
    }
    for r in &app.ac.rows {
        if (r.state == "error" || !r.message.is_empty()) && r.state != "setup" {
            children.push(ui::wrapping_text(
                p,
                format!("{}: {}", r.title, r.message),
                ui::TEXT_SM,
                Weight::Normal,
                if r.state == "error" {
                    Tone::Warn
                } else {
                    Tone::Muted
                },
            ));
        }
    }
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Details

fn fact<'a>(p: Palette, label: &str, value: &str) -> Element<'a, Message> {
    column![
        ui::ui_text(p, label, ui::TEXT_SM, Weight::Normal, Tone::Muted),
        ui::ui_text(p, value, ui::TEXT_MD, Weight::Medium, Tone::Normal),
    ]
    .spacing(2)
    .into()
}

fn details_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let d: &Details = &app.ac.details;
    let it = &d.item;
    let pending = app.pending_action(it);
    let mut actions: Vec<Element<'a, Message>> = vec![ui::button(
        p,
        "Back",
        ButtonKind::Ghost,
        Some(Message::CloseDetails),
    )];
    if !it.installed && !it.needs_setup {
        actions.push(ui::button(
            p,
            if pending == "install" {
                "Installing…"
            } else {
                "Install"
            },
            ButtonKind::Primary,
            if !it.missing && pending.is_empty() {
                Some(Message::Install(it.clone()))
            } else {
                None
            },
        ));
    }
    if !pending.is_empty() {
        actions.push(ui::button(
            p,
            "Cancel",
            ButtonKind::Ghost,
            Some(Message::CancelPending(format!("{}:{}", it.kind, it.id))),
        ));
    }
    if it.installed {
        actions.push(ui::button(
            p,
            "Open",
            ButtonKind::Secondary,
            Some(Message::Open(it.clone())),
        ));
    }
    if it.installed {
        actions.push(ui::button(
            p,
            if pending == "remove" {
                "Removing…"
            } else {
                "Remove"
            },
            ButtonKind::Ghost,
            if pending.is_empty() {
                Some(Message::Remove(it.clone()))
            } else {
                None
            },
        ));
    }
    let mut children: Vec<Element<'a, Message>> =
        vec![page_header(p, &d.name, &d.summary, actions)];

    let mut facts: Vec<Element<'a, Message>> = Vec::new();
    if !d.developer.is_empty() {
        facts.push(fact(p, "Made by", &d.developer));
    }
    if let Some(r) = d.rating {
        if r.total > 0 {
            facts.push(fact(
                p,
                "Ratings",
                &format!("★ {:.1} · {} rating(s)", r.average, r.total),
            ));
        }
    }
    if !d.version.is_empty() {
        facts.push(fact(p, "Version", &d.version));
    }
    if !d.license.is_empty() {
        facts.push(fact(p, "Licence", &d.license));
    }
    if d.download_size > 0.0 {
        facts.push(fact(p, "Download", &ui::bytes(d.download_size)));
    }
    if d.installed_size > 0.0 {
        facts.push(fact(p, "On disk", &ui::bytes(d.installed_size)));
    }
    let kind_title = app_kind_title(app, &d.kind);
    if !kind_title.is_empty() {
        facts.push(fact(p, "Kind", &kind_title));
    }
    let mut fact_rows: Vec<Element<'a, Message>> = Vec::new();
    let mut fi = facts.into_iter();
    while let Some(a) = fi.next() {
        let b = fi.next();
        let mut r = row![].spacing(24).width(Length::Fill);
        r = r.push(container(a).width(Length::Fill));
        if let Some(b) = b {
            r = r.push(container(b).width(Length::Fill));
        } else {
            r = r.push(Space::new().width(Length::Fill));
        }
        fact_rows.push(r.into());
    }
    let mut info_body: Vec<Element<'a, Message>> = fact_rows;
    if !d.homepage.is_empty() {
        info_body.push(
            row![ui::button(
                p,
                "Website",
                ButtonKind::Ghost,
                Some(Message::OpenUrl(d.homepage.clone())),
            )]
            .into(),
        );
    }
    children.push(ui::card(
        p,
        column(info_body).spacing(12).width(Length::Fill),
    ));

    if d.loading {
        children.push(ui::ui_text(
            p,
            "Loading the app's details…",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    if !d.screenshots.is_empty() {
        children.push(ui::wrapping_text(
            p,
            format!(
                "{} screenshot(s) from Flathub: {}",
                d.screenshots.len(),
                d.screenshots.join(" · ")
            ),
            ui::TEXT_XS,
            Weight::Normal,
            Tone::Subtle,
        ));
    }
    if !d.description.is_empty() {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for para in &d.description {
            body.push(ui::wrapping_text(
                p,
                para.clone(),
                ui::TEXT_MD,
                Weight::Normal,
                Tone::Normal,
            ));
        }
        children.push(ui::titled_card(p, "About", "", "info", None, vec![], body));
    }
    if d.kind == "flatpak" && !d.permissions.is_empty() {
        let risky = d.permissions.iter().any(|x| x.risky);
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for (i, Permission { title, risky, .. }) in d.permissions.iter().enumerate() {
            body.push(ui::list_row(
                p,
                title.clone(),
                "",
                if *risky { "Worth knowing" } else { "" },
                if *risky { "warn" } else { "neutral" },
            ));
            if i + 1 < d.permissions.len() {
                body.push(divider(p));
            }
        }
        let mut acts: Vec<Element<'a, Message>> = Vec::new();
        if it.installed {
            acts.push(ui::button(
                p,
                "Change",
                ButtonKind::Ghost,
                Some(Message::OpenFlatpakSettings),
            ));
        }
        let desktop_note = if std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_lowercase()
            .contains("cosmic")
        {
            "Flatseal"
        } else {
            "System Settings"
        };
        children.push(ui::titled_card(
            p,
            "What it may use",
            format!(
                "Flatpak apps run in a sandbox and reach only what is listed here. You can take permissions away in {desktop_note}."
            ),
            if risky { "warn" } else { "ok" },
            None,
            acts,
            body,
        ));
    }
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Installed

fn queue_card<'a>(app: &App, p: Palette, actions_filter: &[&str]) -> Option<Element<'a, Message>> {
    let job = app.job();
    let entries: Vec<&asimaos_appcenter::types::QueueEntry> = job
        .queue
        .iter()
        .filter(|e| actions_filter.contains(&e.action.as_str()))
        .collect();
    if entries.is_empty() {
        return None;
    }
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let value = if e.running {
            if job.percent >= 0 {
                format!("{} %", job.percent)
            } else {
                "Now".into()
            }
        } else {
            "Waiting".into()
        };
        let mut rr = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        rr = rr.push(
            container(
                column![ui::ui_text(
                    p,
                    e.title.clone(),
                    ui::TEXT_MD,
                    Weight::Medium,
                    Tone::Normal
                ),]
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        rr = rr.push(ui::ui_text(
            p,
            value,
            ui::TEXT_SM,
            Weight::Semibold,
            Tone::Muted,
        ));
        rr = rr.push(ui::button(
            p,
            if e.running && job.cancelling {
                "Cancelling…"
            } else {
                "Cancel"
            },
            ButtonKind::Ghost,
            if e.running && job.cancelling {
                None
            } else {
                Some(Message::CancelJob(e.index))
            },
        ));
        body.push(rr.into());
        if i + 1 < entries.len() {
            body.push(divider(p));
        }
    }
    Some(ui::titled_card(
        p,
        "In the queue",
        format!(
            "{} change(s): they run one after another, also with the window closed.",
            entries.len()
        ),
        "accent",
        None,
        vec![],
        body,
    ))
}

fn installed_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Installed",
        "Everything installed on this computer, of every kind, and the tools to keep it tidy.",
        vec![ui::button(
            p,
            "Look again",
            ButtonKind::Ghost,
            Some(Message::RefreshInstalled),
        )],
    )];
    if let Some(q) = queue_card(app, p, &["install", "remove"]) {
        children.push(q);
    }
    children.push(ui::titled_card(
        p,
        "Free up space",
        "Removes what no app needs any more: unused Flatpak runtimes, Nix program versions older than 30 days, AppImage leftovers and App Center's own downloads. Your apps and files stay.",
        "accent",
        None,
        vec![ui::button(
            p,
            "Free up space",
            ButtonKind::Secondary,
            Some(Message::FreeUpSpace),
        )],
        vec![],
    ));
    for r in app
        .ac
        .installed
        .iter()
        .filter(|r| !r.items.is_empty() || !r.tools.is_empty())
    {
        let mut actions: Vec<Element<'a, Message>> = Vec::new();
        for t in &r.tools {
            let kind = tool_str(&r.kind);
            let tool = tool_owned(&t.id);
            let msg = if r.kind == "android" && t.id == "removeandroid" {
                Message::Tool("android", "removeandroid")
            } else {
                Message::Tool(kind, tool)
            };
            actions.push(ui::button(p, t.title.clone(), ButtonKind::Ghost, Some(msg)));
        }
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for (i, it) in r.items.iter().enumerate() {
            let sub = if it.missing {
                "Its file is gone: “Clean up the menu” removes the entry".to_string()
            } else {
                let mut parts: Vec<String> = Vec::new();
                if !it.version.is_empty() {
                    parts.push(format!("Version {}", it.version));
                }
                if !it.summary.is_empty() {
                    parts.push(it.summary.clone());
                }
                parts.join(" · ")
            };
            let mut rr = row![]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            rr = rr.push(
                container(
                    column![
                        ui::ui_text(
                            p,
                            if it.name.is_empty() {
                                it.id.clone()
                            } else {
                                it.name.clone()
                            },
                            ui::TEXT_MD,
                            Weight::Medium,
                            Tone::Normal
                        ),
                        if sub.is_empty() {
                            Space::new().height(Length::Fixed(0.0)).into()
                        } else {
                            ui::wrapping_text(p, sub, ui::TEXT_SM, Weight::Normal, Tone::Muted)
                        },
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill),
            );
            if !it.missing {
                rr = rr.push(ui::button(
                    p,
                    "Open",
                    ButtonKind::Ghost,
                    Some(Message::Open(it.clone())),
                ));
            }
            rr = rr.push(ui::button(
                p,
                "Remove",
                ButtonKind::Ghost,
                Some(Message::Remove(it.clone())),
            ));
            body.push(rr.into());
            if i + 1 < r.items.len() {
                body.push(divider(p));
            }
        }
        children.push(ui::titled_card(
            p,
            &r.title,
            format!("{} installed", r.items.len()),
            "info",
            None,
            actions,
            body,
        ));
    }
    let not_ready: Vec<asimaos_appcenter::types::KindInfo> = app
        .kinds()
        .into_iter()
        .filter(|k| !k.ready && k.available)
        .collect();
    if !not_ready.is_empty() {
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for (i, k) in not_ready.iter().enumerate() {
            let mut rr = row![]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            rr = rr.push(
                container(ui::ui_text(
                    p,
                    k.title.clone(),
                    ui::TEXT_MD,
                    Weight::Medium,
                    Tone::Normal,
                ))
                .width(Length::Fill),
            );
            if k.id != "snap" {
                rr = rr.push(ui::button(
                    p,
                    "Set up in Asima Setup",
                    ButtonKind::Secondary,
                    Some(Message::OpenSetup(kind_of(&k.id))),
                ));
            }
            body.push(rr.into());
            if i + 1 < not_ready.len() {
                body.push(divider(p));
            }
        }
        children.push(ui::titled_card(
            p,
            "More kinds of software",
            "Each is set up once, in your home folder or as an app, without changing the system itself.",
            "neutral",
            None,
            vec![],
            body,
        ));
    }
    children.push(ui::titled_card(
        p,
        "Keep the previous AppImage when one is updated",
        "The file before the update stays in Applications/.previous, to go back to by hand. “Free up space” removes them.",
        "info",
        None,
        vec![switch(p, app.ac.keep_previous, Some(Message::KeepPrevious(!app.ac.keep_previous)))],
        vec![],
    ));
    children.push(ui::titled_card(
        p,
        "Keep Flatpak apps' caches in memory",
        "Apps start and browse faster and the disk is written to less; their caches are empty after each restart. Game launchers and Faugus Launcher keep theirs on the disk.",
        "info",
        None,
        vec![switch(p, app.ac.caches_in_memory(), Some(Message::CachesInMemory(!app.ac.caches_in_memory())))],
        vec![],
    ));
    children.push(ui::titled_card(
        p,
        "Containers next to Distrobox",
        "JuNest: Arch Linux in your home folder, without root and without Podman.",
        "neutral",
        None,
        vec![ui::button(
            p,
            "Set up JuNest in Asima Setup",
            ButtonKind::Ghost,
            Some(Message::OpenSetup("containers")),
        )],
        vec![],
    ));
    let entries = app_ac_history(app);
    let mut hist_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, e) in entries.iter().take(30).enumerate() {
        hist_body.push(ui::list_row(
            p,
            e.title.clone(),
            format!("{} · {}", e.when, e.message),
            "",
            if e.ok { "ok" } else { "error" },
        ));
        if i + 1 < entries.len().min(30) {
            hist_body.push(divider(p));
        }
    }
    if entries.is_empty() {
        hist_body.push(ui::ui_text(
            p,
            "Nothing yet.",
            ui::TEXT_MD,
            Weight::Normal,
            Tone::Muted,
        ));
    }
    let mut hist_actions: Vec<Element<'a, Message>> = Vec::new();
    if !entries.is_empty() {
        hist_actions.push(ui::button(
            p,
            "Clear",
            ButtonKind::Ghost,
            Some(Message::ClearHistory),
        ));
    }
    children.push(ui::titled_card(
        p,
        "History",
        "What App Center installed, updated and removed, newest first.",
        "info",
        None,
        hist_actions,
        hist_body,
    ));
    page(p, children)
}

fn app_ac_history(app: &App) -> Vec<asimaos_appcenter::types::HistoryEntry> {
    if app.demo {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = now;
        vec![
            asimaos_appcenter::types::HistoryEntry {
                when: "Today".into(),
                title: "Install Krita".into(),
                message: "Krita is installed.".into(),
                ok: true,
            },
            asimaos_appcenter::types::HistoryEntry {
                when: "Yesterday".into(),
                title: "Update 4 Flatpak apps".into(),
                message: "Everything is up to date.".into(),
                ok: true,
            },
        ]
    } else {
        let text = std::fs::read_to_string(format!(
            "{}/asimaos-appcenter/history.jsonl",
            std::env::var("XDG_DATA_HOME")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!(
                    "{}/.local/share",
                    std::env::var("HOME").unwrap_or_default()
                ))
        ))
        .unwrap_or_default();
        let mut out: Vec<asimaos_appcenter::types::HistoryEntry> = text
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .map(|v| asimaos_appcenter::types::HistoryEntry {
                when: String::new(),
                title: v["title"].as_str().unwrap_or("").to_string(),
                message: v["message"].as_str().unwrap_or("").to_string(),
                ok: v["ok"].as_bool().unwrap_or(false),
            })
            .collect();
        out.reverse();
        out.truncate(30);
        out
    }
}

// ─────────────────────────────────────────────────────────────── Updates

fn updates_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let checking = app.ac.updates.checking;
    let total = app.ac.updates.total;
    let subtitle = if total > 0 {
        format!("{total} update(s) ready to install.")
    } else if checking {
        "Looking for updates…".into()
    } else {
        "Your apps are up to date.".into()
    };
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Updates",
        &subtitle,
        vec![
            ui::button(
                p,
                "Check again",
                ButtonKind::Ghost,
                if checking {
                    None
                } else {
                    Some(Message::CheckUpdates)
                },
            ),
            ui::button(
                p,
                "Update all",
                ButtonKind::Primary,
                Some(Message::UpdateAll),
            ),
        ],
    )];
    if let Some(q) = queue_card(app, p, &["update"]) {
        children.push(q);
    }
    for k in &app.ac.updates.kinds {
        let mut names = k.names.clone();
        if names.len() > 8 {
            names.truncate(8);
            names.push("…".into());
        }
        let kind: &'static str = kind_of(&k.kind);
        children.push(
            row![
                container(
                    column![
                        ui::ui_text(
                            p,
                            k.title.clone(),
                            ui::TEXT_MD,
                            Weight::Medium,
                            Tone::Normal
                        ),
                        ui::wrapping_text(
                            p,
                            names.join(" · "),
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
                    format!("{} update(s)", k.count),
                    ui::TEXT_SM,
                    Weight::Semibold,
                    Tone::Normal
                ),
                ui::button(
                    p,
                    "Update",
                    ButtonKind::Ghost,
                    Some(Message::UpdateKind(kind)),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into(),
        );
    }
    children.push(ui::banner(
        p,
        "Not counted, but updated with “Update all”",
        "Nix programs, Python, Rust, Go and Conda tools, and the containers' own packages. Android apps update in F-Droid, Windows programs in Faugus Launcher.",
        "info",
    ));
    children.push(ui::titled_card(
        p,
        "Asima OS itself",
        "Updates of the system come as one file, installed with Asima Updater.",
        "ok",
        None,
        vec![ui::button(
            p,
            "Open Asima Updater",
            ButtonKind::Ghost,
            Some(Message::OpenUpdater),
        )],
        vec![],
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── Sources

fn sources_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        "Sources",
        "Where your apps come from. A source switched off leaves Explore, the categories and the search; apps you have from it stay installed.",
        vec![],
    )];
    let mut kinds_body: Vec<Element<'a, Message>> = Vec::new();
    let srcs: Vec<Source> = app.sources();
    for (i, s) in srcs.iter().enumerate() {
        let subtitle = if !s.ready && s.needs_setup {
            format!("{}. Set up in Asima Setup.", s.detail)
        } else if !s.ready {
            format!("{}. Not set up yet.", s.detail)
        } else {
            s.detail.clone()
        };
        let mut rr = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        rr = rr.push(
            container(
                column![
                    ui::ui_text(
                        p,
                        format!("{} · {}", s.title, s.source),
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::wrapping_text(p, subtitle, ui::TEXT_SM, Weight::Normal, Tone::Muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .width(Length::Fill),
        );
        if !s.ready && s.needs_setup {
            let kind: &'static str = kind_of(&s.kind);
            rr = rr.push(ui::button(
                p,
                "Asima Setup",
                ButtonKind::Ghost,
                Some(Message::OpenSetup(kind)),
            ));
        }
        rr = rr.push(switch(
            p,
            s.enabled,
            Some(Message::SetSourceEnabled(s.kind.clone(), !s.enabled)),
        ));
        kinds_body.push(rr.into());
        if i + 1 < srcs.len() {
            kinds_body.push(divider(p));
        }
    }
    children.push(ui::titled_card(
        p,
        "Kinds of software",
        "",
        "neutral",
        None,
        vec![],
        kinds_body,
    ));

    let mut remotes_body: Vec<Element<'a, Message>> = Vec::new();
    for (i, r) in app.remotes().iter().enumerate() {
        let shipped = r.name == "flathub" && r.installation == "system";
        let mut rr = row![]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        rr = rr.push(
            container(
                column![
                    ui::ui_text(
                        p,
                        r.title.clone(),
                        ui::TEXT_MD,
                        Weight::Medium,
                        Tone::Normal
                    ),
                    ui::wrapping_text(
                        p,
                        format!(
                            "{} · {}",
                            r.url,
                            if r.installation == "user" {
                                "only for you"
                            } else {
                                "for everyone"
                            }
                        ),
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
        if shipped {
            rr = rr.push(ui::pill(p, "Comes with Asima OS", "neutral"));
        } else {
            rr = rr.push(ui::button(
                p,
                "Remove",
                ButtonKind::Ghost,
                Some(Message::RemoveRemote(
                    r.name.clone(),
                    r.installation.clone(),
                )),
            ));
            rr = rr.push(switch(
                p,
                r.enabled,
                Some(Message::SetRemoteEnabled(
                    r.name.clone(),
                    r.installation.clone(),
                    !r.enabled,
                )),
            ));
        }
        remotes_body.push(rr.into());
        if i + 1 < app.remotes().len() {
            remotes_body.push(divider(p));
        }
    }
    let add_row = row![
        container(ui::text_input_field(
            p,
            "Name, e.g. kde-nightly",
            &app.remote_name,
            Message::RemoteName,
            false,
        ))
        .width(Length::Fixed(200.0)),
        container(ui::text_input_field(
            p,
            "https://… (.flatpakrepo or the repository)",
            &app.remote_url,
            Message::RemoteUrl,
            false,
        ))
        .width(Length::Fill),
        ui::button(
            p,
            "Add",
            ButtonKind::Secondary,
            if !app.remote_name.is_empty() && app.remote_url.starts_with("https://") {
                Some(Message::AddRemote)
            } else {
                None
            },
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    remotes_body.push(Space::new().height(Length::Fixed(4.0)).into());
    remotes_body.push(add_row.into());
    children.push(ui::titled_card(
        p,
        "Flatpak sources",
        "Flathub comes with Asima OS. Sources you add bring their own apps to Flatpak's results; add only sources you trust, and remove them when you like.",
        "neutral",
        None,
        vec![],
        remotes_body,
    ));

    let mut cat_body: Vec<Element<'a, Message>> = Vec::new();
    for c in app.catalogues() {
        let added = app
            .catalogue_edit
            .get(&c.id)
            .cloned()
            .unwrap_or_else(|| c.added.clone());
        let mut head = row![]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        head = head.push(ui::ui_text(
            p,
            c.title.clone(),
            ui::TEXT_MD,
            Weight::Medium,
            Tone::Normal,
        ));
        head = head.push(
            container(ui::wrapping_text(
                p,
                c.url.clone(),
                ui::TEXT_SM,
                Weight::Normal,
                Tone::Muted,
            ))
            .width(Length::Fill),
        );
        if !c.added.is_empty() {
            head = head.push(ui::pill(
                p,
                if c.first { "Yours first" } else { "Also yours" },
                "accent",
            ));
        }
        cat_body.push(head.into());
        let cid = c.id.clone();
        let save_id = c.id.clone();
        let mut edit_row = row![
            container(ui::text_input_field(
                p,
                "Also try: https://…",
                &added,
                move |v| Message::CatalogueEdit(cid.clone(), v),
                false,
            ))
            .width(Length::Fill),
            ui::button(
                p,
                "Save",
                ButtonKind::Secondary,
                if added.starts_with("https://") && added != c.added {
                    Some(Message::SaveCatalogue(save_id))
                } else {
                    None
                },
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        if !c.added.is_empty() {
            edit_row = edit_row.push(ui::button(
                p,
                "Remove",
                ButtonKind::Ghost,
                Some(Message::RemoveCatalogue(c.id.clone())),
            ));
        }
        cat_body.push(edit_row.into());
        if !c.added.is_empty() {
            cat_body.push(switch_row(
                p,
                "Use mine first".into(),
                c.first,
                Message::SetCatalogueFirst(c.id.clone(), !c.first),
            ));
        }
        cat_body.push(Space::new().height(Length::Fixed(6.0)).into());
    }
    children.push(ui::titled_card(
        p,
        "Where App Center looks things up",
        "This version's addresses stay as they are. You can add another one for each (a mirror, or a service's new home): it is tried when this version's address doesn't answer, or first when you choose.",
        "neutral",
        None,
        vec![],
        cat_body,
    ));
    page(p, children)
}

// ─────────────────────────────────────────────────────────────── File & About

fn file_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let f = &app.ac.file;
    let mut children: Vec<Element<'a, Message>> = vec![page_header(
        p,
        if f.title.is_empty() {
            "App file"
        } else {
            &f.title
        },
        &f.name,
        vec![],
    )];
    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    if f.ok {
        actions.push(ui::button(
            p,
            "Install",
            ButtonKind::Primary,
            Some(Message::InstallFile),
        ));
    }
    let mut body: Vec<Element<'a, Message>> = vec![ui::list_row(
        p,
        "Where it is",
        f.path.clone(),
        ui::bytes(f.size),
        "neutral",
    )];
    if f.kind == "appimage" {
        body.push(ui::list_row(
            p,
            "Also a command in the terminal",
            "For programs used in a terminal: typed by name, like any other command.",
            "",
            "neutral",
        ));
        body.push(switch_row(
            p,
            "Also a command in the terminal".into(),
            app.file_as_command,
            Message::ToggleFileCommand(!app.file_as_command),
        ));
    }
    children.push(ui::titled_card(
        p,
        &f.name,
        &f.detail,
        if f.ok { "accent" } else { "warn" },
        None,
        actions,
        body,
    ));
    if !f.problem.is_empty() {
        children.push(ui::banner(
            p,
            "This file can't be installed",
            f.problem.clone(),
            "warn",
        ));
    }
    page(p, children)
}

fn about_page<'a>(app: &App, p: Palette) -> Element<'a, Message> {
    let app_card = column![
        ui::ui_text(
            p,
            "Asima App Center",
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
            "Every kind of software for Linux in one place. Made by the Asima OS team. Free software under the GNU General Public License, version 3 or later.",
            ui::TEXT_SM,
            Weight::Normal,
            Tone::Muted,
        ),
    ]
    .spacing(4);
    let _ = app;
    page(
        p,
        vec![page_header(p, "About", "", vec![]), ui::card(p, app_card)],
    )
}

// ─────────────────────────────────────────────────────────────── overlays

fn confirm_layer<'a>(p: Palette, c: &Confirm) -> Element<'a, Message> {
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
    let buttons = row![
        ui::button(p, "Cancel", ButtonKind::Ghost, Some(Message::ConfirmCancel)),
        ui::button(
            p,
            c.confirm_text.clone(),
            if c.tone == "error" {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
            Some(Message::ConfirmYes),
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

#[allow(dead_code)]
fn _unused(
    _: scrollable::Direction,
    _: &Details,
    _: &Confirm,
    _: &asimaos_appcenter::types::HistoryEntry,
) {
}
