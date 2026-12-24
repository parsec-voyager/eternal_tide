//! The threads nobody else waits for, waited for as Godot closes.
//!
//! Godot takes an extension's library out of memory as it quits (GDExtensionLibraryLoader::close_library()), and a
//! thread still at work in it then has no code left to run: "Fatal signal 11 (SIGSEGV), code 1 (SEGV_MAPERR) ... (er map
//! let go)" in the headset, 24 December 2026, a second after a test had quit on the smooth Darb torus. There every quit
//! risks it, and on Windows; Linux and the Mac keep a library whose thread-locals are still to be let go, unless it's a
//! debug build. tools/quit_check.sh has Linux let go of it too.
//!
//! So no JoinHandle is dropped: a thread is joined by what started it (Workers, a fractal's Builder, a planet's
//! workers, the copies' Picker), or handed to let_go() here, and ends by itself, its channel or its queue closed as its
//! map's node goes.

use std::ffi::c_void;
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The longest a quit waits (s). A smooth map's numbers take a second in the headset (Map::give_floats()), a build half
/// of one; only the Earth's requests take longer (loader.rs's TIMEOUT), on a bad line.
const LONGEST: Duration = Duration::from_secs(3);

/// A thread left to end by itself, whatever it gives back
trait Ending: Send {
    fn is_over(&self) -> bool;
    fn wait(self: Box<Self>);
}

impl<T: Send> Ending for JoinHandle<T> {
    fn is_over(&self) -> bool {
        self.is_finished()
    }

    fn wait(self: Box<Self>) {
        let _ = self.join();
    }
}

static LEFT: Mutex<Vec<Box<dyn Ending>>> = Mutex::new(Vec::new());

fn left() -> std::sync::MutexGuard<'static, Vec<Box<dyn Ending>>> {
    LEFT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A thread nobody here waits for any more: it ends by itself, and Godot's end waits for it (wait_for_all())
pub(crate) fn let_go<T: Send + 'static>(thread: JoinHandle<T>) {
    let mut left = left();
    left.push(Box::new(thread));
    // (the ones over since the last: a flight through many maps leaves some with each)
    let (over, on): (Vec<_>, Vec<_>) = std::mem::take(&mut *left).into_iter().partition(|thread| thread.is_over());
    *left = on;
    over.into_iter().for_each(Ending::wait);
}

/// Every thread let go waited for, and those they let go of meanwhile, before Godot takes the library away: LONGEST at
/// the most, and with some still going then the library stays in memory till the process is over (stay_loaded())
pub(crate) fn wait_for_all() {
    crate::reloaded::read_ahead("");
    if !wait_until(Instant::now() + LONGEST) {
        stay_loaded();
    }
}

/// Whether all of them ended by then
fn wait_until(then: Instant) -> bool {
    loop {
        let theirs = [eternal_return_engine::threads::take_left(), eternal_return_earth::threads::take_left()];
        theirs.into_iter().flatten().for_each(let_go);
        let Some(thread) = left().pop() else { return true };
        while !thread.is_over() {
            if Instant::now() > then {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        thread.wait();
    }
}

/// The library opened once more, for good: Godot's closing it leaves it where it is
#[cfg(unix)]
fn stay_loaded() {
    // SAFETY: asks the loader for the path of the library this function is in, and for that library, loaded already, again
    unsafe {
        let mut info: libc::Dl_info = std::mem::zeroed();
        if libc::dladdr(stay_loaded as *const c_void, &mut info) != 0 && !info.dli_fname.is_null() {
            libc::dlopen(info.dli_fname, libc::RTLD_NOW | libc::RTLD_NOLOAD);
        }
    }
}

#[cfg(windows)]
fn stay_loaded() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    }
    /// GET_MODULE_HANDLE_EX_FLAG_PIN, and the module told by an address in it (_FROM_ADDRESS)
    const PINNED_BY_ADDRESS: u32 = 1 | 4;
    let mut module = std::ptr::null_mut();
    // SAFETY: names the module by a function of its own, and writes its handle to a local
    unsafe { GetModuleHandleExW(PINNED_BY_ADDRESS, stay_loaded as *const c_void, &mut module) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// (one test: the list is the whole program's)
    #[test]
    fn a_quit_waits_for_the_threads_let_go() {
        static ENDED: AtomicU32 = AtomicU32::new(0);
        let work = |ms: u64| {
            std::thread::sleep(Duration::from_millis(ms));
            ENDED.fetch_add(1, Ordering::SeqCst);
        };
        // One that lets go of another as it ends, as a map's end does of its chart's
        let_go(std::thread::spawn(move || {
            work(50);
            let_go(std::thread::spawn(move || work(50)));
        }));
        let_go(std::thread::spawn(move || {
            work(10);
            "whatever it gives back"
        }));
        assert!(wait_until(Instant::now() + Duration::from_secs(60)));
        assert_eq!(ENDED.load(Ordering::SeqCst), 3);
        assert!(left().is_empty());
        // One that won't end isn't waited for past the time given
        let (end, ended) = std::sync::mpsc::channel::<()>();
        let_go(std::thread::spawn(move || ended.recv()));
        assert!(!wait_until(Instant::now() + Duration::from_millis(20)));
        drop(end);
        // (nor does letting go of one wait for any)
        let began = Instant::now();
        let_go(std::thread::spawn(move || work(500)));
        assert!(began.elapsed() < Duration::from_millis(400));
        assert!(wait_until(Instant::now() + Duration::from_secs(60)));
    }
}
