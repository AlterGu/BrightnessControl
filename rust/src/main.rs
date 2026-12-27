#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, dead_code, unsafe_op_in_unsafe_fn)]

mod display_name;
mod cpu_policy;
mod gdi;
mod monitor;
mod win32;

use std::mem::{size_of, zeroed};
use std::ptr::null;
use std::sync::{mpsc::{self, Receiver, Sender}, Arc, Mutex, OnceLock};
use std::thread;

use crate::gdi::Renderer;
use crate::monitor::{run_probe, MonitorConnection};
use crate::win32::*;

const MAIN_CLASS: &[u16] = &[
    66, 114, 105, 103, 104, 116, 110, 101, 115, 115, 67, 111, 110, 116, 114, 111, 108, 46,
    77, 97, 105, 110, 0,
];
const POPUP_CLASS: &[u16] = &[
    66, 114, 105, 103, 104, 116, 110, 101, 115, 115, 67, 111, 110, 116, 114, 111, 108, 46,
    80, 111, 112, 117, 112, 0,
];

const ID_REFRESH: usize = 102;
const ID_HIDE: usize = 103;
const ID_EXIT: usize = 104;
const ID_OPEN: usize = 105;
const ID_UP: usize = 106;
const ID_DOWN: usize = 107;

const MAIN_CLIENT_W: i32 = 480;
const MAIN_CLIENT_H: i32 = 300;
const POPUP_LOGICAL_W: i32 = 350;
const POPUP_LOGICAL_H: i32 = 108;
const MAIN_STYLE: DWORD =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;

fn window_dpi(hwnd: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 96 } else { dpi }
}

fn window_scale(hwnd: HWND) -> f32 {
    window_dpi(hwnd) as f32 / 96.0
}

#[derive(Clone)]
struct MonitorState {
    name: String,
    percent: Option<i32>,
    error: Option<String>,
}

enum Request {
    Adjust(i32),
    Set(i32),
    Reconnect,
    Stop,
}

struct App {
    hwnd: HWND,
    popup: HWND,
    main_renderer: Option<Renderer>,
    popup_renderer: Option<Renderer>,
    icon: HICON,
    tx: Sender<Request>,
    state: Arc<Mutex<MonitorState>>,
    step: i32,
    tray: bool,
    main_dragging: bool,
    popup_dragging: bool,
    trim_initial_idle: bool,
    shortcut_error: Option<String>,
    dark: bool,
}

static APP: OnceLock<Mutex<App>> = OnceLock::new();

fn app_lock() -> std::sync::MutexGuard<'static, App> {
    APP.get().expect("APP not initialized").lock().unwrap()
}

fn post_invalidate(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, null(), FALSE);
    }
}

fn update_ui(app: &mut App) {
    post_invalidate(app.hwnd);
    if app.popup != 0 {
        post_invalidate(app.popup);
    }
}

fn slider_percent(x: i32, left: f32, right: f32) -> i32 {
    if right <= left {
        return 0;
    }
    ((((x as f32).clamp(left, right) - left) * 100.0 / (right - left))
        .round()
        .clamp(0.0, 100.0)) as i32
}

fn main_slider_value(x: i32, width: i32, scale: f32) -> i32 {
    slider_percent(x, 34.0 * scale, width as f32 - 34.0 * scale)
}

fn popup_slider_value(x: i32, width: i32, scale: f32) -> i32 {
    slider_percent(x, 16.0 * scale, width as f32 - 16.0 * scale)
}

fn popup_slider_hit(hwnd: HWND, x: i32, y: i32) -> bool {
    let mut client = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut client);
    }
    let scale = window_scale(hwnd);
    let w = ((client.right - client.left).max(1) as f32 / scale).max(260.0);
    let lx = x as f32 / scale;
    let ly = y as f32 / scale;
    lx >= 8.0 && lx <= w - 8.0 && (42.0..=98.0).contains(&ly)
}

fn main_hit(app: &App, x: i32, y: i32) -> Option<usize> {
    let mut client = RECT::default();
    unsafe {
        GetClientRect(app.hwnd, &mut client);
    }
    let scale = window_scale(app.hwnd);
    let w = ((client.right - client.left).max(1) as f32 / scale).max(320.0);
    let h = ((client.bottom - client.top).max(1) as f32 / scale).max(240.0);
    let lx = x as f32 / scale;
    let ly = y as f32 / scale;
    if (95.0..=150.0).contains(&ly) && lx >= 20.0 && lx <= w - 20.0 {
        return Some(1);
    }
    let by = h - 64.0;
    let button_w = (w - 84.0) / 3.0;
    if ly >= by && ly <= by + 38.0 {
        if lx >= 28.0 && lx <= 28.0 + button_w {
            return Some(ID_REFRESH);
        }
        if lx >= 42.0 + button_w && lx <= 42.0 + button_w * 2.0 {
            return Some(ID_HIDE);
        }
        if lx >= 56.0 + button_w * 2.0 && lx <= 56.0 + button_w * 3.0 {
            return Some(ID_EXIT);
        }
    }
    None
}

fn apply_main_style(hwnd: HWND, dark: bool) {
    let background = if dark { 0x1b1c1f } else { 0xf4f6f8 };
    let border = if dark { 0x444851 } else { 0xd5dbe2 };
    apply_dwm_style(hwnd, dark, Some(background), border);
}

fn apply_popup_style(hwnd: HWND, dark: bool) {
    let border = if dark { 0x444851 } else { 0xd5dbe2 };
    apply_dwm_style(hwnd, dark, None, border);
}

fn position_main_window(hwnd: HWND) {
    let dpi = window_dpi(hwnd);
    let scale = dpi as f32 / 96.0;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: (MAIN_CLIENT_W as f32 * scale).round() as i32,
        bottom: (MAIN_CLIENT_H as f32 * scale).round() as i32,
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rect, MAIN_STYLE, FALSE, 0, dpi);
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GetMonitorInfoW(monitor, &mut info);
    }
    let work_w = info.rcWork.right - info.rcWork.left;
    let work_h = info.rcWork.bottom - info.rcWork.top;
    let x = info.rcWork.left + (work_w - width).max(0) / 2;
    let y = info.rcWork.top + (work_h - height).max(0) / 2;
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn prepare_show_main(app: &mut App) -> (HWND, bool) {
    let release_capture = app.main_dragging || app.popup_dragging;
    app.main_dragging = false;
    app.popup_dragging = false;
    if app.popup != 0 {
        app.popup_renderer = None;
    }
    (app.popup, release_capture)
}

fn show_main_native(hwnd: HWND, popup: HWND, release_capture: bool) {
    if popup != 0 {
        unsafe {
            ShowWindow(popup, SW_HIDE);
        }
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
        UpdateWindow(hwnd);
        if release_capture {
            ReleaseCapture();
        }
    }
}

fn prepare_hide_main(app: &mut App) -> (HWND, bool, bool) {
    let release_capture = app.main_dragging || app.popup_dragging;
    app.main_dragging = false;
    app.popup_dragging = false;
    let main_released = app.main_renderer.take().is_some();
    let popup_released = app.popup_renderer.take().is_some();
    (app.popup, main_released || popup_released, release_capture)
}

fn hide_main_native(hwnd: HWND, popup: HWND, trim: bool, release_capture: bool) {
    unsafe {
        if popup != 0 {
            ShowWindow(popup, SW_HIDE);
        }
        ShowWindow(hwnd, SW_HIDE);
        if release_capture {
            ReleaseCapture();
        }
    }
    if trim {
        trim_working_set();
    }
}

fn prepare_popup(app: &mut App) -> Option<HWND> {
    if app.popup == 0 {
        return None;
    }
    app.popup_dragging = false;
    app.popup_renderer = None;
    Some(app.popup)
}

fn show_popup_native(popup: HWND) {
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor); }
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(monitor, &mut info);
    }
    let current_scale = window_scale(popup);
    let current_w = (POPUP_LOGICAL_W as f32 * current_scale).round() as i32;
    let current_h = (POPUP_LOGICAL_H as f32 * current_scale).round() as i32;
    unsafe {
        SetWindowPos(
            popup,
            HWND_TOPMOST,
            cursor.x,
            cursor.y,
            current_w,
            current_h,
            SWP_NOACTIVATE,
        );
    }
    let scale = window_scale(popup);
    let w = (POPUP_LOGICAL_W as f32 * scale).round() as i32;
    let h = (POPUP_LOGICAL_H as f32 * scale).round() as i32;
    let gap = (8.0 * scale).round() as i32;
    let mut x = cursor.x - w / 2;
    let mut y = if cursor.y >= info.rcWork.bottom {
        cursor.y - h - gap
    } else {
        cursor.y + gap
    };
    if info.rcWork.right > info.rcWork.left && info.rcWork.bottom > info.rcWork.top {
        let max_x = (info.rcWork.right - w).max(info.rcWork.left);
        let max_y = (info.rcWork.bottom - h).max(info.rcWork.top);
        x = x.clamp(info.rcWork.left, max_x);
        y = y.clamp(info.rcWork.top, max_y);
    }
    unsafe {
        SetWindowPos(
            popup,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        );
        SetForegroundWindow(popup);
        UpdateWindow(popup);
    }
}

fn hide_popup_now(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
    let (was_dragging, released) = {
        let mut app = app_lock();
        let was_dragging = app.popup_dragging;
        app.popup_dragging = false;
        (was_dragging, app.popup_renderer.take().is_some())
    };
    if was_dragging {
        unsafe {
            ReleaseCapture();
        }
    }
    if released {
        trim_working_set();
    }
}

fn tray_data(app: &App) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = app.hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = app.icon;
    let state = app.state.lock().unwrap();
    let tip = format!("{} · 亮度控制 · 单击调节", state.name);
    for (dst, c) in data.szTip[..127].iter_mut().zip(tip.encode_utf16()) { *dst = c; }
    data
}

fn add_tray(app: &mut App) {
    let data = tray_data(app);
    unsafe {
        app.tray = Shell_NotifyIconW(NIM_ADD, &data) != 0;
    }
}

fn update_tray(app: &App) {
    let data = tray_data(app);
    unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &data); }
}

fn dispatch_command(hwnd: HWND, id: usize) {
    let mut quit = false;
    let mut show_main = None;
    let mut hide_main = None;
    {
        let mut app = app_lock();
        match id {
            ID_REFRESH => {
                let _ = app.tx.send(Request::Reconnect);
            }
            ID_HIDE => hide_main = Some(prepare_hide_main(&mut app)),
            ID_EXIT => quit = true,
            ID_OPEN => show_main = Some(prepare_show_main(&mut app)),
            ID_UP => {
                let _ = app.tx.send(Request::Adjust(app.step));
            }
            ID_DOWN => {
                let _ = app.tx.send(Request::Adjust(-app.step));
            }
            _ => {}
        }
    }
    if let Some((popup, trim, release_capture)) = hide_main {
        hide_main_native(hwnd, popup, trim, release_capture);
    }
    if let Some((popup, release_capture)) = show_main {
        show_main_native(hwnd, popup, release_capture);
    }
    if quit {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}

fn tray_menu(hwnd: HWND, step: i32) -> usize {
    let menu = unsafe { CreatePopupMenu() };
    if menu == 0 { return 0; }
    let items = [
        (ID_OPEN, wide("打开完整窗口")),
        (ID_UP, wide(&format!("增加亮度 (+{step}%)"))),
        (ID_DOWN, wide(&format!("降低亮度 (-{step}%)"))),
        (ID_REFRESH, wide("重新检测主显示器")),
        (ID_EXIT, wide("退出")),
    ];
    unsafe {
        for (id, text) in &items[..4] { AppendMenuW(menu, 0, *id, text.as_ptr()); }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, 0, items[4].0, items[4].1.as_ptr());
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, 0, hwnd, null());
        DestroyMenu(menu);
        selected as usize
    }
}

unsafe fn apply_drag(app: &mut App, popup: bool, x: i32) {
    let hwnd = if popup { app.popup } else { app.hwnd };
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let width = client.right - client.left;
    let scale = window_scale(hwnd);
    let value = if popup {
        popup_slider_value(x, width, scale)
    } else {
        main_slider_value(x, width, scale)
    };
    let _ = app.tx.send(Request::Set(value));
    post_invalidate(hwnd);
}

unsafe fn paint_window(hwnd: HWND, popup: bool) -> LRESULT {
    let mut paint = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut paint);
    let mut client = RECT::default();
    if hdc != 0 && GetClientRect(hwnd, &mut client) != 0 && client.right > 0 && client.bottom > 0 {
        let scale = window_scale(hwnd);
        let mut app = app_lock();
        let App { state, main_renderer, popup_renderer, dark, shortcut_error, .. } = &mut *app;
        let slot = if popup { popup_renderer } else { main_renderer };
        if !slot.as_ref().is_some_and(|r| r.matches(client.right, client.bottom, scale)) {
            *slot = Renderer::new(hdc, client.right, client.bottom, scale, popup);
        }
        if let Some(renderer) = slot {
            let state = state.lock().unwrap().clone();
            renderer.paint(hdc, &state, shortcut_error.as_deref(), *dark, popup);
        }
    }
    EndPaint(hwnd, &paint);
    0
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let mut app = app_lock();
            app.hwnd = hwnd;
            app.dark = is_system_dark_mode();
            apply_main_style(hwnd, app.dark);
            app.main_renderer = None;
            let up = RegisterHotKey(hwnd, 1, MOD_CONTROL | MOD_ALT, VK_UP) != 0;
            let down = RegisterHotKey(hwnd, 2, MOD_CONTROL | MOD_ALT, VK_DOWN) != 0;
            if !up || !down {
                app.shortcut_error = Some(format!(
                    "快捷键注册失败：{}{}可能被其他软件占用。",
                    if up { "" } else { "Ctrl+Alt+↑ " },
                    if down { "" } else { "Ctrl+Alt+↓ " },
                ));
            }
            add_tray(&mut app);
            let popup_title = wide("");
            app.popup = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                POPUP_CLASS.as_ptr(),
                popup_title.as_ptr(),
                WS_POPUP,
                0,
                0,
                POPUP_LOGICAL_W,
                POPUP_LOGICAL_H,
                hwnd,
                0,
                GetModuleHandleW(null()),
                null(),
            );
            app.popup_renderer = None;
            if app.popup != 0 {
                apply_popup_style(app.popup, app.dark);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => paint_window(hwnd, false),
        WM_SIZE => {
            let released = {
                let mut app = app_lock();
                if loword(w) == SIZE_MINIMIZED {
                    app.main_renderer.take().is_some()
                } else {
                    post_invalidate(hwnd);
                    false
                }
            };
            if released {
                trim_working_set();
            }
            0
        }
        WM_DPICHANGED => {
            if l != 0 {
                let suggested = *(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    0,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            let mut app = app_lock();
            app.main_renderer = None;
            post_invalidate(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            let x = lparam_x(l);
            let y = lparam_y(l);
            let start_drag = {
                let mut app = app_lock();
                if let Some(hit) = main_hit(&app, x, y) {
                    if hit != 1 {
                        drop(app);
                        dispatch_command(hwnd, hit);
                        return 0;
                    }
                    app.main_dragging = true;
                    apply_drag(&mut app, false, x);
                    true
                } else {
                    false
                }
            };
            if start_drag {
                SetCapture(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            let app = &mut app_lock();
            if app.main_dragging {
                apply_drag(app, false, lparam_x(l));
            }
            0
        }
        WM_LBUTTONUP => {
            let was_dragging = {
                let mut app = app_lock();
                let was_dragging = app.main_dragging;
                app.main_dragging = false;
                was_dragging
            };
            if was_dragging {
                ReleaseCapture();
            }
            0
        }
        WM_CAPTURECHANGED => {
            app_lock().main_dragging = false;
            0
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(0, IDC_HAND));
            1
        }
        WM_HOTKEY => {
            let app = app_lock();
            let _ = app.tx.send(if w as i32 == 1 {
                Request::Adjust(app.step)
            } else {
                Request::Adjust(-app.step)
            });
            0
        }
        WM_DISPLAYCHANGE | WM_POWERBROADCAST => {
            if msg == WM_DISPLAYCHANGE || w == 7 || w == 18 {
                let app = app_lock();
                let _ = app.tx.send(Request::Reconnect);
            }
            1
        }
        WM_SETTINGCHANGE => {
            let mut app = app_lock();
            app.dark = is_system_dark_mode();
            apply_main_style(hwnd, app.dark);
            app.main_renderer = None;
            let popup = app.popup;
            if app.popup != 0 {
                app.popup_renderer = None;
                apply_popup_style(app.popup, app.dark);
            }
            update_tray(&app);
            post_invalidate(hwnd);
            if popup != 0 {
                post_invalidate(popup);
            }
            0
        }
        WM_STATE => {
            if w != 0 {
                let title = {
                    let app = app_lock();
                    update_tray(&app);
                    let state = app.state.lock().unwrap();
                    wide(&format!("{} · 亮度控制", state.name))
                };
                SetWindowTextW(hwnd, title.as_ptr());
            }
            let trim = {
                let mut app = app_lock();
                update_ui(&mut app);
                let trim = app.trim_initial_idle
                    && IsWindowVisible(app.hwnd) == 0
                    && (app.popup == 0 || IsWindowVisible(app.popup) == 0);
                app.trim_initial_idle = false;
                trim
            };
            if trim {
                trim_working_set();
            }
            0
        }
        WM_SHOW_MAIN => {
            let (popup, release_capture) = {
                let mut app = app_lock();
                prepare_show_main(&mut app)
            };
            show_main_native(hwnd, popup, release_capture);
            0
        }
        WM_TRAY => {
            let event = l as u32;
            if event == POPUP_WM_LBUTTONUP || event == POPUP_WM_LBUTTONDBLCLK || event == POPUP_NIN_SELECT {
                let popup = {
                    let mut app = app_lock();
                    prepare_popup(&mut app)
                };
                if let Some(popup) = popup {
                    unsafe {
                        ShowWindow(popup, SW_HIDE);
                    }
                    show_popup_native(popup);
                }
            } else if event == POPUP_WM_RBUTTONUP || event == POPUP_WM_CONTEXTMENU {
                let (popup, step, released, release_capture) = {
                    let mut app = app_lock();
                    let popup = app.popup;
                    let step = app.step;
                    let release_capture = app.popup_dragging;
                    app.popup_dragging = false;
                    let released = app.popup_renderer.take().is_some();
                    (popup, step, released, release_capture)
                };
                if popup != 0 {
                    unsafe {
                        ShowWindow(popup, SW_HIDE);
                        if release_capture {
                            ReleaseCapture();
                        }
                    }
                }
                if released {
                    trim_working_set();
                }
                let selected = tray_menu(hwnd, step);
                if selected != 0 {
                    dispatch_command(hwnd, selected);
                }
            }
            0
        }
        WM_CLOSE => {
            let (popup, trim, release_capture) = {
                let mut app = app_lock();
                prepare_hide_main(&mut app)
            };
            hide_main_native(hwnd, popup, trim, release_capture);
            0
        }
        WM_DESTROY => {
            let mut app = app_lock();
            let _ = app.tx.send(Request::Stop);
            if app.tray {
                let data = tray_data(&app);
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
            if app.popup != 0 {
                DestroyWindow(app.popup);
                app.popup = 0;
            }
            app.main_renderer = None;
            app.popup_renderer = None;
            UnregisterHotKey(hwnd, 1);
            UnregisterHotKey(hwnd, 2);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => paint_window(hwnd, true),
        WM_LBUTTONDOWN => {
            let x = lparam_x(l);
            let y = lparam_y(l);
            let start_drag = {
                let mut app = app_lock();
                if popup_slider_hit(hwnd, x, y) {
                    app.popup_dragging = true;
                    apply_drag(&mut app, true, x);
                    true
                } else {
                    false
                }
            };
            if start_drag {
                SetCapture(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            let app = &mut app_lock();
            if app.popup_dragging {
                apply_drag(app, true, lparam_x(l));
            }
            0
        }
        WM_LBUTTONUP => {
            let was_dragging = {
                let mut app = app_lock();
                let was_dragging = app.popup_dragging;
                app.popup_dragging = false;
                was_dragging
            };
            if was_dragging {
                ReleaseCapture();
            }
            0
        }
        WM_CAPTURECHANGED => {
            app_lock().popup_dragging = false;
            0
        }
        WM_ACTIVATE => {
            if (w & 0xffff) == WA_INACTIVE {
                hide_popup_now(hwnd);
            }
            0
        }
        WM_DPICHANGED => {
            if l != 0 {
                let suggested = *(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOACTIVATE,
                );
            }
            let mut app = app_lock();
            app.popup_renderer = None;
            post_invalidate(hwnd);
            0
        }
        WM_CLOSE => {
            hide_popup_now(hwnd);
            0
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(0, IDC_HAND));
            1
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

fn merge_request(current: &mut Request, next: Request) -> Option<Request> {
    if matches!(&next, Request::Stop) {
        *current = Request::Stop;
        return None;
    }
    match (&mut *current, next) {
        (Request::Adjust(a), Request::Adjust(b)) => {
            *a = (*a + b).clamp(-200, 200);
            None
        }
        (Request::Adjust(_), Request::Set(value)) | (Request::Set(_), Request::Set(value)) => {
            *current = Request::Set(value);
            None
        }
        (Request::Reconnect, Request::Reconnect) => None,
        (_, other) => Some(other),
    }
}

fn worker(hwnd: HWND, rx: Receiver<Request>, shared: Arc<Mutex<MonitorState>>) {
    let mut monitor = MonitorConnection::new();
    let mut connected = false;
    let mut deferred: Option<Request> = None;
    loop {
        let first = match deferred.take() {
            Some(request) => request,
            None => match rx.recv() {
                Ok(request) => request,
                Err(_) => break,
            },
        };
        if matches!(&first, Request::Stop) {
            break;
        }
        let mut req = first;
        while let Ok(next) = rx.try_recv() {
            if let Some(other) = merge_request(&mut req, next) {
                deferred = Some(other);
                break;
            }
            if matches!(&req, Request::Stop) {
                break;
            }
        }
        if matches!(&req, Request::Stop) {
            break;
        }
        let result: Result<i32, String> = (|| {
            match req {
                Request::Reconnect => {
                    monitor.connect()?;
                    connected = true;
                }
                Request::Adjust(delta) => {
                    if !connected { monitor.connect()?; connected = true; }
                    let current = monitor.read()?;
                    monitor.write(current + delta)?;
                }
                Request::Set(value) => {
                    if !connected { monitor.connect()?; connected = true; }
                    monitor.write(value)?;
                }
                Request::Stop => unreachable!(),
            }
            monitor.read()
        })();
        let (percent, error) = match result {
            Ok(value) => (Some(value), None),
            Err(error) => {
                connected = false;
                monitor.dispose();
                (None, Some(error))
            }
        };
        let renamed = {
            let mut state = shared.lock().unwrap();
            let renamed = state.name != monitor.name;
            if renamed { state.name.clone_from(&monitor.name); }
            state.percent = percent;
            state.error = error;
            renamed
        };
        unsafe { PostMessageW(hwnd, WM_STATE, renamed as WPARAM, 0); }
    }
}

fn register_class(class: &[u16], proc: WndProc, instance: HINSTANCE, icon: HICON) -> Result<(), String> {
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: proc,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: icon,
        hCursor: unsafe { LoadCursorW(0, IDC_ARROW) },
        hbrBackground: 0,
        lpszMenuName: null(),
        lpszClassName: class.as_ptr(),
        hIconSm: icon,
    };
    if unsafe { RegisterClassExW(&wc) } == 0 {
        Err(format!("无法注册窗口类 ({})", unsafe { GetLastError() }))
    } else { Ok(()) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { return; }
    if args.iter().any(|a| a == "--probe") {
        let path = args.windows(2).find(|a| a[0] == "--output").map(|a| a[1].as_str()).unwrap_or("rust-monitor-probe.txt");
        std::process::exit(run_probe(path));
    }
    let show = args.iter().any(|a| a == "--show");
    let step = args.windows(2).find(|a| a[0] == "--step").and_then(|a| a[1].parse::<i32>().ok()).filter(|v| (1..=20).contains(v)).unwrap_or(1);
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let mutex_name = wide("Local\\KTC.Primary.BrightnessControl.Rust.v1");
    let mutex = unsafe { CreateMutexW(null(), TRUE, mutex_name.as_ptr()) };
    if mutex != 0 && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let existing = unsafe { FindWindowW(MAIN_CLASS.as_ptr(), null()) };
        if existing != 0 { unsafe { PostMessageW(existing, WM_SHOW_MAIN, 0, 0); } }
        return;
    }
    let _eco_qos_enabled = cpu_policy::enable_eco_qos();
    let _cpu_policy = cpu_policy::apply();
    let instance = unsafe { GetModuleHandleW(null()) };
    let icon = unsafe { LoadIconW(instance, 1usize as LPCWSTR) };
    let icon = if icon != 0 {
        icon
    } else {
        unsafe { LoadIconW(0, IDI_APPLICATION) }
    };
    let state = Arc::new(Mutex::new(MonitorState { name: "主显示器".into(), percent: None, error: None }));
    let (tx, rx) = mpsc::channel();
    let app = App {
        hwnd: 0,
        popup: 0,
        main_renderer: None,
        popup_renderer: None,
        icon,
        tx: tx.clone(),
        state: state.clone(),
        step,
        tray: false,
        main_dragging: false,
        popup_dragging: false,
        trim_initial_idle: !show,
        shortcut_error: None,
        dark: is_system_dark_mode(),
    };
    if APP.set(Mutex::new(app)).is_err() { return; }
    if register_class(MAIN_CLASS, wnd_proc, instance, icon).is_err() { return; }
    if register_class(POPUP_CLASS, popup_proc, instance, icon).is_err() { return; }
    let title = wide("主显示器 · 亮度控制");
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            MAIN_CLASS.as_ptr(),
            title.as_ptr(),
            MAIN_STYLE,
            0x80000000u32 as i32,
            0x80000000u32 as i32,
            MAIN_CLIENT_W,
            MAIN_CLIENT_H,
            0,
            0,
            instance,
            null(),
        )
    };
    if hwnd == 0 { return; }
    position_main_window(hwnd);
    let _thread = thread::spawn(move || worker(hwnd, rx, state));
    let initial_popup = {
        let mut app = app_lock();
        let _ = app.tx.send(Request::Reconnect);
        if show {
            Some(prepare_show_main(&mut app))
        } else {
            None
        }
    };
    if let Some((popup, release_capture)) = initial_popup {
        show_main_native(hwnd, popup, release_capture);
    }
    let mut msg: MSG = unsafe { zeroed() };
    loop {
        let result = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if result <= 0 { break; }
        unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_mapping_respects_scale_and_bounds() {
        assert_eq!(main_slider_value(34, 480, 1.0), 0);
        assert_eq!(main_slider_value(446, 480, 1.0), 100);
        assert_eq!(main_slider_value(240, 480, 1.0), 50);
        assert_eq!(main_slider_value(51, 480, 1.5), 0);
        assert_eq!(main_slider_value(720 - 51, 720, 1.5), 100);
        assert_eq!(popup_slider_value(16, 350, 1.0), 0);
        assert_eq!(popup_slider_value(334, 350, 1.0), 100);
    }

    #[test]
    fn merge_request_combines_adjacent_adjustments() {
        let mut request = Request::Adjust(1);
        assert!(merge_request(&mut request, Request::Adjust(4)).is_none());
        match request {
            Request::Adjust(delta) => assert_eq!(delta, 5),
            _ => panic!("expected combined adjustment"),
        }
    }

    #[test]
    fn merge_request_keeps_slider_value_and_order_sensitive_requests() {
        let mut request = Request::Adjust(2);
        assert!(merge_request(&mut request, Request::Set(40)).is_none());
        assert!(matches!(request, Request::Set(40)));

        let mut request = Request::Set(40);
        assert!(merge_request(&mut request, Request::Set(55)).is_none());
        assert!(matches!(request, Request::Set(55)));

        let mut request = Request::Reconnect;
        let deferred = merge_request(&mut request, Request::Adjust(1));
        assert!(matches!(request, Request::Reconnect));
        assert!(matches!(deferred, Some(Request::Adjust(1))));
    }

    #[test]
    fn merge_request_honors_stop() {
        let mut request = Request::Set(20);
        assert!(merge_request(&mut request, Request::Stop).is_none());
        assert!(matches!(request, Request::Stop));
    }

    #[test]
    fn notification_icon_layout_matches_x64_abi() {
        assert_eq!(size_of::<NOTIFYICONDATAW>(), 976);
    }
}
