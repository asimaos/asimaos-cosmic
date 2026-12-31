//! Initial Setup's state (D59): the lists from the system (languages, keyboards, time zones), the
//! choices, the validation rules and the D-Bus calls that set the system up. Demo mode changes
//! nothing, like the Qt app.

use crate::tz;
use serde_json::{json, Value};
use std::collections::HashSet;
use zbus::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Language,
    Account,
    Finish,
}

impl Page {
    pub fn index(&self) -> usize {
        match self {
            Page::Language => 0,
            Page::Account => 1,
            Page::Finish => 2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub keywords: String,
    pub keyboard: String,
    pub timezone: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressState {
    Idle,
    Working,
    Done,
    Error,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub state: ProgressState,
    pub step: String,
    pub message: String,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            state: ProgressState::Idle,
            step: String::new(),
            message: String::new(),
        }
    }
}

pub struct App {
    pub demo: bool,
    pub dark: bool,
    pub page: Page,
    pub screenshot: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    pub delay_ms: u64,
    pub started: std::time::Instant,
    pub languages: Vec<Choice>,
    pub keyboards: Vec<Choice>,
    pub timezones: Vec<Choice>,
    pub language: String,
    pub keyboard: String,
    pub timezone: String,
    pub language_search: String,
    pub timezone_search: String,
    pub keyboard_touched: bool,
    pub timezone_touched: bool,
    pub full_name: String,
    pub username: String,
    pub hostname: String,
    pub username_touched: bool,
    pub hostname_touched: bool,
    pub password: String,
    pub password_repeat: String,
    pub progress: Progress,
    pub device_type: String,
    system_names: HashSet<String>,
}

const DEFAULT_LANGUAGE: &str = "en_US.UTF-8";
const DEFAULT_KEYBOARD: &str = "us";
const DEFAULT_TIMEZONE: &str = "UTC";

pub const MIN_PASSWORD: usize = 4;

/// Language defaults where the country alone doesn't say (same table as setupengine.cpp).
const LANGUAGE_DEFAULTS: &[(&str, &str, &str)] = &[
    ("en_US.UTF-8", "us", "America/New_York"),
    ("en_GB.UTF-8", "gb", "Europe/London"),
    ("en_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("en_AU.UTF-8", "us", "Australia/Sydney"),
    ("en_CA.UTF-8", "us", "America/Toronto"),
    ("fr_CA.UTF-8", "ca", "America/Toronto"),
    ("bn_BD.UTF-8", "bd", "Asia/Dhaka"),
    ("bn_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("hi_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("mr_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("ta_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("te_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("gu_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("kn_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("ml_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("pa_IN.UTF-8", "in:eng", "Asia/Kolkata"),
    ("ur_PK.UTF-8", "us", "Asia/Karachi"),
    ("ne_NP.UTF-8", "us", "Asia/Kathmandu"),
    ("ar_SA.UTF-8", "ara", "Asia/Riyadh"),
    ("es_MX.UTF-8", "latam", "America/Mexico_City"),
    ("nl_NL.UTF-8", "us", "Europe/Amsterdam"),
    ("pt_BR.UTF-8", "br", "America/Sao_Paulo"),
    ("ru_RU.UTF-8", "ru", "Europe/Moscow"),
    ("uk_UA.UTF-8", "ua", "Europe/Kyiv"),
    ("kk_KZ.UTF-8", "kz", "Asia/Almaty"),
    ("id_ID.UTF-8", "us", "Asia/Jakarta"),
    ("vi_VN.UTF-8", "us", "Asia/Ho_Chi_Minh"),
    ("th_TH.UTF-8", "us", "Asia/Bangkok"),
    ("zh_CN.UTF-8", "us", "Asia/Shanghai"),
    ("zh_TW.UTF-8", "us", "Asia/Taipei"),
    ("zh_HK.UTF-8", "us", "Asia/Hong_Kong"),
    ("es_US.UTF-8", "us", "America/New_York"),
];

const COMMON_KEYBOARDS: &[(&str, &str)] = &[
    ("us", "English (US)"),
    ("gb", "English (UK)"),
    ("in:eng", "English (India, with rupee)"),
    ("bd", "Bangla"),
    ("bd:probhat", "Bangla (Probhat)"),
    ("in:ben", "Bangla (India)"),
    ("in:bolnagri", "Hindi (Bolnagri)"),
    ("in:hin-wx", "Hindi (Wx)"),
    ("in:tam", "Tamil (InScript)"),
    ("in:tel", "Telugu"),
    ("ara", "Arabic"),
    ("de", "German"),
    ("ch", "German (Switzerland)"),
    ("es", "Spanish"),
    ("latam", "Spanish (Latin America)"),
    ("fr", "French"),
    ("it", "Italian"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
    ("br", "Portuguese (Brazil)"),
    ("pt", "Portuguese"),
    ("ru", "Russian"),
    ("ua", "Ukrainian"),
    ("se", "Swedish"),
    ("no", "Norwegian"),
    ("dk", "Danish"),
    ("fi", "Finnish"),
    ("tr", "Turkish"),
    ("cz", "Czech"),
    ("hu", "Hungarian"),
    ("jp", "Japanese"),
    ("kr", "Korean"),
];

/// Country code → English name from iso-codes.
fn country_name(code: &str) -> String {
    let text = read("/usr/share/iso-codes/json/iso_3166-1.json");
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
        for item in json["3166-1"].as_array().into_iter().flatten() {
            if item["alpha_2"].as_str() == Some(code) {
                return item["name"].as_str().unwrap_or(code).to_string();
            }
        }
    }
    code.to_string()
}

/// A locale's own language name from glibc's LC_IDENTIFICATION (`lang_name`), if any.
fn native_language_name(id: &str) -> Option<String> {
    let text = read(&format!("/usr/share/i18n/locales/{}", strip_utf8(id)));
    text.lines()
        .find(|l| l.trim_start().starts_with("lang_name"))
        .and_then(|l| l.split('"').nth(1))
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn strip_utf8(s: &str) -> String {
    s.replace(".UTF-8", "")
}

fn same_locale(a: &str, b: &str) -> bool {
    strip_utf8(a) == strip_utf8(b)
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn language_name(code: &str) -> String {
    let name = match code {
        "aa" => "Afar",
        "ab" => "Abkhazian",
        "af" => "Afrikaans",
        "am" => "Amharic",
        "ar" => "Arabic",
        "as" => "Assamese",
        "az" => "Azerbaijani",
        "be" => "Belarusian",
        "bg" => "Bulgarian",
        "bn" => "Bangla",
        "bo" => "Tibetan",
        "br" => "Breton",
        "bs" => "Bosnian",
        "ca" => "Catalan",
        "cs" => "Czech",
        "cy" => "Welsh",
        "da" => "Danish",
        "de" => "German",
        "el" => "Greek",
        "en" => "English",
        "eo" => "Esperanto",
        "es" => "Spanish",
        "et" => "Estonian",
        "eu" => "Basque",
        "fa" => "Persian",
        "fi" => "Finnish",
        "fr" => "French",
        "ga" => "Irish",
        "gl" => "Galician",
        "gu" => "Gujarati",
        "he" => "Hebrew",
        "hi" => "Hindi",
        "hr" => "Croatian",
        "hu" => "Hungarian",
        "hy" => "Armenian",
        "id" => "Indonesian",
        "is" => "Icelandic",
        "it" => "Italian",
        "ja" => "Japanese",
        "ka" => "Georgian",
        "kk" => "Kazakh",
        "km" => "Khmer",
        "kn" => "Kannada",
        "ko" => "Korean",
        "ku" => "Kurdish",
        "ky" => "Kyrgyz",
        "lo" => "Lao",
        "lt" => "Lithuanian",
        "lv" => "Latvian",
        "mk" => "Macedonian",
        "ml" => "Malayalam",
        "mn" => "Mongolian",
        "mr" => "Marathi",
        "ms" => "Malay",
        "my" => "Burmese",
        "nb" => "Norwegian Bokmål",
        "ne" => "Nepali",
        "nl" => "Dutch",
        "nn" => "Norwegian Nynorsk",
        "or" => "Odia",
        "pa" => "Punjabi",
        "pl" => "Polish",
        "pt" => "Portuguese",
        "ro" => "Romanian",
        "ru" => "Russian",
        "si" => "Sinhala",
        "sk" => "Slovak",
        "sl" => "Slovenian",
        "sq" => "Albanian",
        "sr" => "Serbian",
        "sv" => "Swedish",
        "sw" => "Swahili",
        "ta" => "Tamil",
        "te" => "Telugu",
        "th" => "Thai",
        "tr" => "Turkish",
        "uk" => "Ukrainian",
        "ur" => "Urdu",
        "uz" => "Uzbek",
        "vi" => "Vietnamese",
        "zh" => "Chinese",
        "zu" => "Zulu",
        _ => return code.to_string(),
    };
    name.to_string()
}

fn load_keyboards() -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    for (id, title) in COMMON_KEYBOARDS {
        out.push(Choice {
            id: id.to_string(),
            title: title.to_string(),
            subtitle: String::new(),
            keywords: String::new(),
            keyboard: String::new(),
            timezone: String::new(),
        });
        ids.insert(id.to_string());
    }
    let mut in_layouts = false;
    for line in read("/usr/share/X11/xkb/rules/base.lst").lines() {
        if line.starts_with('!') {
            in_layouts = line.trim() == "! layout";
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(id), Some(_)) = (parts.next(), parts.next()) else {
            continue;
        };
        let title = line
            .split_whitespace()
            .skip(1)
            .collect::<Vec<_>>()
            .join(" ");
        if in_layouts && !id.is_empty() && !title.is_empty() && !ids.contains(id) {
            out.push(Choice {
                id: id.to_string(),
                title,
                subtitle: String::new(),
                keywords: String::new(),
                keyboard: String::new(),
                timezone: String::new(),
            });
            ids.insert(id.to_string());
        }
    }
    out.sort_by_key(|a| a.title.to_lowercase());
    out
}

fn load_timezones() -> Vec<Choice> {
    tz::zones()
        .into_iter()
        .map(|z| Choice {
            id: z.id,
            title: z.title,
            subtitle: z.subtitle,
            keywords: z.keywords,
            keyboard: String::new(),
            timezone: String::new(),
        })
        .collect()
}

fn load_languages(keyboards: &[Choice]) -> Vec<Choice> {
    let mut ids: Vec<String> = Vec::new();
    for line in read("/usr/share/i18n/SUPPORTED").lines() {
        let mut parts = line.split_whitespace();
        let (Some(id), Some(charset)) = (parts.next(), parts.next()) else {
            continue;
        };
        if charset == "UTF-8" && id.contains('_') {
            ids.push(id.to_string());
        }
    }
    if ids.is_empty() {
        ids = LANGUAGE_DEFAULTS
            .iter()
            .map(|(id, _, _)| id.to_string())
            .collect();
    }
    let keyboard_ids: HashSet<&str> = keyboards.iter().map(|k| k.id.as_str()).collect();
    let first_zone = |code: &str| tz::first_for_country(code);
    let mut territories_of: std::collections::HashMap<String, usize> = Default::default();
    for id in &ids {
        let lang = id.split('_').next().unwrap_or("").to_string();
        *territories_of.entry(lang).or_default() += 1;
    }
    let mut out: Vec<Choice> = Vec::new();
    for id in &ids {
        let base = id.split('.').next().unwrap_or(id);
        let (lang, country) = base.split_once('_').unwrap_or((base, ""));
        let country = country.split('@').next().unwrap_or(country);
        let several = territories_of.get(lang).copied().unwrap_or(0) > 1;
        let english = format!("{} ({})", language_name(lang), country_name(country));
        let native = native_language_name(id);
        let title = if lang == "en" {
            if several {
                format!("English ({})", country_name(country))
            } else {
                "English".to_string()
            }
        } else if let Some(n) = native {
            if several {
                format!("{n} ({country})")
            } else {
                n
            }
        } else {
            let name = capitalized(&language_name(lang));
            if several {
                format!("{name} ({country})")
            } else {
                name
            }
        };
        let mut keyboard = String::new();
        let mut timezone = String::new();
        for (did, kb, tzid) in LANGUAGE_DEFAULTS {
            if same_locale(id, did) {
                keyboard = kb.to_string();
                timezone = tzid.to_string();
            }
        }
        let country_lower = country.to_lowercase();
        if keyboard.is_empty() {
            keyboard = if lang == "es" && country_lower != "es" {
                "latam".into()
            } else if keyboard_ids.contains(country_lower.as_str()) && country_lower != "us" {
                country_lower.clone()
            } else if let Some(k) = match lang {
                "ar" => Some("ara"),
                "fa" => Some("ir"),
                "he" => Some("il"),
                "el" => Some("gr"),
                "eo" => Some("epo"),
                _ => None,
            } {
                k.into()
            } else if keyboard_ids.contains(lang) {
                lang.to_string()
            } else {
                "us".into()
            };
        }
        if timezone.is_empty() {
            timezone = first_zone(country);
        }
        let subtitle = if english == title {
            String::new()
        } else {
            english.clone()
        };
        out.push(Choice {
            id: id.clone(),
            title,
            subtitle,
            keywords: format!("{english} {id}"),
            keyboard,
            timezone,
        });
    }
    out.sort_by_key(|a| a.keywords.to_lowercase());
    out
}

fn device_type() -> String {
    let read_file = |name: &str| {
        std::fs::read_to_string(format!("/sys/class/dmi/id/{name}")).unwrap_or_default()
    };
    let chassis = read_file("chassis_type").trim().parse::<u32>().unwrap_or(0);
    match chassis {
        8..=10 | 14 => "laptop".into(),
        30..=32 => "tablet".into(),
        _ => "desktop".into(),
    }
}

impl App {
    pub fn new(demo: bool, dark: bool, start: &str) -> Self {
        let mut system_names: HashSet<String> = HashSet::new();
        for db in ["passwd", "group"] {
            for line in read(&format!("/etc/{db}")).lines() {
                if let Some(name) = line.split(':').next() {
                    system_names.insert(name.to_string());
                }
            }
        }
        system_names.insert("root".into());
        let keyboards = load_keyboards();
        let languages = load_languages(&keyboards);
        let timezones = load_timezones();
        let page = match start {
            "account" => Page::Account,
            "finish" | "done" => Page::Finish,
            _ => Page::Language,
        };
        let mut app = Self {
            demo,
            dark,
            page,
            screenshot: None,
            screenshot_done: false,
            delay_ms: 1800,
            started: std::time::Instant::now(),
            languages,
            keyboards,
            timezones,
            language: DEFAULT_LANGUAGE.into(),
            keyboard: DEFAULT_KEYBOARD.into(),
            timezone: DEFAULT_TIMEZONE.into(),
            language_search: String::new(),
            timezone_search: String::new(),
            keyboard_touched: false,
            timezone_touched: false,
            full_name: String::new(),
            username: String::new(),
            hostname: String::new(),
            username_touched: false,
            hostname_touched: false,
            password: String::new(),
            password_repeat: String::new(),
            progress: Progress::default(),
            device_type: if demo { "laptop".into() } else { device_type() },
            system_names,
        };
        if demo && page != Page::Language {
            app.full_name = "Asha Roy".into();
            app.username = "asha".into();
            app.hostname = app.suggest_hostname("asha");
            app.password = "Blue-Lantern-42".into();
            app.password_repeat = app.password.clone();
        }
        app
    }

    pub fn palette(&self) -> asimaos_ui::Palette {
        if self.dark {
            asimaos_ui::Palette::dark()
        } else {
            asimaos_ui::Palette::light()
        }
    }

    pub fn language_info(&self) -> String {
        self.languages
            .iter()
            .find(|c| c.id == self.language)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| self.language.clone())
    }

    pub fn keyboard_info(&self) -> String {
        self.keyboards
            .iter()
            .find(|c| c.id == self.keyboard)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| self.keyboard.clone())
    }

    pub fn timezone_info(&self) -> (String, String) {
        self.timezones
            .iter()
            .find(|c| c.id == self.timezone)
            .map(|c| (c.title.clone(), c.subtitle.clone()))
            .unwrap_or_else(|| (self.timezone.clone(), String::new()))
    }

    pub fn set_language(&mut self, id: &str) {
        self.language = id.to_string();
        if let Some(c) = self.languages.iter().find(|c| c.id == id) {
            let keyboard = c.keyboard.clone();
            let timezone = c.timezone.clone();
            if !self.keyboard_touched {
                self.keyboard = keyboard;
            }
            if !self.timezone_touched {
                self.timezone = timezone;
            }
        }
    }

    pub fn username_problem(&self, name: &str) -> String {
        if name.is_empty() {
            return "Choose a username.".into();
        }
        let valid = {
            let mut chars = name.chars();
            let first_ok = chars
                .next()
                .map(|c| c.is_ascii_lowercase() || c == '_')
                .unwrap_or(false);
            first_ok
                && name.len() <= 32
                && chars
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        };
        if !valid {
            let first = name.chars().next().unwrap_or('a');
            return if first.is_ascii_digit() || first == '-' {
                "A username starts with a letter.".into()
            } else {
                "Use lowercase letters, digits, - and _ (at most 32).".into()
            };
        }
        if self.system_names.contains(name) {
            return format!("“{name}” is used by the system. Choose another username.");
        }
        String::new()
    }

    pub fn hostname_problem(&self, name: &str) -> String {
        if name.is_empty() {
            return "Choose a computer name.".into();
        }
        let valid = name.len() <= 63
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && name.chars().next().map(|c| c != '-').unwrap_or(false)
            && name.chars().last().map(|c| c != '-').unwrap_or(false);
        if valid {
            String::new()
        } else {
            "Use lowercase letters, digits and -, not at the start or end.".into()
        }
    }

    pub fn suggest_username(&self, full_name: &str) -> String {
        let first = full_name.split_whitespace().next().unwrap_or("");
        // Strip accents by dropping non-ASCII characters: "José" → "jos".
        let mut name: String = first
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-')
            .collect();
        while let Some(first) = name.chars().next() {
            if first.is_ascii_lowercase() {
                break;
            }
            name.remove(0);
        }
        name.truncate(24);
        if name.is_empty() || self.system_names.contains(&name) {
            name = "user".into();
        }
        name
    }

    pub fn suggest_hostname(&self, username: &str) -> String {
        let base = if username.is_empty() {
            "asimaos"
        } else {
            username
        };
        let kind = if self.device_type.is_empty() {
            "pc"
        } else {
            self.device_type.as_str()
        };
        let mut h = format!("{base}-{kind}");
        h.truncate(63);
        h
    }

    pub fn account_ok(&self) -> bool {
        !self.full_name.trim().is_empty()
            && self.username_problem(&self.username).is_empty()
            && self.hostname_problem(&self.hostname).is_empty()
            && self.password.chars().count() >= MIN_PASSWORD
            && self.password == self.password_repeat
    }

    pub fn choices(&self) -> Value {
        json!({
            "language": self.language,
            "keyboard": self.keyboard,
            "timezone": self.timezone,
            "hostname": self.hostname,
            "fullName": self.full_name.trim(),
            "username": self.username,
            "password": self.password,
        })
    }

    pub fn filtered_languages(&self) -> Vec<&Choice> {
        filter(&self.languages, &self.language_search)
    }

    pub fn filtered_timezones(&self) -> Vec<&Choice> {
        filter(&self.timezones, &self.timezone_search)
    }
}

fn filter<'a>(items: &'a [Choice], query: &str) -> Vec<&'a Choice> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return items.iter().collect();
    }
    items
        .iter()
        .filter(|c| {
            format!("{} {} {} {}", c.title, c.subtitle, c.id, c.keywords)
                .to_lowercase()
                .contains(&q)
        })
        .collect()
}

// ───────────────────────────────────────────────────────────────────────── finishing (D-Bus)

async fn connect() -> Result<Connection, String> {
    if let Ok(conn) = Connection::system().await {
        return Ok(conn);
    }
    // Tests (and a developer's own session): a private bus, as the services' tests do.
    match std::env::var("ASIMAOS_SERVICES_BUS").as_deref() {
        Ok("session") => Connection::session().await.map_err(|e| e.to_string()),
        _ => Err("The system bus isn't reachable.".into()),
    }
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn method_error(e: zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(_, Some(m), _) => m,
        other => other.to_string(),
    }
}

/// Sets language, keyboard, time zone, hostname, account and password, then ends the set-up.
/// Calls `progress(state, step, message)`. On a demo nothing is called: the same steps are shown
/// and the end follows after a moment (as the Qt app's demo does).
pub async fn finish(
    demo: bool,
    choices: Value,
    tx: tokio::sync::mpsc::UnboundedSender<(&'static str, String, String)>,
) {
    let send = |state: &'static str, step: &str, message: &str| {
        let _ = tx.send((state, step.to_string(), message.to_string()));
    };
    if demo {
        send("working", "Making your account", "");
        tokio::time::sleep(std::time::Duration::from_millis(900)).await;
        send("done", "", "");
        return;
    }
    send("working", "Language and keyboard", "");
    let conn = match connect().await {
        Ok(c) => c,
        Err(e) => {
            return send(
                "error",
                "",
                &format!("The set-up couldn't reach the system: {e}"),
            )
        }
    };
    let language = s(&choices["language"]);
    if let Err(e) = conn
        .call_method(
            Some("org.freedesktop.locale1"),
            "/org/freedesktop/locale1",
            Some("org.freedesktop.locale1"),
            "SetLocale",
            &(vec![format!("LANG={language}")], false),
        )
        .await
    {
        return send(
            "error",
            "",
            &format!("The language could not be set: {}", method_error(e)),
        );
    }
    let keyboard = s(&choices["keyboard"]);
    let (layout, variant) = keyboard
        .split_once(':')
        .map(|(l, v)| (l.to_string(), v.to_string()))
        .unwrap_or((keyboard.clone(), String::new()));
    if let Err(e) = conn
        .call_method(
            Some("org.freedesktop.locale1"),
            "/org/freedesktop/locale1",
            Some("org.freedesktop.locale1"),
            "SetX11Keyboard",
            &(layout.as_str(), "", variant.as_str(), "", true, false),
        )
        .await
    {
        return send(
            "error",
            "",
            &format!("The keyboard could not be set: {}", method_error(e)),
        );
    }
    send("working", "Time zone and computer name", "");
    let timezone = s(&choices["timezone"]);
    if let Err(e) = conn
        .call_method(
            Some("org.freedesktop.timedate1"),
            "/org/freedesktop/timedate1",
            Some("org.freedesktop.timedate1"),
            "SetTimezone",
            &(timezone.as_str(), false),
        )
        .await
    {
        return send(
            "error",
            "",
            &format!("The time zone could not be set: {}", method_error(e)),
        );
    }
    let hostname = s(&choices["hostname"]);
    if let Err(e) = conn
        .call_method(
            Some("org.freedesktop.hostname1"),
            "/org/freedesktop/hostname1",
            Some("org.freedesktop.hostname1"),
            "SetStaticHostname",
            &(hostname.as_str(), false),
        )
        .await
    {
        return send(
            "error",
            "",
            &format!("The computer name could not be set: {}", method_error(e)),
        );
    }
    // The account, an administrator (AccountsService adds it to wheel), then its password,
    // protected here (SHA-512) so the plain one never leaves this program.
    send("working", "Making your account", "");
    let username = s(&choices["username"]);
    let full_name = s(&choices["fullName"]);
    let reply = match conn
        .call_method(
            Some("org.freedesktop.Accounts"),
            "/org/freedesktop/Accounts",
            Some("org.freedesktop.Accounts"),
            "CreateUser",
            &(username.as_str(), full_name.as_str(), 1i32),
        )
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return send(
                "error",
                "",
                &format!("The account could not be made: {}", method_error(e)),
            )
        }
    };
    let user: zbus::zvariant::OwnedObjectPath = match reply
        .body()
        .deserialize::<zbus::zvariant::OwnedObjectPath>()
    {
        Ok(p) => p,
        Err(e) => return send("error", "", &format!("The account could not be made: {e}")),
    };
    let mut hash = match tokio::process::Command::new("openssl")
        .args(["passwd", "-6", "-stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return send("error", "", "The password could not be protected."),
    };
    if let Some(mut stdin) = hash.stdin.take() {
        use tokio::io::AsyncWriteExt;
        let _ = stdin
            .write_all(format!("{}\n", s(&choices["password"])).as_bytes())
            .await;
    }
    let out = match hash.wait_with_output().await {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => String::new(),
    };
    if out.is_empty() {
        return send("error", "", "The password could not be protected.");
    }
    if let Err(e) = conn
        .call_method(
            Some("org.freedesktop.Accounts"),
            user.as_str(),
            Some("org.freedesktop.Accounts.User"),
            "SetPassword",
            &(out.as_str(), ""),
        )
        .await
    {
        return send(
            "error",
            "",
            &format!("The password could not be set: {}", method_error(e)),
        );
    }
    send("working", "Finishing", "");
    if let Err(e) = conn
        .call_method(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            "StartUnit",
            &("asimaos-setup-done.service", "replace"),
        )
        .await
    {
        return send(
            "error",
            "",
            &format!("The set-up could not be ended: {}", method_error(e)),
        );
    }
    send("done", "", "");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> App {
        App::new(true, true, "language")
    }

    #[test]
    fn keys_defaults_and_validation() {
        let mut a = demo();
        appassert(&a);
        a.set_language("de_DE.UTF-8");
        // No country table entry for de_DE: the language's own layout and UTC until a zone is picked.
        assert_eq!(a.keyboard, "de");
        a.username = "1bad".into();
        assert!(a.username_problem("1bad").contains("starts with a letter"));
        assert!(a.username_problem("root").contains("used by the system"));
        assert_eq!(a.username_problem("asha"), "");
        assert_eq!(a.hostname_problem("asha-laptop"), "");
        assert!(!a.hostname_problem("-bad").is_empty());
        assert_eq!(a.suggest_username("Asha Roy"), "asha");
        assert_eq!(a.suggest_hostname("asha"), "asha-laptop");
    }

    fn appassert(a: &App) {
        assert!(!a.languages.is_empty());
        assert!(!a.keyboards.is_empty());
        assert!(!a.timezones.is_empty());
        assert_eq!(a.timezones[0].id, "UTC");
        assert!(a.keyboards.iter().any(|k| k.id == "us"));
        assert!(a.languages.iter().any(|l| l.id == DEFAULT_LANGUAGE));
    }

    #[test]
    fn account_rules() {
        let mut a = demo();
        assert!(!a.account_ok());
        a.full_name = "Asha Roy".into();
        a.username = "asha".into();
        a.hostname = "asha-laptop".into();
        a.password = "1234".into();
        a.password_repeat = "1234".into();
        assert!(a.account_ok());
        a.password_repeat = "1235".into();
        assert!(!a.account_ok());
    }
}
