//! How much memory the game uses.

const MB: u64 = 1024 * 1024;

/// The game's memory and the computer's, in MB. None where it can't be read.
#[cfg(windows)]
pub fn used_and_total_mb() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: both structs are plain numbers, zero is valid for each, and their size is passed on.
    unsafe {
        let mut process: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        process.cb = size;
        let mut computer: MEMORYSTATUSEX = std::mem::zeroed();
        computer.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (K32GetProcessMemoryInfo(GetCurrentProcess(), &mut process, size) != 0
            && GlobalMemoryStatusEx(&mut computer) != 0)
            .then(|| {
                (
                    process.WorkingSetSize as u64 / MB,
                    computer.ullTotalPhys / MB,
                )
            })
    }
}

#[cfg(not(windows))]
pub fn used_and_total_mb() -> Option<(u64, u64)> {
    let _ = MB;
    None
}
