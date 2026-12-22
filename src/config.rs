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

/// Имена клавиш, кроме букв, цифр и F1-F24.
const KEY_NAMES: [(&str, u32); 11] = [
    ("ScrollLock", VK_SCROLL), ("Pause", 0x13), ("CapsLock", 0x14), ("NumLock", 0x90),
    ("PrintScreen", 0x2C), ("Insert", 0x2D), ("Delete", 0x2E), ("Home", 0x24),
    ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22),
];

/// Та же запись, что в конфиге: `Shift+ScrollLock`.
impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.shift, "Shift+"), (self.alt, "Alt+"), (self.win, "Win+")] {
            if on {
                f.write_str(name)?;
            }
        }
        match KEY_NAMES.iter().find(|(_, vk)| *vk == self.vk) {
            Some((name, _)) => f.write_str(name),
            None if (0x70..=0x87).contains(&self.vk) => write!(f, "F{}", self.vk - 0x70 + 1),
            None => write!(f, "{}", char::from(self.vk as u8)),
        }
    }
}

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
    if let Some((_, vk)) = KEY_NAMES.iter().find(|(name, _)| name.eq_ignore_ascii_case(&n)) {
        return Some(*vk);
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

/// Пресет клавиш для меню трея: первая включает режим, вторая конвертирует выделенное.
pub struct Preset {
    pub name: &'static str,
    pub toggle: &'static str,
    pub convert: &'static str,
}

pub const PRESETS: [Preset; 4] = [
    Preset { name: "Scroll Lock", toggle: "ScrollLock", convert: "Shift+ScrollLock" },
    Preset { name: "Pause", toggle: "Pause", convert: "Shift+Pause" },
    Preset { name: "Shift+F1", toggle: "Shift+F1", convert: "Shift+F2" },
    Preset { name: "F9", toggle: "F9", convert: "Shift+F9" },
];

impl Preset {
    /// Совпадают ли текущие клавиши конфига с пресетом.
    pub fn matches(&self, cfg: &Config) -> bool {
        parse_hotkey(self.toggle).is_ok_and(|h| h == cfg.toggle) && parse_hotkey(self.convert).is_ok_and(|h| h == cfg.convert)
    }
}

/// Записывает файл через соседний временный и переименование: при сбое остаётся старый файл целым.
pub fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .inspect_err(|_| drop(std::fs::remove_file(&tmp)))
}

/// Текст конфига с `toggle` и `convert` из пресета в `[hotkeys]`; остальное не меняется.
/// Нет ключа — добавляется в секцию, нет секции — она добавляется в начало.
pub fn apply_preset(text: &str, preset: &Preset) -> String {
    let (bom, body) = text.strip_prefix('\u{feff}').map_or(("", text), |rest| ("\u{feff}", rest));
    let nl = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = body.split_inclusive('\n').map(String::from).collect();
    let mut in_hotkeys = false;
    let mut header = None;
    let mut seen = [false; 2];
    for (i, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_hotkeys = trimmed[1..trimmed.len() - 1].trim().eq_ignore_ascii_case("hotkeys");
            if in_hotkeys {
                header.get_or_insert(i);
            }
        } else if in_hotkeys && !trimmed.starts_with(';') {
            let key = trimmed.split_once('=').map(|(k, _)| k.trim().to_ascii_lowercase());
            let slot = match key.as_deref() {
                Some("toggle") => 0,
                Some("convert") => 1,
                _ => continue,
            };
            seen[slot] = true;
            let ending = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
            let (name, value) = [("toggle", preset.toggle), ("convert", preset.convert)][slot];
            *line = format!("{name} = {value}{ending}");
        }
    }
    let missing: String = [("toggle", preset.toggle), ("convert", preset.convert)]
        .iter()
        .zip(seen)
        .filter(|(_, seen)| !seen)
        .map(|((name, value), _)| format!("{name} = {value}{nl}"))
        .collect();
    if !missing.is_empty() {
        match header {
            Some(i) => {
                if !lines[i].ends_with('\n') {
                    lines[i].push_str(nl);
                }
                lines.insert(i + 1, missing);
            }
            None => lines.insert(0, format!("[hotkeys]{nl}{missing}{nl}")),
        }
    }
    bom.to_string() + &lines.concat()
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

    #[test]
    fn write_atomic_replaces_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("translit-atomic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.ini");
        std::fs::write(&path, "старое").unwrap();
        write_atomic(&path, "новое").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "новое");
        assert!(!dir.join("config.ini.tmp").exists());
        // Сбой переименования (цель — каталог) не трогает цель и убирает временный файл.
        let blocked = dir.join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        assert!(write_atomic(&blocked, "x").is_err());
        assert!(blocked.is_dir() && !dir.join("blocked.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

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

    #[test]
    fn hotkey_text_roundtrips() {
        for text in ["ScrollLock", "Shift+ScrollLock", "Ctrl+Shift+Alt+Win+F24", "Ctrl+Alt+T", "Win+5", "F9", "PageDown"] {
            assert_eq!(parse_hotkey(text).unwrap().to_string(), text);
        }
    }

    fn applied(text: &str, i: usize) -> String {
        apply_preset(text, &PRESETS[i])
    }

    #[test]
    fn preset_replaces_existing_lines_only() {
        let text = "; шапка\n[hotkeys]\n; свой комментарий\nToggle = F5\nconvert=Ctrl+F6\n\n[table]\na = а\n";
        let out = applied(text, 2);
        assert_eq!(out, "; шапка\n[hotkeys]\n; свой комментарий\ntoggle = Shift+F1\nconvert = Shift+F2\n\n[table]\na = а\n");
        let c = parse(&out).unwrap();
        assert!(PRESETS[2].matches(&c) && !PRESETS[0].matches(&c));
    }

    #[test]
    fn preset_adds_missing_keys_to_section() {
        let out = applied("[hotkeys]\ntoggle = F5\n[table]\na = а\n", 3);
        assert_eq!(out, "[hotkeys]\nconvert = Shift+F9\ntoggle = F9\n[table]\na = а\n");
        let out = applied("[hotkeys]\r\n[table]\r\na = а\r\n", 1);
        assert_eq!(out, "[hotkeys]\r\ntoggle = Pause\r\nconvert = Shift+Pause\r\n[table]\r\na = а\r\n");
        assert!(PRESETS[1].matches(&parse(&out).unwrap()));
    }

    #[test]
    fn preset_adds_section_when_missing() {
        let text = "; только таблица\n[table]\nq = ы\n";
        let out = applied(text, 1);
        assert_eq!(out, "[hotkeys]\ntoggle = Pause\nconvert = Shift+Pause\n\n; только таблица\n[table]\nq = ы\n");
        let c = parse(&out).unwrap();
        assert_eq!(c.table, parse(text).unwrap().table);
        assert!(PRESETS[1].matches(&c));
        assert!(PRESETS[0].matches(&parse(&applied("", 0)).unwrap()));
    }

    #[test]
    fn preset_keeps_default_text_table_and_marks_current() {
        let default = default_config_text();
        for (i, preset) in PRESETS.iter().enumerate() {
            let c = parse(&applied(&default, i)).unwrap();
            assert_eq!(c.table, Table::default());
            let current: Vec<bool> = PRESETS.iter().map(|p| p.matches(&c)).collect();
            assert_eq!(current.iter().filter(|&&m| m).count(), 1, "{}", preset.name);
            assert!(current[i]);
        }
        assert!(PRESETS[0].matches(&Config::default()));
    }
}
