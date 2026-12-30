#![expect(unsafe_code, reason = "only the system knows and sets how the process runs")]

use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::Foundation::{FILETIME, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW,
};
use windows_sys::Win32::System::Memory::{PrefetchVirtualMemory, WIN32_MEMORY_RANGE_ENTRY};
use windows_sys::Win32::System::ProcessStatus::{K32GetModuleInformation, K32GetProcessMemoryInfo, MODULEINFO, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
    SetThreadPriority, SetThreadStackGuarantee, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
};

use crate::exchange::{Fault, Speed, Standing, Urgency, Vitals};

type TimesOf = unsafe extern "system" fn(HANDLE, *mut FILETIME, *mut FILETIME, *mut FILETIME, *mut FILETIME) -> i32;

const TICKS_PER_MICRO: u64 = 10;

fn spent(times: TimesOf, handle: HANDLE) -> Option<Duration> {
    let nothing = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let [mut created, mut ended, mut kernel, mut user] = [nothing; 4];
    // SAFETY: the handle is the pseudo handle of this process or thread and the four pointers are to live locals.
    let told = unsafe { times(handle, &mut created, &mut ended, &mut kernel, &mut user) };
    let ticks = |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    (told != 0).then(|| Duration::from_micros((ticks(kernel) + ticks(user)) / TICKS_PER_MICRO))
}

pub fn vitals() -> Option<Vitals> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut memory = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
    // SAFETY: the pseudo handles need no closing, and `memory` is as large as the size that goes with it.
    let (process, thread, told) = unsafe {
        let process = GetCurrentProcess();
        (process, GetCurrentThread(), K32GetProcessMemoryInfo(process, &mut memory, size))
    };
    (told != 0).then_some(())?;
    Some(Vitals {
        thread: spent(GetThreadTimes, thread)?,
        process: spent(GetProcessTimes, process)?,
        page_faults: memory.PageFaultCount,
        resident: memory.WorkingSetSize as u64,
    })
}

pub fn private_memory() -> Option<u64> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let mut memory = PROCESS_MEMORY_COUNTERS_EX2 { cb: size, ..Default::default() };
    // SAFETY: the pseudo handle needs no closing, and `memory` starts with the basic counters and is as large as the size told.
    let told = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut memory).cast(), size) };
    (told != 0).then_some(memory.PrivateWorkingSetSize as u64)
}

pub fn read_program() -> usize {
    let mut module = MODULEINFO::default();
    // SAFETY: the executable stays mapped while the process lives, and the range asked for is the one the system tells.
    let done = unsafe {
        let process = GetCurrentProcess();
        if K32GetModuleInformation(process, GetModuleHandleW(std::ptr::null()), &mut module, size_of::<MODULEINFO>() as u32) == 0 {
            return 0;
        }
        let range = WIN32_MEMORY_RANGE_ENTRY { VirtualAddress: module.lpBaseOfDll, NumberOfBytes: module.SizeOfImage as usize };
        PrefetchVirtualMemory(process, 1, &range, 0)
    };
    if done == 0 { 0 } else { module.SizeOfImage as usize }
}

pub fn stand(standing: Standing) {
    let priority = match standing.urgency {
        Urgency::Usual => THREAD_PRIORITY_NORMAL,
        Urgency::Raised => THREAD_PRIORITY_ABOVE_NORMAL,
    };
    let throttling = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: match standing.speed {
            Speed::SystemDecides => 0,
            Speed::Full => PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        },
        StateMask: 0,
    };
    // SAFETY: the pseudo handles need no closing, and `throttling` lives through the call that is told its size.
    let (raised, freed) = unsafe {
        let size = size_of_val(&throttling) as u32;
        (
            SetThreadPriority(GetCurrentThread(), priority),
            SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const throttling).cast(), size),
        )
    };
    if raised == 0 || freed == 0 {
        log::debug!("the system does not take {standing:?}");
    }
}

static TELL_FAULT: OnceLock<fn(&Fault)> = OnceLock::new();
const ROOM_TO_TELL: u32 = 128 * 1024;
const LONGEST_PATH: usize = 1024;
const UNKNOWN: &str = "an unknown module";

fn module_at(address: usize) -> Option<(String, usize)> {
    let mut module = std::ptr::null_mut();
    let mut path = [0u16; LONGEST_PATH];
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: with these flags the address is only looked up and never read, and `path` is as long as the size that goes with it.
    let length = unsafe {
        if GetModuleHandleExW(flags, address as *const u16, &mut module) == 0 {
            return None;
        }
        GetModuleFileNameW(module, path.as_mut_ptr(), LONGEST_PATH as u32) as usize
    };
    let path = String::from_utf16_lossy(&path[..length.min(LONGEST_PATH)]);
    let name = path.rsplit(['\\', '/']).next().filter(|name| !name.is_empty())?;
    Some((name.to_string(), address.wrapping_sub(module as usize)))
}

unsafe extern "system" fn on_fault(pointers: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the system gives a pointer that is valid while the filter runs, or null, which `as_ref` turns into nothing.
    let record = unsafe { pointers.as_ref().and_then(|pointers| pointers.ExceptionRecord.as_ref()) };
    if let (Some(record), Some(tell)) = (record, TELL_FAULT.get()) {
        let address = record.ExceptionAddress as usize;
        let (module, offset) = module_at(address).unwrap_or_else(|| (UNKNOWN.to_string(), address));
        tell(&Fault { code: record.ExceptionCode as u32, module, offset });
    }
    EXCEPTION_CONTINUE_SEARCH
}

pub fn watch_faults(tell: fn(&Fault)) {
    if TELL_FAULT.set(tell).is_ok() {
        let mut room = ROOM_TO_TELL;
        // SAFETY: the filter is a function of this program, which stays loaded while the process lives, and `room` is a live local.
        unsafe {
            SetThreadStackGuarantee(&mut room);
            SetUnhandledExceptionFilter(Some(on_fault));
        }
    }
}
