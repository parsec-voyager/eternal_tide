//! Whether this computer has a headset's program: what the start menu's Fly in VR is shown by (menu.gd). Asked of the
//! system's own settings, where OpenXR's loader looks for the runtime it would start (SteamVR, Meta's, Windows Mixed
//! Reality's, Monado). Nothing is started or loaded to find out, so a start on the screen neither waits for a
//! headset's program nor wakes it.

use godot::prelude::*;
use std::path::PathBuf;

/// The files that say which runtime is the active one, the loader's own order, the first that's there the one it takes
/// (its manifest_file.cpp, `FindXDGConfigFile`), by the environment and the home folder
#[cfg(any(target_os = "linux", test))]
fn linux_files(var: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let set = |name: &str| var(name).filter(|value| !value.is_empty());
    let mut folders = Vec::new();
    folders.extend(set("XDG_CONFIG_HOME").or_else(|| set("HOME").map(|home| format!("{home}/.config"))));
    folders.extend(set("XDG_CONFIG_DIRS").unwrap_or("/etc/xdg".into()).split(':').map(String::from));
    folders.push("/etc".into());
    let mut files = Vec::new();
    for folder in folders {
        for file in [format!("active_runtime.{}.json", std::env::consts::ARCH), "active_runtime.json".into()] {
            files.push(PathBuf::from(&folder).join("openxr/1").join(file));
        }
    }
    files
}

/// Windows' active runtime's file, as its installer or its settings have written it down for everyone on the computer
#[cfg(target_os = "windows")]
fn windows_file() -> Option<PathBuf> {
    use std::ffi::{OsStr, OsString, c_void};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            bytes: *mut u32,
        ) -> i32;
    }
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 2;
    let wide = |text: &str| OsStr::new(text).encode_wide().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (wide(r"SOFTWARE\Khronos\OpenXR\1"), wide("ActiveRuntime"));
    let mut text = [0u16; 1024];
    let mut bytes = size_of_val(&text) as u32;
    // SAFETY: the system's call, given two texts that end in a 0 and a buffer with its own size in bytes; it writes no
    // more than that, a 0 at the end, and says how much
    let failed = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    let letters = (bytes as usize / 2).saturating_sub(1);
    (failed == 0 && letters > 0).then(|| PathBuf::from(OsString::from_wide(&text[..letters])))
}

/// Whether a headset's program is set up on this computer (never on a Mac, which has none)
pub fn runtime_there() -> bool {
    // (one named for this run alone, as a test's: the loader takes no other then)
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    if let Some(named) = std::env::var_os("XR_RUNTIME_JSON").filter(|named| !named.is_empty()) {
        return PathBuf::from(named).is_file();
    }
    #[cfg(target_os = "windows")]
    return windows_file().is_some_and(|file| file.is_file());
    #[cfg(target_os = "linux")]
    return linux_files(|name| std::env::var(name).ok()).iter().any(|file| file.is_file());
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    false
}

/// For menu.gd: `ErVr.runtime_there()`
#[derive(GodotClass)]
#[class(base = Object, no_init)]
pub struct ErVr {}

#[godot_api]
impl ErVr {
    /// Whether a headset's program is set up on this computer (see the module)
    #[func]
    fn runtime_there() -> bool {
        runtime_there()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(set: &[(&str, &str)]) -> Vec<String> {
        let var = |name: &str| set.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string());
        linux_files(var).iter().map(|file| file.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn the_loaders_own_order() {
        let arch = std::env::consts::ARCH;
        let plain = files(&[("HOME", "/home/me")]);
        assert_eq!(plain[0], format!("/home/me/.config/openxr/1/active_runtime.{arch}.json"));
        assert_eq!(plain[1], "/home/me/.config/openxr/1/active_runtime.json");
        assert_eq!(plain[3], "/etc/xdg/openxr/1/active_runtime.json");
        assert_eq!(plain[5], "/etc/openxr/1/active_runtime.json");
        let moved = files(&[("HOME", "/home/me"), ("XDG_CONFIG_HOME", "/conf"), ("XDG_CONFIG_DIRS", "/a:/b")]);
        assert_eq!(moved[1], "/conf/openxr/1/active_runtime.json");
        assert_eq!([&moved[3], &moved[5]], ["/a/openxr/1/active_runtime.json", "/b/openxr/1/active_runtime.json"]);
        assert_eq!(moved.len(), 8);
        // (nothing said of a home: the system's own alone)
        assert_eq!(files(&[("HOME", "")]).len(), 4);
    }
}
