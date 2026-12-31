//! The keyboards a disk passphrase can be typed with at every start (D59): XKB's own list with the
//! printed physical variants kept and typing aids left out — the same rules as
//! `apps/common/keyboards.cpp`, so the installer and the system services agree.

pub fn physical_keyboards() -> Vec<(String, String)> {
    const ALIASES: &[&str] = &[
        "at", "au", "ba", "cm", "cn", "eg", "id", "iq", "ma", "md", "nz", "sy",
    ];
    const TYPING_AID: &[&str] = &[
        "phonetic",
        "olpc",
        "braille",
        "buckwalter",
        "lyx",
        "kagapa",
        "iipa",
        "sign language",
        "esperanto",
        "ogam",
        "one-handed",
        "translit",
        "clogaelach",
        "biblical",
        "inuktitut",
        "hawaiian",
        "cherokee",
        "serbo-croatian",
        "baybayin",
        "indigenous",
        "saisiyat",
        "intl",
        "dead key",
        "dead acute",
        "dead grave",
        "dead tilde",
        "no dead keys",
        "nodeadkeys",
        "winkeys",
        "extra backslash",
        "legacy",
        "typo",
        "standard",
        "latin9",
        "latin-9",
        "extended",
        "enhanced",
        "ucw",
        "with guillemets",
        "unicode",
        "alt.",
        "symbolic",
        "script",
        "latin-",
    ];
    const EXACT: &[&str] = &[
        "bd:probhat",
        "ca:multix",
        "ca:fr-dvorak",
        "ch:fr",
        "ch:de_mac",
        "ch:fr_mac",
        "cz:qwerty",
        "sk:qwerty",
        "hu:qwerty",
        "jp:OADG109A",
        "jp:kana",
        "kr:kr104",
        "tr:f",
        "tr:e",
        "br:nativo",
        "br:nativo-us",
        "br:thinkpad",
        "pt:nativo",
        "pt:nativo-us",
        "lk:tam_unicode",
        "pk:urd-crulp",
        "pk:urd-nla",
        "rs:latin",
        "kz:kazrus",
        "in:eng",
        "in:ben",
        "in:ben_inscript",
        "in:ben_baishakhi",
        "in:ben_bornona",
        "in:ben_gitanjali",
        "in:guj",
        "in:kan",
        "in:mal",
        "in:mal_lalitha",
        "in:mal_enhanced",
        "in:mal_poorna",
        "in:ori",
        "in:tam",
        "in:tel",
        "in:guru",
        "in:jhelum",
        "in:marathi",
        "in:tamilnet",
    ];
    const FAMILIES: &[&str] = &[
        "dvorak", "colemak", "bepo", "afnor", "ergol", "neo", "workman", "norman", "dvp",
    ];
    const NOT_KEYBOARDS: &[&str] = &["custom", "brai", "epo", "et"];

    let is_alias = |id: &str| ALIASES.contains(&id);
    let is_aid = |id: &str, title: &str| {
        let text = format!("{id} {title}").to_lowercase();
        TYPING_AID.iter().any(|w| text.contains(w))
    };
    let is_physical_variant = |layout: &str, id: &str, title: &str| {
        if is_alias(layout) || is_aid(id, title) {
            return false;
        }
        let key = format!("{layout}:{id}");
        if EXACT.contains(&key.as_str()) {
            return true;
        }
        let low = id.to_lowercase();
        if FAMILIES.iter().any(|f| low.starts_with(f)) {
            return true;
        }
        low.contains("mac") || title.contains("Macintosh")
    };

    let text = std::fs::read_to_string("/usr/share/X11/xkb/rules/base.lst").unwrap_or_default();
    let mut us: Vec<(String, String)> = Vec::new();
    let mut rest: Vec<(String, String)> = Vec::new();
    let mut layouts: std::collections::HashSet<String> = Default::default();
    let mut seen: std::collections::HashSet<String> = Default::default();
    #[derive(PartialEq)]
    enum Section {
        None,
        Layout,
        Variant,
    }
    let mut section = Section::None;
    for line in text.lines() {
        if line.starts_with('!') {
            section = match line.trim() {
                "! layout" => Section::Layout,
                "! variant" => Section::Variant,
                _ => Section::None,
            };
            continue;
        }
        let simplified: Vec<&str> = line.split_whitespace().collect();
        if section == Section::Layout {
            let (Some(id), Some(_)) = (simplified.first(), simplified.get(1)) else {
                continue;
            };
            let title = simplified[1..].join(" ");
            if id.is_empty()
                || title.is_empty()
                || id.contains('/')
                || NOT_KEYBOARDS.contains(id)
                || is_alias(id)
            {
                continue;
            }
            layouts.insert(id.to_string());
            seen.insert(id.to_string());
            if *id == "us" {
                us.push((id.to_string(), title));
            } else {
                rest.push((id.to_string(), title));
            }
        } else if section == Section::Variant {
            let (Some(id), Some(_)) = (simplified.first(), simplified.get(1)) else {
                continue;
            };
            let rest_text = simplified[1..].join(" ");
            let Some((layout, title)) = rest_text.split_once(':') else {
                continue;
            };
            let (layout, title) = (layout.trim(), title.trim());
            if id.is_empty()
                || title.is_empty()
                || !layouts.contains(layout)
                || NOT_KEYBOARDS.contains(&layout)
            {
                continue;
            }
            if !is_physical_variant(layout, id, title) {
                continue;
            }
            let full = format!("{layout}:{id}");
            if seen.contains(&full) {
                continue;
            }
            seen.insert(full.clone());
            rest.push((full, title.to_string()));
        }
    }
    rest.sort_by_key(|(_, title)| title.to_lowercase());
    us.extend(rest);
    us
}

#[cfg(test)]
mod tests {
    use super::physical_keyboards;

    #[test]
    fn us_comes_first_and_variants_are_kept() {
        let list = physical_keyboards();
        if list.is_empty() {
            return; // no XKB data on this machine
        }
        assert_eq!(list[0].0, "us");
        let ids: Vec<&str> = list.iter().map(|(id, _)| id.as_str()).collect();
        if ids.contains(&"de") {
            assert!(!ids.contains(&"de:nodeadkeys"), "typing aids stay out");
        }
        for (id, title) in &list {
            assert!(!title.is_empty(), "{id}");
        }
    }
}
