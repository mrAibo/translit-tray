//! Чистый разбор конфига и горячих клавиш: без Win32 и без файлов.

use crate::engine::{Table, DEFAULT_ENTRIES};
use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub vk: u32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub toggle: Hotkey,
    pub convert: Hotkey,
    pub table: Table,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "строка {}: {}", self.line, self.message)
    }
}

const VK_SCROLL: u32 = 0x91;

fn key(vk: u32, shift: bool) -> Hotkey {
    Hotkey { vk, ctrl: false, shift, alt: false, win: false }
}

impl Default for Config {
    fn default() -> Config {
        Config { toggle: key(VK_SCROLL, false), convert: key(VK_SCROLL, true), table: Table::default() }
    }
}

pub fn default_config_text() -> String {
    let mut s = String::from(
        "; Translit Tray. Строки с ; — комментарии.\n\
         ; Клавиши: Mod+Key, модификаторы Ctrl Shift Alt Win; ScrollLock, Pause, F1-F24, A-Z, 0-9 и др.\n\n\
         [hotkeys]\ntoggle = ScrollLock\nconvert = Shift+ScrollLock\n\n\
         ; латиница = кириллица (регистр ключа не важен)\n[table]\n",
    );
    for (k, v) in DEFAULT_ENTRIES {
        s.push_str(&format!("{k} = {v}\n"));
    }
    s
}

pub fn parse_hotkey(s: &str) -> Result<Hotkey, String> {
    let parts: Vec<&str> = s.split('+').map(str::trim).collect();
    let (name, mods) = parts.split_last().expect("split даёт минимум один элемент");
    let mut hk = key(vk_by_name(name).ok_or_else(|| format!("неизвестная клавиша «{name}»"))?, false);
    for m in mods {
        let flag = match m.to_ascii_lowercase().as_str() {
            "ctrl" => &mut hk.ctrl,
            "shift" => &mut hk.shift,
            "alt" => &mut hk.alt,
            "win" => &mut hk.win,
            _ => return Err(format!("неизвестный модификатор «{m}»")),
        };
        *flag = true;
    }
    Ok(hk)
}

fn vk_by_name(name: &str) -> Option<u32> {
    let n = name.to_ascii_lowercase();
    let named = match n.as_str() {
        "scrolllock" => 0x91, "pause" => 0x13, "capslock" => 0x14, "numlock" => 0x90,
        "printscreen" => 0x2C, "insert" => 0x2D, "delete" => 0x2E, "home" => 0x24,
        "end" => 0x23, "pageup" => 0x21, "pagedown" => 0x22,
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }
    let b = n.as_bytes();
    match b {
        [c @ b'a'..=b'z'] => Some(u32::from(c.to_ascii_uppercase())),
        [c @ b'0'..=b'9'] => Some(u32::from(*c)),
        [b'f', rest @ ..] if !rest.is_empty() && rest.iter().all(u8::is_ascii_digit) => {
            let num: u32 = n[1..].parse().ok()?;
            (1..=24).contains(&num).then(|| 0x70 + num - 1)
        }
        _ => None,
    }
}

pub fn parse(text: &str) -> Result<Config, ConfigError> {
    #[derive(PartialEq)]
    enum Section { None, Hotkeys, Table }
    let mut cfg = Config::default();
    let mut section = Section::None;
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    for (i, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line_no = i + 1;
        let err = |message: String| ConfigError { line: line_no, message };
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = match line[1..line.len() - 1].trim().to_lowercase().as_str() {
                "hotkeys" => Section::Hotkeys,
                "table" => Section::Table,
                other => return Err(err(format!("неизвестная секция [{other}]"))),
            };
            continue;
        }
        let (k, v) = line.split_once('=').ok_or_else(|| err("ожидалось «ключ = значение»".into()))?;
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            return Err(err("пустой ключ".into()));
        }
        if v.is_empty() {
            return Err(err("пустое значение".into()));
        }
        match section {
            Section::None => return Err(err("строка вне секции".into())),
            Section::Hotkeys => {
                if !k.is_ascii() {
                    return Err(err(format!("ключ «{k}» в [hotkeys] должен быть ASCII")));
                }
                let hk = parse_hotkey(v).map_err(err)?;
                match k.to_ascii_lowercase().as_str() {
                    "toggle" => cfg.toggle = hk,
                    "convert" => cfg.convert = hk,
                    _ => return Err(err(format!("неизвестный ключ «{k}» в [hotkeys]"))),
                }
            }
            Section::Table => {
                if !seen.insert(k.to_lowercase()) {
                    return Err(err(format!("ключ «{k}» уже есть в таблице")));
                }
                entries.push((k.to_string(), v.to_string()));
            }
        }
    }
    if !entries.is_empty() {
        cfg.table = Table::from_entries(entries);
    }
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_of(text: &str) -> usize {
        parse(text).expect_err("ожидалась ошибка").line
    }

    #[test]
    fn default_text_roundtrips() {
        assert_eq!(parse(&default_config_text()).unwrap(), Config::default());
    }

    #[test]
    fn defaults_when_sections_missing() {
        let c = parse("; ничего\n\n").unwrap();
        assert_eq!(c, Config::default());
        assert_eq!(c.toggle, Hotkey { vk: 0x91, ctrl: false, shift: false, alt: false, win: false });
        assert!(c.convert.shift);
        let c = parse("[hotkeys]\ntoggle = F9\n[table]\n").unwrap();
        assert_eq!(c.toggle.vk, 0x78);
        assert_eq!(c.table, Table::default());
    }

    #[test]
    fn custom_table_replaces_default() {
        let c = parse("[table]\nQ = ы\n").unwrap();
        assert_eq!(c.table, Table::from_entries([("q".to_string(), "ы".to_string())]));
    }

    #[test]
    fn errors_have_line_numbers() {
        assert_eq!(line_of("\n[foo]\n"), 2);
        assert_eq!(line_of("[table]\n\nabc\n"), 3);
        assert_eq!(line_of("[table]\n = а\n"), 2);
        assert_eq!(line_of("[table]\n\n\na =\n"), 4);
        assert_eq!(line_of("; c\n[hotkeys]\ntoggle = Foo\n"), 3);
        assert_eq!(line_of("[hotkeys]\nтумблер = F9\n"), 2);
        assert_eq!(line_of("[table]\na = а\nA = б\n"), 3);
        assert_eq!(line_of("a = б\n"), 1);
        assert_eq!(parse("[x]").unwrap_err().to_string(), "строка 1: неизвестная секция [x]");
    }

    #[test]
    fn unknown_hotkey_key_is_an_error() {
        let e = parse("[hotkeys]\ntoggle = F9\nconvrt = F10\n").unwrap_err();
        assert_eq!(e.to_string(), "строка 3: неизвестный ключ «convrt» в [hotkeys]");
    }

    #[test]
    fn hotkeys() {
        let h = parse_hotkey("Shift+ScrollLock").unwrap();
        assert_eq!((h.vk, h.shift, h.ctrl), (0x91, true, false));
        let h = parse_hotkey("ctrl+alt+t").unwrap();
        assert_eq!((h.vk, h.ctrl, h.alt, h.shift, h.win), (0x54, true, true, false, false));
        assert_eq!(parse_hotkey("F9").unwrap().vk, 0x78);
        assert_eq!(parse_hotkey("f24").unwrap().vk, 0x87);
        assert_eq!(parse_hotkey("Win+5").unwrap().vk, 0x35);
        for bad in ["Ctrl+", "Foo", "", "F25", "F0", "Foo+A"] {
            assert!(parse_hotkey(bad).is_err(), "{bad:?}");
        }
    }
}
