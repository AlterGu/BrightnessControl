//! Resolve the same HMONITOR that DXVA2 controls, not the first active display.
use crate::win32::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

const QDC_ONLY_ACTIVE_PATHS: u32 = 2;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
const GET_SOURCE_NAME: u32 = 1;
const GET_TARGET_NAME: u32 = 2;

#[repr(C)]
#[derive(Default)]
struct MonitorInfoEx {
    base: MONITORINFO,
    device: [u16; 32],
}

// LUID is two 32-bit words with 4-byte alignment, not a Rust u64.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Endpoint {
    adapter: [u32; 2],
    id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PathInfo {
    source: Endpoint,
    source_mode: u32,
    source_status: u32,
    target: Endpoint,
    target_mode: u32,
    output: u32,
    rotation: u32,
    scaling: u32,
    refresh: [u32; 2],
    scanline: u32,
    available: i32,
    target_status: u32,
    flags: u32,
}

// QueryDisplayConfig requires mode storage even though only paths are used.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ModeInfo {
    kind: u32,
    id: u32,
    adapter: [u32; 2],
    mode_union: [u64; 6],
}

#[repr(C)]
#[derive(Default)]
struct Header {
    kind: u32,
    size: u32,
    endpoint: Endpoint,
}

#[repr(C)]
#[derive(Default)]
struct SourceName {
    header: Header,
    device: [u16; 32],
}

#[repr(C)]
struct TargetName {
    header: Header,
    flags: u32,
    output: u32,
    manufacturer: u16,
    product: u16,
    connector: u32,
    friendly: [u16; 64],
    device_path: [u16; 128],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDisplayConfigBufferSizes(flags: u32, paths: *mut u32, modes: *mut u32) -> i32;
    fn QueryDisplayConfig(
        flags: u32,
        path_count: *mut u32,
        paths: *mut PathInfo,
        mode_count: *mut u32,
        modes: *mut ModeInfo,
        topology: *mut u32,
    ) -> i32;
    fn DisplayConfigGetDeviceInfo(header: *mut Header) -> i32;
}

fn active_paths() -> Option<Vec<PathInfo>> {
    // A hotplug can invalidate the buffer sizes between the two calls.
    for _ in 0..3 {
        let (mut n, mut m) = (0, 0);
        if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) } != 0
            || n == 0
            || m == 0
        {
            return None;
        }
        let mut paths = vec![PathInfo::default(); n as usize];
        let mut modes = vec![ModeInfo::default(); m as usize];
        let status = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut n,
                paths.as_mut_ptr(),
                &mut m,
                modes.as_mut_ptr(),
                null_mut(),
            )
        };
        match status {
            0 => {
                paths.truncate(n as usize);
                return Some(paths);
            }
            ERROR_INSUFFICIENT_BUFFER => continue,
            _ => return None,
        }
    }
    None
}

fn source_device(source: Endpoint) -> Option<[u16; 32]> {
    let mut packet = SourceName {
        header: Header {
            kind: GET_SOURCE_NAME,
            size: size_of::<SourceName>() as u32,
            endpoint: source,
        },
        ..Default::default()
    };
    let status = unsafe { DisplayConfigGetDeviceInfo((&raw mut packet).cast()) };
    (status == 0).then_some(packet.device)
}

fn terminated(s: &[u16]) -> &[u16] {
    s.split(|&c| c == 0).next().unwrap_or_default()
}

fn unique_target(
    device: &[u16],
    paths: &[PathInfo],
    mut lookup: impl FnMut(Endpoint) -> Option<[u16; 32]>,
) -> Option<Endpoint> {
    let device = terminated(device);
    if device.is_empty() {
        return None;
    }
    let mut found = None;
    for path in paths {
        if let Some(source) = lookup(path.source) {
            if terminated(&source) == device {
                // Mirrored targets have no guaranteed correspondence to DXVA2 handle order.
                if found.is_some() {
                    return None;
                }
                found = Some(path.target);
            }
        }
    }
    found
}

pub(super) fn model(text: &[u16]) -> Option<String> {
    let raw = String::from_utf16_lossy(terminated(text));
    let name = raw.trim();
    let placeholders = [
        "Generic PnP Monitor",
        "Generic Non-PnP Monitor",
        "Generic Monitor",
        "Default Monitor",
        "通用即插即用监视器",
        "通用非即插即用监视器",
        "通用监视器",
        "默认监视器",
    ];
    if name.is_empty()
        || name.chars().any(char::is_control)
        || placeholders.iter().any(|s| name.eq_ignore_ascii_case(s))
    {
        None
    } else {
        Some(name.to_owned())
    }
}

pub(super) fn friendly_name(monitor: HMONITOR) -> Option<String> {
    let mut info = MonitorInfoEx::default();
    info.base.cbSize = size_of::<MonitorInfoEx>() as u32;
    if unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) } == 0 {
        return None;
    }
    let endpoint = unique_target(&info.device, &active_paths()?, source_device)?;
    // All fields are integers. Windows fills the friendly name from EDID or the driver.
    let mut packet: TargetName = unsafe { zeroed() };
    packet.header = Header {
        kind: GET_TARGET_NAME,
        size: size_of::<TargetName>() as u32,
        endpoint,
    };
    if unsafe { DisplayConfigGetDeviceInfo((&raw mut packet).cast()) } != 0 {
        return None;
    }
    model(&packet.friendly)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win32::wide;
    #[test]
    fn displayconfig_layout() {
        assert_eq!(size_of::<MonitorInfoEx>(), 104);
        assert_eq!(size_of::<PathInfo>(), 72);
        assert_eq!(size_of::<ModeInfo>(), 64);
        assert_eq!(size_of::<SourceName>(), 84);
        assert_eq!(size_of::<TargetName>(), 420);
    }
    #[test]
    fn matches_primary_across_adapters_and_rejects_clones() {
        let mut paths = [PathInfo::default(); 2];
        paths[1].source.adapter[0] = 1;
        paths[1].target.id = 42;
        let lookup = |s: Endpoint| {
            let mut name = [0; 32];
            name[0] = 65 + s.adapter[0] as u16;
            Some(name)
        };
        assert_eq!(unique_target(&wide("B"), &paths, lookup).unwrap().id, 42);
        assert!(unique_target(&wide("C"), &paths, lookup).is_none());
        paths[0].source = paths[1].source;
        assert!(unique_target(&wide("B"), &paths, lookup).is_none());
    }
    #[test]
    fn filters_placeholders_and_preserves_model() {
        assert_eq!(model(&wide("  H27E7\r\n\0junk")).as_deref(), Some("H27E7"));
        assert_eq!(
            model(&wide("DELL U2723QE")).as_deref(),
            Some("DELL U2723QE")
        );
        for label in [
            "",
            "  ",
            "Generic PnP Monitor",
            "通用即插即用监视器",
            "x\ny",
        ] {
            assert!(model(&wide(label)).is_none());
        }
    }
}
