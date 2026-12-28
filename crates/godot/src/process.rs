//! What the whole process holds, for the flight log: Godot's own count (main.gd's `mem_mb`, its static memory) never
//! sees the engine's heap. The headset's soak of 20 December 2026 passed with Godot's memory at 101 MB from start to
//! end while the process's lowest went from 1.27 to 1.52 GB and its swings reached 2.06 GB (read by `ps` beside it),
//! and the Mac's replays held 0.9 to 1.1 GB of the engine's own allocations (malloc_history).

use godot::prelude::*;
use std::fs::{File, TryLockError};
use std::time::{Duration, Instant};

/// The process's memory, MB: on macOS its physical footprint (what Activity Monitor's Memory column and vmmap's
/// footprint say: resident, compressed and swapped, its own only), on the headset (and Linux) its resident set and
/// swap; None where it can't be read
pub fn memory_mb() -> Option<f64> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_int, c_void};
        unsafe extern "C" {
            fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
        }
        // rusage_info_v0 (flavor 0): a 16-byte uuid, then u64s: user time, system time, package idle wakeups,
        // interrupt wakeups, page-ins, wired size, resident size, physical footprint, start and exit times (96 bytes;
        // the buffer is larger than it)
        let mut info = [0u64; 16];
        // SAFETY: libproc's call (in libSystem), writing the v0 record (96 bytes) into a buffer of 128 of its own
        let ok = unsafe { proc_pid_rusage(std::process::id() as c_int, 0, info.as_mut_ptr().cast()) };
        (ok == 0).then(|| info[9] as f64 / 1048576.0)
    }
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let kb = |key: &str| {
            status
                .lines()
                .find_map(|line| line.strip_prefix(key))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        };
        Some((kb("VmRSS:")? + kb("VmSwap:").unwrap_or(0.0)) / 1024.0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "android", target_os = "linux")))]
    {
        None
    }
}

/// For main.gd: `ErProcess.memory_mb()`
#[derive(GodotClass)]
#[class(base = Object, no_init)]
pub struct ErProcess {}

#[godot_api]
impl ErProcess {
    /// memory_mb(), -1 where it can't be read
    #[func]
    fn memory_mb() -> f64 {
        memory_mb().unwrap_or(-1.0)
    }
}

/// What the game keeps from its other copies on this machine while it reads and writes it (for ui.gd's settings), till
/// this is let go: a file locked, which has nothing in it and stays there. The lock ends with the game that has it,
/// however that ends, so none is ever left locked. (Where the folder or the system lets no file be locked, it's kept from
/// none.)
#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct ErHeld {
    _lock: Option<File>,
}

#[godot_api]
impl ErHeld {
    /// Kept by the file at `path`, waited for while another copy has it, `longest` s at most; null where it still has it
    /// then
    #[func]
    fn by(path: GString, longest: f64) -> Option<Gd<ErHeld>> {
        held(path.to_string().as_ref(), longest).map(|_lock| Gd::from_object(ErHeld { _lock }))
    }
}

/// The file at a path locked, or none where none can be; None where another still has it after `longest` s
fn held(path: &std::path::Path, longest: f64) -> Option<Option<File>> {
    let Ok(lock) = File::options().create(true).truncate(false).write(true).open(path) else { return Some(None) };
    let began = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Some(Some(lock)),
            Err(TryLockError::Error(_)) => return Some(None),
            Err(TryLockError::WouldBlock) if began.elapsed().as_secs_f64() < longest => {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}
