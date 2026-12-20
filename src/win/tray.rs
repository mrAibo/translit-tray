//! Скрытое окно, иконка в трее, меню и уведомления.

use super::{app, autostart, wide};
use crate::config::PRESETS;
use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    GetCursorPos, PostMessageW, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer, TrackPopupMenu,
    HICON, ICONINFO, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_LBUTTONDBLCLK,
    WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW, WS_OVERLAPPED,
};

pub const ID_TOGGLE: u32 = 1;
pub const ID_CONVERT: u32 = 2;
pub const ID_SETTINGS: u32 = 3;
pub const ID_RELOAD: u32 = 4;
pub const ID_AUTOSTART: u32 = 5;
pub const ID_EXIT: u32 = 6;
pub const ID_HELP: u32 = 7;
/// Пресеты клавиши включения: ID_PRESET + номер в `PRESETS`.
pub const ID_PRESET: u32 = 100;

/// Сообщение иконки трея окну (в lparam — мышиное сообщение).
const WM_TRAY: u32 = WM_APP;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

fn window() -> HWND {
    WINDOW.with(Cell::get)
}

/// Создаёт скрытое окно (оно нужно для сообщений трея, окна на экране нет) и иконку.
pub fn create(enabled: bool) -> bool {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: w!("TranslitTrayWindow"),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&class) == 0 {
            return false;
        }
        // Обычное окно, а не message-only: широковещательное TaskbarCreated идёт только им. Оно не показывается.
        let hwnd = CreateWindowExW(0, class.lpszClassName, w!("Translit Tray"), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        if hwnd.is_null() {
            return false;
        }
        WINDOW.with(|w| w.set(hwnd));
        SetTimer(hwnd, 1, 1000, None); // раз в секунду смотрим, не изменился ли конфиг (не в хуке)
        TASKBAR_CREATED.with(|m| m.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        // Провал не фатален (панель задач может быть не готова при входе): иконка появится по TaskbarCreated.
        notify(NIM_ADD, enabled);
        true
    }
}

pub fn remove() {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &base_data()) };
}

/// Меняет цвет иконки и подсказку.
pub fn set_icon(enabled: bool) {
    notify(NIM_MODIFY, enabled);
}

/// Положить сообщение в очередь окна (из хука: сам хук ничего тяжёлого не делает).
pub fn post(message: u32) {
    unsafe { PostMessageW(window(), message, 0, 0) };
}

/// Всплывающее уведомление трея.
pub fn balloon(title: &str, text: &str) {
    let mut data = base_data();
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO;
    fill(&mut data.szInfoTitle, title);
    fill(&mut data.szInfo, text);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

fn base_data() -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window();
    data.uID = 1;
    data
}

/// Копирует строку в массив фиксированной длины, оставляя в конце нуль.
fn fill(dst: &mut [u16], s: &str) {
    let room = dst.len() - 1;
    for (d, unit) in dst.iter_mut().take(room).zip(s.encode_utf16()) {
        *d = unit;
    }
}

fn notify(op: u32, enabled: bool) -> bool {
    let mut data = base_data();
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = make_icon(enabled);
    fill(&mut data.szTip, if enabled { "Транслит: включён" } else { "Транслит: выключен" });
    let ok = unsafe { Shell_NotifyIconW(op, &data) } != 0;
    unsafe { DestroyIcon(data.hIcon) }; // оболочка хранит свою копию
    ok
}

/// Плашка 32x32 с белой «Я» и альфой, рисуется в памяти: серая — выключено, зелёная — включено.
fn make_icon(enabled: bool) -> HICON {
    const SIZE: i32 = 32;
    const N: i32 = 4; // субпикселей на сторону: сглаживание краёв
    let color: u32 = if enabled { 0xFF2E_A043 } else { 0xFF80_8080 }; // ARGB
    let mut pixels = [0u32; (SIZE * SIZE) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (mut plate, mut glyph) = (0, 0);
            for sy in 0..N {
                for sx in 0..N {
                    let (fx, fy) = (x as f32 + (sx as f32 + 0.5) / N as f32, y as f32 + (sy as f32 + 0.5) / N as f32);
                    if in_plate(fx, fy) {
                        plate += 1;
                        glyph += i32::from(in_glyph(fx, fy));
                    }
                }
            }
            let total = N * N;
            if plate > 0 {
                let alpha = (plate * 255 / total) as u32;
                let white = (glyph * 255 / plate) as u32; // доля буквы внутри плашки
                let ch = |c: u32| (c * (255 - white) + 255 * white) / 255;
                let (r, g, b) = (ch((color >> 16) & 0xFF), ch((color >> 8) & 0xFF), ch(color & 0xFF));
                pixels[(y * SIZE + x) as usize] = (alpha << 24) | (r << 16) | (g << 8) | b; // альфа без предумножения, как в .ico
            }
        }
    }
    unsafe {
        let colors = CreateBitmap(SIZE, SIZE, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(SIZE, SIZE, 1, 1, null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colors };
        let icon = CreateIconIndirect(&info);
        DeleteObject(colors);
        DeleteObject(mask);
        icon
    }
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        let checked = |on: bool| if on { MF_CHECKED } else { 0 };
        let items = [
            (ID_TOGGLE, "Включить/выключить транслит", checked(app::enabled())),
            (ID_CONVERT, "Конвертировать выделенное", 0),
            (ID_HELP, "Справка по сочетаниям", 0),
            (ID_SETTINGS, "Открыть настройки", 0),
            (ID_RELOAD, "Перечитать настройки", 0),
            (ID_AUTOSTART, "Автозапуск с Windows", checked(autostart::is_enabled())),
        ];
        for (id, text, flags) in items {
            AppendMenuW(menu, MF_STRING | flags, id as usize, wide(text).as_ptr());
        }
        // Подменю уничтожается вместе с родителем (DestroyMenu).
        let submenu = CreatePopupMenu();
        let current = app::with(|app| PRESETS.map(|p| p.matches(&app.config))).unwrap_or_default();
        for (i, preset) in PRESETS.iter().enumerate() {
            AppendMenuW(submenu, MF_STRING | checked(current[i]), (ID_PRESET as usize) + i, wide(preset.name).as_ptr());
        }
        AppendMenuW(menu, MF_POPUP, submenu as usize, wide("Клавиша включения").as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, ID_EXIT as usize, wide("Выход").as_ptr());

        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Без SetForegroundWindow меню не закрывается кликом мимо.
        SetForegroundWindow(hwnd);
        TrackPopupMenu(menu, TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_TRAY => match lparam as u32 {
            WM_RBUTTONUP => show_menu(hwnd),
            WM_LBUTTONDBLCLK => app::toggle(),
            _ => {}
        },
        WM_COMMAND => app::on_menu((wparam & 0xFFFF) as u32),
        app::WM_MODE => set_icon(app::enabled()),
        app::WM_CONVERT => app::on_convert(),
        WM_TIMER => app::on_tick(),
        // Проводник перезапустился: иконки исчезли, создаём заново.
        m if m != 0 && m == TASKBAR_CREATED.with(Cell::get) => {
            notify(NIM_ADD, app::enabled());
        }
        _ => return DefWindowProcW(hwnd, message, wparam, lparam),
    }
    0
}

/// Скруглённый квадрат 28x28 с отступом 2 и радиусом 7.
fn in_plate(x: f32, y: f32) -> bool {
    let (dx, dy) = ((x - 16.0).abs() - 7.0, (y - 16.0).abs() - 7.0); // расстояние до ядра 14x14
    let (dx, dy) = (dx.max(0.0), dy.max(0.0));
    dx * dx + dy * dy <= 49.0
}

/// Буква «Я»: стойка справа, петля сверху, ножка по диагонали.
fn in_glyph(x: f32, y: f32) -> bool {
    let stem = (19.0..=23.0).contains(&x) && (8.0..=24.0).contains(&y);
    let bowl = (11.0..=23.0).contains(&x) && ((8.0..=11.5).contains(&y) || (14.5..=18.0).contains(&y));
    let side = (11.0..=14.5).contains(&x) && (8.0..=18.0).contains(&y);
    // ножка: от (19, 18) к (11, 24), полуширина 2
    let leg = (11.0..=21.0).contains(&x) && (18.0..=24.0).contains(&y) && {
        let (vx, vy) = (-8.0_f32, 6.0_f32);
        let t = (((x - 19.0) * vx + (y - 18.0) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
        let (px, py) = (19.0 + t * vx - x, 18.0 + t * vy - y);
        px * px + py * py <= 4.0
    };
    stem || bowl || side || leg
}
