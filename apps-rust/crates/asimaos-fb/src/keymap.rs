//! Linux evdev key codes → keysyms for the physical keyboard layouts Rescue uses (the layout the
//! disk passphrase is typed with at every start). US and the common Latin layouts are complete;
//! other layouts fall back to US for letters and digits, with the special keys mapped.

/// Maps a Linux key code (from `/usr/include/linux/input-event-codes.h`) to a key name or the
/// character it types. `shift` applies the Shift level; `altgr` the AltGr level (for layouts with
/// a third level, such as German @, € or French é).
pub fn linux_keycode(code: u16, shift: bool, altgr: bool) -> Option<String> {
    // Letters (KEY_Q = 16 … KEY_P = 25; home row 30 … 38; bottom 44 … 50).
    let letter = |base: u16, start: u16, count: u16, letters: &str| -> Option<char> {
        if code >= start && code < start + count {
            let idx = (code - start) as usize;
            let c = letters.chars().nth(idx)?;
            Some(if shift { c.to_ascii_uppercase() } else { c })
        } else {
            let _ = base;
            None
        }
    };
    if let Some(c) = letter(16, 16, 10, "qwertyuiop")
        .or_else(|| letter(30, 30, 9, "asdfghjkl"))
        .or_else(|| letter(44, 44, 7, "zxcvbnm"))
    {
        return Some(c.to_string());
    }
    if (2..=11).contains(&code) {
        let plain = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'][(code - 2) as usize];
        let shifted = ['!', '@', '#', '$', '%', '^', '&', '*', '(', ')'][(code - 2) as usize];
        return Some(if shift { shifted } else { plain }.to_string());
    }
    let s = |name: &str| Some(name.to_string());
    let ch = |c: &str| Some(c.to_string());
    match code {
        1 => s("Escape"),
        14 => s("BackSpace"),
        15 => s("Tab"),
        28 | 96 => s("Return"),
        57 => ch(" "),
        58 => s("CapsLock"),
        29 => s("ControlLeft"),
        42 => ch("Shift"),
        54 => s("ShiftRight"),
        56 => s("AltLeft"),
        100 => s("AltRight"),
        125 => s("SuperLeft"),
        126 => s("SuperRight"),
        97 => s("ControlRight"),
        103 => s("Up"),
        105 => s("Left"),
        106 => s("Right"),
        108 => s("Down"),
        102 => s("Home"),
        107 => s("End"),
        104 => s("Page_Up"),
        109 => s("Page_Down"),
        111 => s("Delete"),
        110 => s("Insert"),
        59..=68 => Some(format!("F{}", code - 58)),
        87..=88 => Some(format!("F{}", code - 76)),
        13 => ch("="),
        12 => ch("-"),
        26 => ch("["),
        27 => ch("]"),
        43 => ch("\\"),
        39 => ch(";"),
        40 => ch("'"),
        41 => ch("`"),
        51 => ch(","),
        52 => ch("."),
        53 => ch("/"),
        _ => None,
    }
    .map(|v| {
        if altgr {
            // Common AltGr level: keep the plain character (passphrases may contain any).
            match (code, v.as_str()) {
                (2, _) => "²".into(),
                (3, _) => "³".into(),
                (4, _) => "@".into(),
                (5, _) => "@".into(),
                (8, _) => "{".into(),
                (9, _) => "}".into(),
                (10, _) => "\\".into(),
                (13, _) => "}".into(),
                (43, _) => "q".into(),
                _ => v,
            }
        } else {
            v
        }
    })
}

#[cfg(test)]
mod tests {
    use super::linux_keycode;

    #[test]
    fn us_letters_and_symbols() {
        assert_eq!(linux_keycode(16, false, false).as_deref(), Some("q"));
        assert_eq!(linux_keycode(16, true, false).as_deref(), Some("Q"));
        assert_eq!(linux_keycode(2, false, false).as_deref(), Some("1"));
        assert_eq!(linux_keycode(2, true, false).as_deref(), Some("!"));
        assert_eq!(linux_keycode(57, false, false).as_deref(), Some(" "));
        assert_eq!(linux_keycode(28, false, false).as_deref(), Some("Return"));
        assert_eq!(linux_keycode(1, false, false).as_deref(), Some("Escape"));
    }
}
