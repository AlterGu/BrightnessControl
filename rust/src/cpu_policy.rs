use crate::win32::{GetCurrentProcess, GetModuleHandleW, GetProcAddress, HINSTANCE, wide};
use std::mem::size_of;
use std::sync::OnceLock;

const CPU_SET_INFORMATION: u32 = 0;
const IDLE_PRIORITY_CLASS: u32 = 0x40;
const CURRENT_THREAD: isize = -2;
const PROCESS_POWER_THROTTLING: u32 = 4;
const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CpuSetInfo {
    size: u32,
    kind: u32,
    id: u32,
    group: u16,
    logical_processor_index: u8,
    core_index: u8,
    cache_index: u8,
    numa_node_index: u8,
    efficiency_class: u8,
    flags: u8,
    reserved: u32,
    allocation_tag: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CpuSet {
    id: u32,
    group: u16,
    logical_processor_index: u8,
    efficiency_class: u8,
}

type GetCpuSets = unsafe extern "system" fn(*mut CpuSetInfo, u32, *mut u32, isize, u32) -> i32;
type SetProcessCpuSets = unsafe extern "system" fn(isize, *const u32, u32) -> i32;
type SetThreadCpuSets = unsafe extern "system" fn(isize, *const u32, u32) -> i32;
type SetPriority = unsafe extern "system" fn(isize, u32) -> i32;
type GetPriority = unsafe extern "system" fn(isize) -> u32;
type SetProcessInformation =
    unsafe extern "system" fn(isize, u32, *const PowerThrottlingState, u32) -> i32;

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PowerThrottlingState {
    version: u32,
    control_mask: u32,
    state_mask: u32,
}

fn eco_qos_state() -> PowerThrottlingState {
    PowerThrottlingState {
        version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        state_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    }
}

static SET_PROCESS_INFORMATION: OnceLock<Option<SetProcessInformation>> = OnceLock::new();

fn set_process_information() -> Option<SetProcessInformation> {
    *SET_PROCESS_INFORMATION.get_or_init(|| unsafe {
        let kernel_name = wide("kernel32.dll");
        let kernel = GetModuleHandleW(kernel_name.as_ptr());
        if kernel == 0 {
            return None;
        }
        let proc = GetProcAddress(kernel as HINSTANCE, b"SetProcessInformation\0".as_ptr());
        if proc.is_null() {
            None
        } else {
            Some(std::mem::transmute(proc))
        }
    })
}

/// Opt this background tray utility into EcoQoS (Windows' process efficiency mode).
/// Older Windows versions that do not expose this API are left unchanged.
pub(super) fn enable_eco_qos() -> bool {
    let Some(set_process_information) = set_process_information() else {
        return false;
    };
    let state = eco_qos_state();
    unsafe {
        set_process_information(
            GetCurrentProcess(),
            PROCESS_POWER_THROTTLING,
            &state,
            size_of::<PowerThrottlingState>() as u32,
        ) != 0
    }
}

struct Api {
    get_cpu_sets: GetCpuSets,
    set_process_cpu_sets: SetProcessCpuSets,
    set_thread_cpu_sets: SetThreadCpuSets,
    set_priority: SetPriority,
    get_priority: GetPriority,
}

static API: OnceLock<Option<Api>> = OnceLock::new();

fn api() -> Option<&'static Api> {
    API.get_or_init(|| unsafe {
        let kernel_name = wide("kernel32.dll");
        let kernel = GetModuleHandleW(kernel_name.as_ptr());
        if kernel == 0 {
            return None;
        }
        let get = |name: &'static [u8]| GetProcAddress(kernel as HINSTANCE, name.as_ptr());
        let (query, process, thread, set_priority, get_priority) = (
            get(b"GetSystemCpuSetInformation\0"),
            get(b"SetProcessDefaultCpuSets\0"),
            get(b"SetThreadSelectedCpuSets\0"),
            get(b"SetPriorityClass\0"),
            get(b"GetPriorityClass\0"),
        );
        if query.is_null()
            || process.is_null()
            || thread.is_null()
            || set_priority.is_null()
            || get_priority.is_null()
        {
            return None;
        }
        Some(Api {
            get_cpu_sets: std::mem::transmute(query),
            set_process_cpu_sets: std::mem::transmute(process),
            set_thread_cpu_sets: std::mem::transmute(thread),
            set_priority: std::mem::transmute(set_priority),
            get_priority: std::mem::transmute(get_priority),
        })
    })
    .as_ref()
}

fn parse_cpu_sets(bytes: &[u8]) -> Option<Vec<CpuSet>> {
    let mut sets = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let end = offset.checked_add(8)?;
        if end > bytes.len() {
            return None;
        }
        let size = u32::from_ne_bytes(bytes[offset..offset + 4].try_into().ok()?) as usize;
        let kind = u32::from_ne_bytes(bytes[offset + 4..end].try_into().ok()?);
        if size < 8 || offset.checked_add(size)? > bytes.len() {
            return None;
        }
        if kind == CPU_SET_INFORMATION {
            if size < size_of::<CpuSetInfo>() {
                return None;
            }
            let info = unsafe {
                std::ptr::read_unaligned(bytes.as_ptr().add(offset).cast::<CpuSetInfo>())
            };
            sets.push(CpuSet {
                id: info.id,
                group: info.group,
                logical_processor_index: info.logical_processor_index,
                efficiency_class: info.efficiency_class,
            });
        }
        offset += size;
    }
    Some(sets)
}

fn efficiency_core_ids(sets: &[CpuSet]) -> Option<(u8, Vec<u32>)> {
    // Higher EfficiencyClass means faster but less power-efficient cores.
    let lowest_class = sets.iter().map(|set| set.efficiency_class).min()?;
    if !sets.iter().any(|set| set.efficiency_class > lowest_class) {
        return None;
    }
    Some((
        lowest_class,
        sets.iter()
            .filter(|set| set.efficiency_class == lowest_class)
            .map(|set| set.id)
            .collect(),
    ))
}

fn system_cpu_sets(api: &Api) -> Option<Vec<CpuSet>> {
    for _ in 0..3 {
        let mut required = 0u32;
        unsafe {
            (api.get_cpu_sets)(std::ptr::null_mut(), 0, &mut required, 0, 0);
        }
        if required == 0 || required > 16 * 1024 * 1024 {
            return None;
        }
        let words = (required as usize).div_ceil(size_of::<u64>());
        let mut buffer = vec![0u64; words];
        let mut returned = 0u32;
        let ok = unsafe {
            (api.get_cpu_sets)(
                buffer.as_mut_ptr().cast(),
                (words * size_of::<u64>()) as u32,
                &mut returned,
                0,
                0,
            )
        };
        if ok != 0 {
            if returned as usize > words * size_of::<u64>() {
                continue;
            }
            let bytes = unsafe {
                std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), returned as usize)
            };
            return parse_cpu_sets(bytes);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Applied {
    pub efficiency_class: u8,
    pub logical_processors: usize,
}

pub(super) fn apply() -> Option<Applied> {
    let api = api()?;
    let (class, ids) = efficiency_core_ids(&system_cpu_sets(api)?)?;
    let process = unsafe { GetCurrentProcess() };
    let priority = unsafe { (api.get_priority)(process) };
    if priority == 0
        || unsafe { (api.set_process_cpu_sets)(process, ids.as_ptr(), ids.len() as u32) } == 0
    {
        return None;
    }
    if unsafe { (api.set_thread_cpu_sets)(CURRENT_THREAD, ids.as_ptr(), ids.len() as u32) } == 0 {
        unsafe {
            (api.set_process_cpu_sets)(process, std::ptr::null(), 0);
        }
        return None;
    }
    if unsafe { (api.set_priority)(process, IDLE_PRIORITY_CLASS) } == 0 {
        unsafe {
            (api.set_thread_cpu_sets)(CURRENT_THREAD, std::ptr::null(), 0);
            (api.set_process_cpu_sets)(process, std::ptr::null(), 0);
        }
        return None;
    }
    Some(Applied {
        efficiency_class: class,
        logical_processors: ids.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(id: u32, group: u16, logical_processor_index: u8, efficiency_class: u8) -> CpuSet {
        CpuSet {
            id,
            group,
            logical_processor_index,
            efficiency_class,
        }
    }

    #[test]
    fn cpu_set_information_abi_is_32_bytes() {
        assert_eq!(size_of::<CpuSetInfo>(), 32);
    }

    #[test]
    fn eco_qos_enables_only_execution_speed_throttling() {
        assert_eq!(size_of::<PowerThrottlingState>(), 12);
        assert_eq!(
            eco_qos_state(),
            PowerThrottlingState {
                version: 1,
                control_mask: 1,
                state_mask: 1,
            }
        );
    }

    #[test]
    fn selects_lowest_efficiency_class_across_groups() {
        let sets = [
            set(10, 0, 0, 1),
            set(11, 0, 1, 1),
            set(20, 0, 2, 2),
            set(30, 1, 0, 2),
        ];
        assert_eq!(efficiency_core_ids(&sets), Some((1, vec![10, 11])));
    }

    #[test]
    fn leaves_homogeneous_and_empty_topologies_unchanged() {
        assert_eq!(efficiency_core_ids(&[]), None);
        assert_eq!(
            efficiency_core_ids(&[set(1, 0, 0, 0), set(2, 0, 1, 0)]),
            None
        );
    }

    #[test]
    fn parses_cpu_set_records_and_skips_unknown_records() {
        let records = [
            CpuSetInfo {
                size: 32,
                kind: 0,
                id: 7,
                group: 1,
                logical_processor_index: 3,
                efficiency_class: 0,
                ..Default::default()
            },
            CpuSetInfo {
                size: 32,
                kind: 9,
                id: 99,
                ..Default::default()
            },
        ];
        let mut bytes = Vec::new();
        for record in records {
            let raw = unsafe {
                std::slice::from_raw_parts((&record as *const CpuSetInfo).cast::<u8>(), 32)
            };
            bytes.extend_from_slice(raw);
        }
        assert_eq!(parse_cpu_sets(&bytes), Some(vec![set(7, 1, 3, 0)]));
    }

    #[test]
    fn rejects_malformed_records() {
        assert_eq!(parse_cpu_sets(&[0; 8]), None);
        assert_eq!(parse_cpu_sets(&[0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0]), None);
    }
}
