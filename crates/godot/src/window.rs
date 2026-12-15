//! A test flight's window kept out of the way of whoever is at the Mac. Godot makes itself the front application as it
//! starts (its own `activateIgnoringOtherApps:`, whatever it was launched with: `open -g` too), so a test's window came
//! up over what was being typed in, many times an hour. A test (`--test=` among the arguments) hides the application
//! instead (NSApplication's `hide:`): macOS gives the front back to the application that had it, and the window is
//! seen again only by switching to Godot. A hidden window isn't drawn by macOS, so main.gd also tells Godot of an
//! output besides the window (see its _ready()): the flight is drawn and timed all the same.

use godot::prelude::*;

/// Whether this run is a test flight to hide (main.gd's `--test=<script>`, without `--show`: a test to be watched)
pub fn is_test() -> bool {
    std::env::args().any(|a| a.starts_with("--test=")) && !std::env::args().any(|a| a == "--show")
}

/// The application hidden (macOS; nothing elsewhere). On Godot's main thread only.
pub fn hide_app() {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_char, c_void};
        #[link(name = "objc")]
        unsafe extern "C" {
            fn objc_getClass(name: *const c_char) -> *mut c_void;
            fn sel_registerName(name: *const c_char) -> *mut c_void;
            fn objc_msgSend();
        }
        // SAFETY: the Objective-C runtime's own calls, on the main thread (AppKit's): [NSApplication
        // sharedApplication] and [app hide:nil], each sent through objc_msgSend cast to the message's own signature
        // (as the runtime asks); AppKit is loaded (Godot made the application before any extension's stage)
        unsafe {
            let class = objc_getClass(c"NSApplication".as_ptr());
            if class.is_null() {
                return;
            }
            let shared: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            let app = shared(class, sel_registerName(c"sharedApplication".as_ptr()));
            if app.is_null() {
                return;
            }
            let hide: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            hide(app, sel_registerName(c"hide:".as_ptr()), std::ptr::null_mut());
        }
    }
}

/// The application never made the front one (macOS; nothing elsewhere): NSApplication's `activateIgnoringOtherApps:`
/// and `activate` made to do nothing, before Godot calls them as it starts. Hidden after (hide_app()), a test's window
/// was still the front one for some 0.3 s, long enough to take the user's typing and the focus from their windows: a
/// space typed then was the test's click, the map deselected with its default config, auto scale off, a test drone
/// that never shrank (four times in three batteries, 14 and 15 December 2026). A test's runs only (is_test()), at the
/// extension's first stage, on Godot's main thread.
pub fn keep_in_back() {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_char, c_void};
        #[link(name = "objc")]
        unsafe extern "C" {
            fn objc_getClass(name: *const c_char) -> *mut c_void;
            fn sel_registerName(name: *const c_char) -> *mut c_void;
            fn class_getInstanceMethod(class: *mut c_void, selector: *mut c_void) -> *mut c_void;
            fn method_setImplementation(method: *mut c_void, imp: *mut c_void) -> *mut c_void;
        }
        extern "C" fn stay(_this: *mut c_void, _cmd: *mut c_void, _others: u8) {}
        extern "C" fn stay_put(_this: *mut c_void, _cmd: *mut c_void) {}
        // SAFETY: the Objective-C runtime's own calls: an instance method's implementation swapped for a function of
        // its own signature (self, _cmd and its one BOOL, or none), which does nothing; a method the class hasn't
        // (activate before macOS 14) is left alone
        unsafe {
            let class = objc_getClass(c"NSApplication".as_ptr());
            if class.is_null() {
                return;
            }
            let swaps: [(&std::ffi::CStr, *mut c_void); 2] =
                [(c"activateIgnoringOtherApps:", stay as *mut c_void), (c"activate", stay_put as *mut c_void)];
            for (name, imp) in swaps {
                let method = class_getInstanceMethod(class, sel_registerName(name.as_ptr()));
                if !method.is_null() {
                    method_setImplementation(method, imp);
                }
            }
        }
    }
}

/// For main.gd: `ErWindow.hide_app()`
#[derive(GodotClass)]
#[class(base = Object, no_init)]
pub struct ErWindow {}

#[godot_api]
impl ErWindow {
    /// The application hidden, its window with it (a test flight's: see the module)
    #[func]
    fn hide_app() {
        hide_app();
    }
}
