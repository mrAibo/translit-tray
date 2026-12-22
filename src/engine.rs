//! Чистый движок транслитерации translit.ru: без Win32, без ввода-вывода.

use std::collections::HashMap;

/// Таблица по умолчанию: латиница → кириллица. Единственный источник таблицы.
pub const DEFAULT_ENTRIES: &[(&str, &str)] = &[
    ("a", "а"), ("b", "б"), ("v", "в"), ("g", "г"), ("d", "д"), ("e", "е"),
    ("yo", "ё"), ("jo", "ё"), ("zh", "ж"), ("z", "з"), ("i", "и"), ("j", "й"),
    ("k", "к"), ("l", "л"), ("m", "м"), ("n", "н"), ("o", "о"), ("p", "п"),
    ("r", "р"), ("s", "с"), ("t", "т"), ("u", "у"), ("f", "ф"), ("h", "х"),
    ("x", "х"), ("c", "ц"), ("ch", "ч"), ("sh", "ш"), ("shh", "щ"), ("w", "щ"),
    ("#", "ъ"), ("##", "Ъ"), ("y", "ы"), ("'", "ь"), ("''", "Ь"), ("je", "э"),
    ("yu", "ю"), ("ju", "ю"), ("ya", "я"), ("ja", "я"), ("q", "я"),
];

/// Таблица замен; ключи хранятся в нижнем регистре.
#[derive(Debug, Clone, PartialEq)]
pub struct Table(HashMap<String, String>);

impl Table {
    pub fn from_entries(entries: impl IntoIterator<Item = (String, String)>) -> Table {
        Table(entries.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect())
    }
}

impl Default for Table {
    fn default() -> Table {
        Table::from_entries(DEFAULT_ENTRIES.iter().map(|(k, v)| (k.to_string(), v.to_string())))
    }
}

/// Справка по таблице для моноширинного шрифта: «сочетания → буква», по три в строке, буквы по алфавиту (ё после е).
pub fn help_text(table: &Table) -> String {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for (key, out) in &table.0 {
        match groups.iter_mut().find(|(o, _)| o == out) {
            Some((_, keys)) => keys.push(key),
            None => groups.push((out, vec![key])),
        }
    }
    let order = |out: &str| (out.chars().flat_map(char::to_lowercase).map(|c| if c == 'ё' { ('е' as u32, 1) } else { (c as u32, 0) }).collect::<Vec<_>>(), out.chars().any(char::is_uppercase));
    groups.sort_by_key(|(out, _)| order(out));
    let cells: Vec<String> = groups
        .into_iter()
        .map(|(out, mut keys)| {
            keys.sort_by_key(|k| (k.chars().count(), *k));
            format!("{:>10} → {}", keys.join(", "), out)
        })
        .collect();
    cells.chunks(3).map(|row| row.join("   ")).collect::<Vec<_>>().join("\n")
}

/// Стереть `erase` символов, напечатать `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub erase: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Feed {
    /// Клавишу не перехватывать (буфер сброшен).
    Pass,
    Edit(Edit),
}

/// Единица: набранная латиница (с регистром) и то, что напечатано за неё.
struct Unit {
    latin: String,
    out: String,
}

pub struct Engine {
    table: Table,
    history: Vec<Unit>,
    /// После `+`: следующий символ начинает новую единицу.
    sep: bool,
}

impl Engine {
    pub fn new(table: Table) -> Self {
        Engine { table, history: Vec::new(), sep: false }
    }

    pub fn set_table(&mut self, table: Table) {
        self.table = table;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.history.clear();
        self.sep = false;
    }

    pub fn feed(&mut self, c: char) -> Feed {
        if c == '+' && !self.history.is_empty() && !self.sep {
            self.sep = true;
            // Пустая правка: `+` ничего не печатает, клавишу надо проглотить.
            return Feed::Edit(Edit { erase: 0, text: String::new() });
        }
        // Расширяем последнюю единицу, если сочетание есть в таблице.
        if !self.sep {
            if let Some(unit) = self.history.last_mut() {
                let mut latin = unit.latin.clone();
                latin.push(c);
                if let Some(out) = lookup(&self.table, &latin) {
                    let erase = unit.out.chars().count();
                    unit.latin = latin;
                    unit.out = out.clone();
                    return Feed::Edit(Edit { erase, text: out });
                }
            }
        }
        let latin = c.to_string();
        match lookup(&self.table, &latin) {
            Some(out) => {
                self.sep = false;
                self.history.push(Unit { latin, out: out.clone() });
                Feed::Edit(Edit { erase: 0, text: out })
            }
            None => {
                self.reset();
                Feed::Pass
            }
        }
    }

    /// Откатывает один латинский знак; `None` — история пуста.
    pub fn backspace(&mut self) -> Option<Edit> {
        // `+` ничего не печатал, так что экранный Backspace относится к единице.
        self.sep = false;
        let unit = self.history.last_mut()?;
        let erase = unit.out.chars().count();
        unit.latin.pop();
        if unit.latin.is_empty() {
            self.history.pop();
            return Some(Edit { erase, text: String::new() });
        }
        // Каждый префикс единицы есть в таблице (единица росла по одному знаку).
        let out = lookup(&self.table, &unit.latin).unwrap_or_default();
        unit.out = out.clone();
        Some(Edit { erase, text: out })
    }
}

/// Результат для латиницы с учётом регистра; `None` — нет в таблице.
fn lookup(table: &Table, latin: &str) -> Option<String> {
    let out = table.0.get(&latin.to_lowercase())?;
    let mut letters = latin.chars().filter(|c| c.is_alphabetic());
    let first_upper = latin.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase);
    if !first_upper {
        return Some(out.clone());
    }
    if letters.all(char::is_uppercase) {
        return Some(out.to_uppercase());
    }
    let mut chars = out.chars();
    Some(match chars.next() {
        Some(f) => f.to_uppercase().chain(chars).collect(),
        None => String::new(),
    })
}

/// Транслитерирует весь текст (режим «выделенное»).
pub fn convert(table: &Table, text: &str) -> String {
    let mut engine = Engine::new(table.clone());
    let mut screen = String::new();
    for c in text.chars() {
        match engine.feed(c) {
            Feed::Pass => screen.push(c),
            Feed::Edit(e) => apply(&mut screen, &e),
        }
    }
    screen
}

fn apply(screen: &mut String, e: &Edit) {
    for _ in 0..e.erase {
        screen.pop();
    }
    screen.push_str(&e.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Моделирует экран: BS — `backspace()` (None → стирает последний символ).
    fn screen(input: &str) -> String {
        let mut e = Engine::new(Table::default());
        let mut s = String::new();
        for c in input.chars() {
            if c == '\u{8}' {
                match e.backspace() {
                    Some(ed) => apply(&mut s, &ed),
                    None => {
                        s.pop();
                    }
                }
            } else if c == '\u{1}' {
                e.reset();
            } else {
                match e.feed(c) {
                    Feed::Pass => s.push(c),
                    Feed::Edit(ed) => apply(&mut s, &ed),
                }
            }
        }
        s
    }

    #[test]
    fn help_lists_default_combinations() {
        let help = help_text(&Table::default());
        for cell in ["с", "ш", "ж", "ч"].iter().map(|c| format!("→ {c}")) {
            assert!(help.contains(&cell), "нет {cell}");
        }
        for cell in ["s → с", "sh → ш", "w, shh → щ", "jo, yo → ё", "ch → ч", "zh → ж", "q, ja, ya → я"] {
            assert!(help.contains(cell), "нет «{cell}» в\n{help}");
        }
        assert!(help.find("е").unwrap() < help.find("ё").unwrap() && help.find("ё").unwrap() < help.find("ж").unwrap());
        assert!(help.find("→ ъ").unwrap() < help.find("→ Ъ").unwrap() && help.find("→ Ъ").unwrap() < help.find("→ ы").unwrap());
        assert!(help.lines().all(|l| l.matches('→').count() <= 3));
        // Колонки ровные: стрелки во всех строках на одних местах.
        let arrows = |l: &str| l.chars().enumerate().filter(|(_, c)| *c == '→').map(|(i, _)| i).collect::<Vec<_>>();
        let first = arrows(help.lines().next().unwrap());
        assert!(help.lines().all(|l| first.starts_with(&arrows(l))), "{help}");
    }

    #[test]
    fn every_default_entry() {
        let expected = [
            ("a", "а"), ("b", "б"), ("v", "в"), ("g", "г"), ("d", "д"), ("e", "е"),
            ("yo", "ё"), ("jo", "ё"), ("zh", "ж"), ("z", "з"), ("i", "и"), ("j", "й"),
            ("k", "к"), ("l", "л"), ("m", "м"), ("n", "н"), ("o", "о"), ("p", "п"),
            ("r", "р"), ("s", "с"), ("t", "т"), ("u", "у"), ("f", "ф"), ("h", "х"),
            ("x", "х"), ("c", "ц"), ("ch", "ч"), ("sh", "ш"), ("shh", "щ"), ("w", "щ"),
            ("#", "ъ"), ("##", "Ъ"), ("y", "ы"), ("'", "ь"), ("''", "Ь"), ("je", "э"),
            ("yu", "ю"), ("ju", "ю"), ("ya", "я"), ("ja", "я"), ("q", "я"),
        ];
        assert_eq!(DEFAULT_ENTRIES.len(), expected.len());
        assert_eq!(DEFAULT_ENTRIES, &expected[..]);
        for (k, v) in expected {
            assert_eq!(screen(k), v, "ключ {k}");
        }
    }

    #[test]
    fn acceptance_examples() {
        let cases = [
            ("privet", "привет"), ("shhuka", "щука"), ("wuka", "щука"),
            ("Zhenya", "Женя"), ("ob#yom", "объём"), ("s+hema", "схема"),
            ("jolka", "ёлка"), ("mjaso", "мясо"), ("den'", "день"),
            ("qbloko", "яблоко"), ("je", "э"), ("Moskva 2026!", "Москва 2026!"),
        ];
        for (i, o) in cases {
            assert_eq!(screen(i), o, "ввод {i}");
            assert_eq!(convert(&Table::default(), i), o, "convert {i}");
        }
    }

    #[test]
    fn case_rules() {
        for (i, o) in [("Zh", "Ж"), ("ZH", "Ж"), ("Sh", "Ш"), ("Shh", "Щ"),
                       ("Privet", "Привет"), ("YO", "Ё"), ("sH", "ш"), ("S", "С")] {
            assert_eq!(screen(i), o, "ввод {i}");
        }
    }

    #[test]
    fn separator() {
        assert_eq!(screen("s+hema"), "схема");
        assert_eq!(screen("j+o"), "йо");
        assert_eq!(screen("s++"), "с+");
        assert_eq!(screen("2+2"), "2+2");
        assert_eq!(Engine::new(Table::default()).feed('+'), Feed::Pass);
    }

    #[test]
    fn backspace_rolls_back_one_latin_char() {
        assert_eq!(screen("sh\u{8}h"), "ш");
        assert_eq!(screen("shh\u{8}"), "ш");
        assert_eq!(screen("sh\u{8}"), "с");
        assert_eq!(screen("s\u{8}"), "");
        assert_eq!(Engine::new(Table::default()).backspace(), None);
        let mut e = Engine::new(Table::default());
        e.feed('s');
        e.reset();
        assert_eq!(e.backspace(), None);
    }

    #[test]
    fn plus_is_swallowed_with_empty_edit() {
        let mut e = Engine::new(Table::default());
        e.feed('s');
        assert_eq!(e.feed('+'), Feed::Edit(Edit { erase: 0, text: String::new() }));
    }

    #[test]
    fn backspace_after_plus_and_with_case() {
        assert_eq!(screen("s+\u{8}"), "");
        assert_eq!(screen("s+\u{8}h"), "х");
        assert_eq!(screen("Sh\u{8}"), "С");
    }

    #[test]
    fn reset_breaks_combination() {
        assert_eq!(screen("s h"), "с х");
        assert_eq!(screen("s1h"), "с1х");
        assert_eq!(screen("s,h"), "с,х");
        assert_eq!(screen("s\u{1}h"), "сх");
    }

    #[test]
    fn foreign_chars_pass_and_never_panic() {
        let mut e = Engine::new(Table::default());
        assert_eq!(e.feed('з'), Feed::Pass);
        for c in ['\0', '😀', 'ß', 'İ', '\u{10FFFF}', '\n', 'é', '中'] {
            assert_eq!(e.feed(c), Feed::Pass);
        }
        assert_eq!(convert(&Table::default(), "😀s\0h"), "😀с\0х");
    }

    #[test]
    fn set_table_swaps_and_resets() {
        let mut e = Engine::new(Table::default());
        e.feed('s');
        e.set_table(Table::from_entries([("h".to_string(), "Х".to_string())]));
        assert_eq!(e.backspace(), None);
        assert_eq!(e.feed('H'), Feed::Edit(Edit { erase: 0, text: "Х".into() }));
        assert_eq!(e.feed('s'), Feed::Pass);
    }
}
