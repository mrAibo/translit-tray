//! Замер задержки хука (`--measure`). Копит только числа: ни символов, ни записи на диск.
//! `--measure` показывает окно при выходе, `--measure=файл` пишет те же числа в файл (для `scripts/smoke.ps1`).
//! Без флага `STATS` пуст, и хук не делает ничего лишнего.

use std::cell::RefCell;
use std::ptr::null_mut;
use windows_sys::w;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

/// Корзин по 0,1 мкс: до ~410 мкс хватает с запасом, всё выше падает в последнюю корзину (максимум хранится отдельно).
const BUCKETS: usize = 4096;

pub struct Stats {
    count: u64,
    sum: u64,
    max: u64,
    hist: Vec<u32>,
}

impl Stats {
    pub fn new() -> Stats {
        Stats { count: 0, sum: 0, max: 0, hist: vec![0; BUCKETS] }
    }

    /// `tenth_us` — длительность в десятых долях микросекунды.
    pub fn add(&mut self, tenth_us: u64) {
        self.count += 1;
        self.sum += tenth_us;
        self.max = self.max.max(tenth_us);
        self.hist[(tenth_us as usize).min(BUCKETS - 1)] += 1;
    }

    pub fn mean(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.sum as f64 / self.count as f64 }
    }

    /// 99-й процентиль: наименьшее значение, ниже которого лежит не меньше 99% замеров.
    pub fn p99(&self) -> u64 {
        let need = (self.count * 99).div_ceil(100);
        let mut seen = 0u64;
        for (bucket, n) in self.hist.iter().enumerate() {
            seen += u64::from(*n);
            if seen >= need {
                // последняя корзина — «всё, что выше»: честнее отдать максимум
                return if bucket == BUCKETS - 1 { self.max } else { bucket as u64 };
            }
        }
        self.max
    }
}

thread_local! {
    /// (счётчики, частота счётчика). `None` — замер выключен.
    static STATS: RefCell<Option<(Stats, i64)>> = const { RefCell::new(None) };
}

pub fn enable() {
    let mut freq = 0;
    unsafe { QueryPerformanceFrequency(&mut freq) };
    STATS.with(|s| *s.borrow_mut() = Some((Stats::new(), freq.max(1))));
}

pub fn enabled() -> bool {
    STATS.with(|s| s.try_borrow().map(|s| s.is_some()).unwrap_or(false))
}

pub fn now() -> i64 {
    let mut t = 0;
    unsafe { QueryPerformanceCounter(&mut t) };
    t
}

pub fn record(start: i64) {
    let ticks = (now() - start).max(0) as u64;
    STATS.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            if let Some((stats, freq)) = s.as_mut() {
                stats.add(ticks * 10_000_000 / *freq as u64);
            }
        }
    });
}

/// Включён ли замер в командной строке.
pub fn requested() -> bool {
    std::env::args().any(|arg| arg == "--measure") || output().is_some()
}

fn output() -> Option<String> {
    std::env::args().find_map(|arg| arg.strip_prefix("--measure=").map(String::from))
}

/// Числа при выходе: в файл или в окно. Без `--measure` ничего не делает.
pub fn report() {
    let text = STATS.with(|s| {
        s.borrow().as_ref().map(|(st, _)| {
            let us = |tenths: f64| tenths / 10.0;
            format!(
                "Нажатий: {}\nСреднее: {:.1} мкс\np99: {:.1} мкс\nМаксимум: {:.1} мкс",
                st.count,
                us(st.mean()),
                us(st.p99() as f64),
                us(st.max as f64)
            )
        })
    });
    if let Some(text) = text {
        if output().is_some_and(|path| std::fs::write(path, &text).is_ok()) {
            return;
        }
        let text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), w!("Translit Tray: замер"), MB_OK | MB_ICONINFORMATION) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_of_known_series() {
        let mut stats = Stats::new();
        for v in 1..=100 {
            stats.add(v);
        }
        assert_eq!(stats.count, 100);
        assert_eq!(stats.mean(), 50.5);
        assert_eq!(stats.p99(), 99);
        assert_eq!(stats.max, 100);
    }

    #[test]
    fn huge_value_lands_in_last_bucket_but_keeps_max() {
        let mut stats = Stats::new();
        stats.add(1_000_000);
        assert_eq!(stats.max, 1_000_000);
        assert_eq!(stats.p99(), 1_000_000);
    }
}
