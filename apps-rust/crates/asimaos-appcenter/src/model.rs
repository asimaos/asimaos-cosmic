//! Asima App Center's UI state: the pages, the search, the details page, the sources form, the
//! file page and the queue, around the shared software engine.

use asimaos_appcenter::engine::Engine;
use asimaos_appcenter::types::*;
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Store,
    Installed,
    Updates,
    File,
    Sources,
    About,
}

impl Page {
    pub fn key(&self) -> &'static str {
        match self {
            Page::Store => "store",
            Page::Installed => "installed",
            Page::Updates => "updates",
            Page::File => "file",
            Page::Sources => "sources",
            Page::About => "about",
        }
    }
    pub fn from_key(k: &str) -> Page {
        match k {
            "installed" => Page::Installed,
            "updates" => Page::Updates,
            "file" => Page::File,
            "sources" => Page::Sources,
            "about" => Page::About,
            _ => Page::Store,
        }
    }
}

pub struct Confirm {
    pub title: String,
    pub text: String,
    pub confirm_text: String,
    pub tone: &'static str,
    pub action: ConfirmAction,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum ConfirmAction {
    Remove(Item),
    RemoveRemote(String, String),
}

pub struct App {
    pub ac: Engine,
    pub demo: bool,
    pub dark: bool,
    pub page: Page,
    pub category: String,
    pub search_text: String,
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: Instant,
    pub remote_name: String,
    pub remote_url: String,
    pub catalogue_edit: std::collections::HashMap<String, String>,
    pub file_as_command: bool,
    pub confirm: Option<Confirm>,
    pub toast: Option<(String, String)>,
    pub auto_update: bool,
    pub page_key: String,
    pub quit: bool,
    pub window_visible: bool,
    pub initial_page: Page,
    pub refresh_sources_once: bool,
}

impl App {
    pub fn new(
        demo: bool,
        dark: bool,
        page: &str,
        state: &str,
        file: Option<String>,
        search: Option<String>,
        update_all: bool,
    ) -> Self {
        let mut ac = Engine::new(demo, true);
        if demo && !state.is_empty() {
            ac.set_demo_state(state);
        }
        if let Some(f) = file.clone() {
            ac.open_file(&f);
        }
        if update_all {
            ac.update_all();
        }
        if let Some(s) = search.clone() {
            ac.search(&s);
        }
        let initial_page = if search.is_some() {
            Page::Store
        } else if file.is_some() {
            Page::File
        } else {
            Page::from_key(page)
        };
        let mut catalogue_edit = std::collections::HashMap::new();
        for c in ac.catalogues() {
            catalogue_edit.insert(c.id.clone(), c.added.clone());
        }
        Self {
            ac,
            demo,
            dark,
            page: initial_page.clone(),
            category: "all".into(),
            search_text: search.clone().unwrap_or_default(),
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: Instant::now(),
            remote_name: String::new(),
            remote_url: String::new(),
            catalogue_edit,
            file_as_command: false,
            confirm: None,
            toast: None,
            auto_update: update_all,
            page_key: initial_page.key().to_string(),
            quit: false,
            window_visible: true,
            initial_page: initial_page.clone(),
            refresh_sources_once: initial_page == Page::Sources,
        }
    }

    pub fn palette(&self) -> asimaos_ui::Palette {
        if self.dark {
            asimaos_ui::Palette::dark()
        } else {
            asimaos_ui::Palette::light()
        }
    }

    pub fn job(&self) -> JobView {
        self.ac.job()
    }

    pub fn pending_action(&self, it: &Item) -> String {
        self.ac
            .pending
            .get(&format!("{}:{}", it.kind, it.id))
            .cloned()
            .unwrap_or_default()
    }

    pub fn on_tick(&mut self) {
        self.ac.poll();
        for (msg, tone) in self.ac.take_toasts() {
            self.toast = Some((msg, tone));
        }
        if self.refresh_sources_once {
            self.refresh_sources_once = false;
            self.ac.refresh_sources();
        }
        if self.auto_update {
            self.auto_update = false;
        }
        let finished = self.ac.take_finished();
        for (title, message, _ok) in finished {
            if !self.window_visible && !self.demo {
                let _ = std::process::Command::new("notify-send")
                    .args(["-a", "Asima App Center", &title, &message])
                    .spawn();
            }
        }
        if !self.window_visible && !self.job().busy && !self.demo {
            self.quit = true;
        }
        let _ = self.ac.history_entries();
    }

    pub fn show_category(&mut self, id: &str) {
        self.category = id.to_string();
        self.search_text.clear();
        self.ac.set_purpose(id);
        self.ac.close_details();
        self.page = Page::Store;
        self.page_key = "store".into();
    }

    pub fn navigate(&mut self, key: &str) {
        self.ac.close_details();
        self.page = Page::from_key(key);
        self.page_key = key.to_string();
        if self.page == Page::Sources {
            self.ac.refresh_sources();
            self.catalogue_edit.clear();
            for c in self.ac.catalogues() {
                self.catalogue_edit.insert(c.id.clone(), c.added.clone());
            }
        }
    }

    pub fn do_search(&mut self) {
        let text = self.search_text.trim().to_string();
        if text.is_empty() {
            self.ac.set_purpose(&self.category.clone());
        } else {
            self.ac.search(&text);
        }
        self.ac.close_details();
        self.page = Page::Store;
        self.page_key = "store".into();
    }

    pub fn install(&mut self, it: &Item) {
        self.ac.install(it);
    }

    pub fn remove(&mut self, it: &Item) {
        self.confirm = Some(Confirm {
            title: format!("Remove {}?", it.name),
            text: if it.container {
                "The container and everything installed in it are deleted.".into()
            } else {
                "It is uninstalled; your own files stay.".into()
            },
            confirm_text: "Remove".into(),
            tone: "warn",
            action: ConfirmAction::Remove(it.clone()),
        });
    }

    pub fn confirm_yes(&mut self) {
        let Some(c) = self.confirm.take() else {
            return;
        };
        match c.action {
            ConfirmAction::Remove(it) => self.ac.remove(&it),
            ConfirmAction::RemoveRemote(name, inst) => self.ac.remove_remote(&name, &inst),
        }
    }

    pub fn open(&mut self, it: &Item) {
        self.ac.open(it);
    }

    pub fn tool(&mut self, kind: &str, tool: &str) {
        self.ac.tool(kind, tool);
    }

    pub fn show_details(&mut self, it: &Item) {
        self.ac.show_details(it);
    }

    pub fn close_details(&mut self) {
        self.ac.close_details();
    }

    pub fn details_active(&self) -> bool {
        !self.ac.details.id.is_empty()
    }

    pub fn sources(&self) -> Vec<Source> {
        self.ac.sources()
    }

    pub fn catalogues(&self) -> Vec<Catalogue> {
        self.ac.catalogues()
    }

    pub fn remotes(&self) -> &[Remote] {
        &self.ac.remotes
    }

    pub fn kinds(&self) -> Vec<KindInfo> {
        self.ac.kinds()
    }

    pub fn has_file(&self) -> bool {
        !self.ac.file.path.is_empty()
    }
}
