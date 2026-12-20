#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::sync::OnceLock;

pub type BOOL = i32;
pub type HWND = isize;
pub type HMONITOR = isize;
pub type HDC = isize;
pub type HICON = isize;
pub type HINSTANCE = isize;
pub type HCURSOR = isize;
pub type HBRUSH = isize;
pub type HMENU = isize;
pub type LPARAM = isize;
pub type WPARAM = usize;
pub type LRESULT = isize;
pub type UINT = u32;
pub type DWORD = u32;
pub type WCHAR = u16;
pub type LPCWSTR = *const WCHAR;
pub type LPWSTR = *mut WCHAR;

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

pub const WM_CREATE: UINT = 0x0001;
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_ACTIVATE: UINT = 0x0006;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_SETTINGCHANGE: UINT = 0x001A;
pub const WM_SETCURSOR: UINT = 0x0020;
pub const WM_DISPLAYCHANGE: UINT = 0x007E;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_MOUSEWHEEL: UINT = 0x020A;
pub const WM_CAPTURECHANGED: UINT = 0x0215;
pub const WM_POWERBROADCAST: UINT = 0x0218;
pub const WM_MOUSELEAVE: UINT = 0x02A3;
pub const WM_DPICHANGED: UINT = 0x02E0;
pub const WM_HOTKEY: UINT = 0x0312;
pub const WM_USER: UINT = 0x0400;
pub const WM_TRAY: UINT = WM_USER + 1;
pub const WM_STATE: UINT = WM_USER + 2;
pub const WM_SHOW_MAIN: UINT = WM_USER + 3;

pub const WA_INACTIVE: usize = 0;
pub const SIZE_MINIMIZED: usize = 1;

pub const MOD_CONTROL: UINT = 0x0002;
pub const MOD_ALT: UINT = 0x0001;
pub const VK_END: UINT = 0x23;
pub const VK_HOME: UINT = 0x24;
pub const VK_LEFT: UINT = 0x25;
pub const VK_UP: UINT = 0x26;
pub const VK_RIGHT: UINT = 0x27;
pub const VK_DOWN: UINT = 0x28;
pub const VK_ESCAPE: UINT = 0x1B;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOW: i32 = 5;
pub const SW_RESTORE: i32 = 9;

pub const SWP_NOZORDER: UINT = 0x0004;
pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const SWP_SHOWWINDOW: UINT = 0x0040;
pub const SWP_NOOWNERZORDER: UINT = 0x0200;

pub const HWND_TOP: HWND = 0;
pub const HWND_TOPMOST: HWND = -1;

pub const WS_OVERLAPPED: DWORD = 0x00000000;
pub const WS_POPUP: DWORD = 0x80000000;
pub const WS_CAPTION: DWORD = 0x00C00000;
pub const WS_SYSMENU: DWORD = 0x00080000;
pub const WS_MINIMIZEBOX: DWORD = 0x00020000;
pub const WS_CLIPCHILDREN: DWORD = 0x02000000;
pub const WS_EX_TOOLWINDOW: DWORD = 0x00000080;
pub const WS_EX_TOPMOST: DWORD = 0x00000008;

pub const MF_SEPARATOR: UINT = 0x00000800;
pub const TPM_RETURNCMD: UINT = 0x0100;
pub const TPM_NONOTIFY: UINT = 0x0080;

pub const MONITOR_DEFAULTTOPRIMARY: DWORD = 1;
pub const MONITOR_DEFAULTTONEAREST: DWORD = 2;
pub const MONITORINFOF_PRIMARY: DWORD = 1;

pub const NIM_ADD: DWORD = 0;
pub const NIM_MODIFY: DWORD = 1;
pub const NIM_DELETE: DWORD = 2;
pub const NIF_MESSAGE: DWORD = 1;
pub const NIF_ICON: DWORD = 2;
pub const NIF_TIP: DWORD = 4;

pub const IDI_APPLICATION: LPCWSTR = 32512usize as LPCWSTR;
pub const IDC_ARROW: LPCWSTR = 32512usize as LPCWSTR;
pub const IDC_HAND: LPCWSTR = 32649usize as LPCWSTR;
pub const ERROR_ALREADY_EXISTS: DWORD = 183;

pub const TME_LEAVE: DWORD = 0x00000002;
pub const HTCLIENT: usize = 1;

pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
pub const HKEY_CURRENT_USER: isize = -2147483647;
pub const RRF_RT_REG_DWORD: DWORD = 0x00000010;

pub const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
pub const DWMWA_BORDER_COLOR: DWORD = 34;
pub const DWMWA_CAPTION_COLOR: DWORD = 35;
pub const DWMWA_TEXT_COLOR: DWORD = 36;
pub const DWMWCP_ROUND: DWORD = 2;

pub const POPUP_WM_LBUTTONUP: u32 = 0x0202;
pub const POPUP_WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const POPUP_WM_RBUTTONUP: u32 = 0x0205;
pub const POPUP_WM_CONTEXTMENU: u32 = 0x007B;
pub const POPUP_NIN_SELECT: u32 = 0x0400;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
    pub private: DWORD,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

impl Default for PAINTSTRUCT {
    fn default() -> Self {
        Self {
            hdc: 0,
            fErase: 0,
            rcPaint: RECT::default(),
            fRestore: 0,
            fIncUpdate: 0,
            rgbReserved: [0; 32],
        }
    }
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: DWORD,
    pub dwFlags: DWORD,
    pub hwndTrack: HWND,
    pub dwHoverTime: DWORD,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WndProc,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCWSTR,
    pub lpszClassName: LPCWSTR,
    pub hIconSm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MONITORINFO {
    pub cbSize: UINT,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PHYSICAL_MONITOR {
    pub hPhysicalMonitor: isize,
    pub szPhysicalMonitorDescription: [WCHAR; 128],
}

impl Default for PHYSICAL_MONITOR {
    fn default() -> Self {
        Self {
            hPhysicalMonitor: 0,
            szPhysicalMonitorDescription: [0; 128],
        }
    }
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub uTimeout: UINT,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: [u8; 16],
    pub hBalloonIcon: HICON,
}

pub type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;
pub type MonitorEnumProc =
    unsafe extern "system" fn(HMONITOR, HDC, *mut RECT, LPARAM) -> BOOL;

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        ex: DWORD,
        class: LPCWSTR,
        title: LPCWSTR,
        style: DWORD,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *const c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn SetWindowTextW(hwnd: HWND, text: LPCWSTR) -> BOOL;
    pub fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    pub fn UpdateWindow(hwnd: HWND) -> BOOL;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: UINT,
    ) -> BOOL;
    pub fn GetDpiForWindow(hwnd: HWND) -> UINT;
    pub fn AdjustWindowRectExForDpi(
        rect: *mut RECT,
        style: DWORD,
        menu: BOOL,
        ex: DWORD,
        dpi: UINT,
    ) -> BOOL;
    pub fn PostMessageW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> BOOL;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> i32;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(code: i32);
    pub fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: UINT, key: UINT) -> BOOL;
    pub fn UnregisterHotKey(hwnd: HWND, id: i32) -> BOOL;
    pub fn LoadCursorW(instance: HINSTANCE, name: LPCWSTR) -> HCURSOR;
    pub fn LoadIconW(instance: HINSTANCE, name: LPCWSTR) -> HICON;
    pub fn SetCursor(cursor: HCURSOR) -> HCURSOR;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn TrackMouseEvent(event: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn GetCursorPos(point: *mut POINT) -> BOOL;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn IsIconic(hwnd: HWND) -> BOOL;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: UINT, id: usize, text: LPCWSTR) -> BOOL;
    pub fn DestroyMenu(menu: HMENU) -> BOOL;
    pub fn TrackPopupMenu(
        menu: HMENU,
        flags: UINT,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: HWND,
        rect: *const RECT,
    ) -> UINT;
    pub fn EnumDisplayMonitors(
        dc: HDC,
        clip: *const RECT,
        proc: MonitorEnumProc,
        data: LPARAM,
    ) -> BOOL;
    pub fn GetMonitorInfoW(monitor: HMONITOR, info: *mut MONITORINFO) -> BOOL;
    pub fn MonitorFromPoint(point: POINT, flags: DWORD) -> HMONITOR;
    pub fn FindWindowW(class: LPCWSTR, title: LPCWSTR) -> HWND;
    pub fn BeginPaint(hwnd: HWND, paint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hwnd: HWND, paint: *const PAINTSTRUCT) -> BOOL;
    pub fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    pub fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(name: LPCWSTR) -> HINSTANCE;
    pub fn CreateMutexW(attributes: *const c_void, owner: BOOL, name: LPCWSTR) -> isize;
    pub fn GetLastError() -> DWORD;
    pub fn LoadLibraryW(name: LPCWSTR) -> HINSTANCE;
    pub fn GetProcAddress(module: HINSTANCE, name: *const u8) -> *const c_void;
    pub fn GetCurrentProcess() -> isize;
    pub fn SetProcessWorkingSetSize(process: isize, min_size: usize, max_size: usize) -> BOOL;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegGetValueW(
        hkey: isize,
        subkey: LPCWSTR,
        value: LPCWSTR,
        flags: DWORD,
        r#type: *mut DWORD,
        data: *mut c_void,
        data_size: *mut DWORD,
    ) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn Shell_NotifyIconW(message: DWORD, data: *const NOTIFYICONDATAW) -> BOOL;
}

pub fn wide(text: &str) -> Vec<WCHAR> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn loword(value: WPARAM) -> usize {
    value & 0xFFFF
}

pub fn wheel_delta(value: WPARAM) -> i16 {
    ((value >> 16) & 0xFFFF) as i16
}

pub fn lparam_x(value: LPARAM) -> i32 {
    (value & 0xFFFF) as i16 as i32
}

pub fn lparam_y(value: LPARAM) -> i32 {
    ((value >> 16) & 0xFFFF) as i16 as i32
}

pub fn colorref(rgb: u32) -> u32 {
    let r = (rgb >> 16) & 0xFF;
    let g = (rgb >> 8) & 0xFF;
    let b = rgb & 0xFF;
    r | (g << 8) | (b << 16)
}

pub fn read_reg_dword(subkey: &str, value_name: &str) -> Option<u32> {
    let subkey_w = wide(subkey);
    let value_w = wide(value_name);
    let mut data: u32 = 0;
    let mut size: DWORD = std::mem::size_of::<u32>() as DWORD;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    if status == 0 { Some(data) } else { None }
}

pub fn is_system_dark_mode() -> bool {
    read_reg_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v == 0)
    .unwrap_or(false)
}

pub fn apply_dwm_style(hwnd: HWND, dark: bool, caption_rgb: Option<u32>, border_rgb: u32) {
    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(HWND, DWORD, *const c_void, DWORD) -> i32;
    static DWM_SET_WINDOW_ATTRIBUTE: OnceLock<Option<DwmSetWindowAttributeFn>> = OnceLock::new();
    let set_attribute = *DWM_SET_WINDOW_ATTRIBUTE.get_or_init(|| unsafe {
        let module = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if module == 0 {
            return None;
        }
        let proc = GetProcAddress(module, b"DwmSetWindowAttribute\0".as_ptr());
        if proc.is_null() {
            None
        } else {
            Some(std::mem::transmute(proc))
        }
    });
    let Some(set_attribute) = set_attribute else {
        return;
    };
    unsafe {
        let dark_val: BOOL = if dark { TRUE } else { FALSE };
        let _ = set_attribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const BOOL as *const c_void,
            std::mem::size_of::<BOOL>() as DWORD,
        );
        let corner: DWORD = DWMWCP_ROUND;
        let _ = set_attribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const DWORD as *const c_void,
            std::mem::size_of::<DWORD>() as DWORD,
        );
        let border = colorref(border_rgb);
        let _ = set_attribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as DWORD,
        );
        if let Some(cap) = caption_rgb {
            let cap_color = colorref(cap);
            let _ = set_attribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &cap_color as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as DWORD,
            );
        }
    }
}

pub fn trim_working_set() {
    unsafe {
        let process = GetCurrentProcess();
        let _ = SetProcessWorkingSetSize(process, usize::MAX, usize::MAX);
    }
}
