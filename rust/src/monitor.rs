use std::mem::{size_of, zeroed};
use std::ptr::null;
use std::sync::OnceLock;

use crate::display_name;
use crate::win32::{
    BOOL, DWORD, EnumDisplayMonitors, GetLastError, GetMonitorInfoW, GetProcAddress, HDC,
    HINSTANCE, HMONITOR, LPARAM, LoadLibraryW, MONITORINFO, MONITORINFOF_PRIMARY, PHYSICAL_MONITOR,
    RECT, TRUE, wide,
};

pub fn clamp_percent(value: i32) -> i32 {
    value.clamp(0, 100)
}

pub fn raw_to_percent(value: u32, min: u32, max: u32) -> Result<i32, String> {
    if max <= min {
        return Err("显示器返回了无效的亮度范围".into());
    }
    let clamped = value.clamp(min, max);
    Ok(clamp_percent(
        (((clamped - min) as f64 * 100.0 / (max - min) as f64).round()) as i32,
    ))
}

pub fn percent_to_raw(percent: i32, min: u32, max: u32) -> Result<u32, String> {
    if max <= min {
        return Err("显示器返回了无效的亮度范围".into());
    }
    Ok((min as f64 + clamp_percent(percent) as f64 * (max - min) as f64 / 100.0).round() as u32)
}

type DxGetNumber = unsafe extern "system" fn(HMONITOR, *mut DWORD) -> BOOL;
type DxGetPhysical = unsafe extern "system" fn(HMONITOR, DWORD, *mut PHYSICAL_MONITOR) -> BOOL;
type DxDestroy = unsafe extern "system" fn(isize) -> BOOL;
type DxGetBrightness = unsafe extern "system" fn(isize, *mut DWORD, *mut DWORD, *mut DWORD) -> BOOL;
type DxSetBrightness = unsafe extern "system" fn(isize, DWORD) -> BOOL;
type DxGetVcp = unsafe extern "system" fn(isize, u8, *mut DWORD, *mut DWORD, *mut DWORD) -> BOOL;
type DxSetVcp = unsafe extern "system" fn(isize, u8, DWORD) -> BOOL;

struct Dxva2 {
    _module: HINSTANCE,
    get_number: DxGetNumber,
    get_physical: DxGetPhysical,
    destroy: DxDestroy,
    get_brightness: DxGetBrightness,
    set_brightness: DxSetBrightness,
    get_vcp: DxGetVcp,
    set_vcp: DxSetVcp,
}

unsafe impl Send for Dxva2 {}
unsafe impl Sync for Dxva2 {}

static DXVA2: OnceLock<Option<Dxva2>> = OnceLock::new();

fn dxva2() -> Option<&'static Dxva2> {
    DXVA2
        .get_or_init(|| unsafe {
            let module = LoadLibraryW(wide("dxva2.dll").as_ptr());
            if module == 0 {
                return None;
            }
            let get = |name: &[u8]| GetProcAddress(module, name.as_ptr());
            let p_num = get(b"GetNumberOfPhysicalMonitorsFromHMONITOR\0");
            let p_phys = get(b"GetPhysicalMonitorsFromHMONITOR\0");
            let p_dest = get(b"DestroyPhysicalMonitor\0");
            let p_getb = get(b"GetMonitorBrightness\0");
            let p_setb = get(b"SetMonitorBrightness\0");
            let p_getv = get(b"GetVCPFeatureAndVCPFeatureReply\0");
            let p_setv = get(b"SetVCPFeature\0");
            if p_num.is_null()
                || p_phys.is_null()
                || p_dest.is_null()
                || p_getb.is_null()
                || p_setb.is_null()
                || p_getv.is_null()
                || p_setv.is_null()
            {
                return None;
            }
            Some(Dxva2 {
                _module: module,
                get_number: std::mem::transmute(p_num),
                get_physical: std::mem::transmute(p_phys),
                destroy: std::mem::transmute(p_dest),
                get_brightness: std::mem::transmute(p_getb),
                set_brightness: std::mem::transmute(p_setb),
                get_vcp: std::mem::transmute(p_getv),
                set_vcp: std::mem::transmute(p_setv),
            })
        })
        .as_ref()
}

pub struct MonitorConnection {
    pub handles: Vec<PHYSICAL_MONITOR>,
    pub handle: isize,
    pub min: u32,
    pub max: u32,
    pub use_vcp: bool,
    pub name: String,
}

impl MonitorConnection {
    pub fn new() -> Self {
        Self {
            handles: Vec::new(),
            handle: 0,
            min: 0,
            max: 0,
            use_vcp: false,
            name: "主显示器".into(),
        }
    }

    pub fn connect(&mut self) -> Result<(), String> {
        self.dispose();
        self.name = "主显示器".into();

        let mut primary: HMONITOR = 0;
        unsafe extern "system" fn find_primary(
            monitor: HMONITOR,
            _dc: HDC,
            _rect: *mut RECT,
            data: LPARAM,
        ) -> BOOL {
            let primary = unsafe { &mut *(data as *mut HMONITOR) };
            let mut info: MONITORINFO = unsafe { zeroed() };
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0
                && (info.dwFlags & MONITORINFOF_PRIMARY) != 0
            {
                *primary = monitor;
            }
            TRUE
        }

        unsafe {
            if EnumDisplayMonitors(0, null(), find_primary, &mut primary as *mut _ as LPARAM) == 0 {
                return Err(format!("无法枚举显示器 ({})", GetLastError()));
            }
        }
        if primary == 0 {
            return Err("未找到当前主显示器".into());
        }

        // Naming is optional and must not prevent DDC/CI on unsupported drivers.
        if let Some(model) = display_name::friendly_name(primary) {
            self.name = model;
        }
        let dx = dxva2().ok_or_else(|| "系统缺少 dxva2.dll".to_string())?;
        let mut count = 0u32;
        unsafe {
            if (dx.get_number)(primary, &mut count) == 0 {
                return Err(format!("无法读取物理显示器 ({})", GetLastError()));
            }
        }
        if count == 0 || count > 64 {
            return Err("主显示器没有可用的 DDC/CI 设备".into());
        }

        self.handles = vec![PHYSICAL_MONITOR::default(); count as usize];
        unsafe {
            if (dx.get_physical)(primary, count, self.handles.as_mut_ptr()) == 0 {
                self.handles.clear();
                return Err(format!("无法连接物理显示器 ({})", GetLastError()));
            }
        }

        // Some drivers return hPhysicalMonitor == 0 as a valid handle.
        self.handle = self.handles[0].hPhysicalMonitor;
        if self.name == "主显示器" || count > 1 {
            self.name = display_name::model(&self.handles[0].szPhysicalMonitorDescription)
                .unwrap_or_else(|| "主显示器".into());
        }
        self.read().map(|_| ())
    }

    pub fn read(&mut self) -> Result<i32, String> {
        if self.handles.is_empty() {
            return Err("显示器尚未连接".into());
        }
        let dx = dxva2().ok_or_else(|| "系统缺少 dxva2.dll".to_string())?;
        let (mut min, mut current, mut max) = (0u32, 0u32, 0u32);
        unsafe {
            if !self.use_vcp
                && (dx.get_brightness)(self.handle, &mut min, &mut current, &mut max) == TRUE
            {
                self.min = min;
                self.max = max;
                return raw_to_percent(current, min, max);
            }
        }

        self.use_vcp = true;
        self.min = 0;
        let mut vcp_type = 0u32;
        unsafe {
            if (dx.get_vcp)(self.handle, 0x10, &mut vcp_type, &mut current, &mut max) == 0 {
                return Err(format!(
                    "显示器未响应亮度读取；请开启 DDC/CI ({})",
                    GetLastError()
                ));
            }
        }
        self.max = max;
        raw_to_percent(current, 0, max)
    }

    pub fn write(&mut self, percent: i32) -> Result<(), String> {
        if self.handles.is_empty() {
            return Err("显示器尚未连接".into());
        }
        let dx = dxva2().ok_or_else(|| "系统缺少 dxva2.dll".to_string())?;
        let value = percent_to_raw(percent, self.min, self.max)?;
        unsafe {
            if !self.use_vcp && (dx.set_brightness)(self.handle, value) != 0 {
                return Ok(());
            }
            if (dx.set_vcp)(self.handle, 0x10, value) == 0 {
                return Err(format!("亮度设置失败 ({})", GetLastError()));
            }
        }
        self.use_vcp = true;
        Ok(())
    }

    pub fn dispose(&mut self) {
        if let Some(dx) = dxva2() {
            for monitor in self.handles.drain(..) {
                unsafe {
                    let _ = (dx.destroy)(monitor.hPhysicalMonitor);
                }
            }
        } else {
            self.handles.clear();
        }
        self.handle = 0;
        self.min = 0;
        self.max = 0;
        self.use_vcp = false;
    }
}

impl Drop for MonitorConnection {
    fn drop(&mut self) {
        self.dispose();
    }
}

pub fn run_probe(path: &str) -> i32 {
    let mut monitor = MonitorConnection::new();
    let result = monitor.connect();
    let report = match result {
        Ok(()) => match monitor.read() {
            Ok(percent) => format!(
                "Success=true\nName={}\nHandle=0x{:X}\nPercent={}\nRawRange={}..{}",
                monitor.name, monitor.handle, percent, monitor.min, monitor.max
            ),
            Err(e) => format!("Success=false\nName={}\nHandle=0x{:X}\nError={e}", monitor.name, monitor.handle),
        },
        Err(e) => format!(
            "Success=false\nName={}\nHandle=0x{:X}\nMonitorCount={}\nError={e}",
            monitor.name,
            monitor.handle,
            monitor.handles.len()
        ),
    };
    let _ = std::fs::write(path, &report);
    if report.contains("Success=true") { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_percent_roundtrip() {
        for p in 0..=100 {
            let raw = percent_to_raw(p, 0, 100).unwrap();
            assert_eq!(raw, p as u32);
            assert_eq!(raw_to_percent(raw, 0, 100).unwrap(), p);
        }
        assert_eq!(percent_to_raw(50, 10, 110).unwrap(), 60);
        assert_eq!(raw_to_percent(60, 10, 110).unwrap(), 50);
    }

    #[test]
    fn invalid_range_returns_error() {
        assert!(raw_to_percent(50, 100, 100).is_err());
        assert!(percent_to_raw(50, 100, 50).is_err());
    }
}