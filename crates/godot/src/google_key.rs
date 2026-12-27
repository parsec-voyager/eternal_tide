//! The player's own key for Google's 3D tiles (ErGoogleKey): where it's found, tried and kept. It stays on the player's
//! device: a file of the app's own that only they can read, sent to Google alone, never printed, and never given to a
//! script whole (its last four characters tell one from another).

use eternal_return_earth::{google, session};
use godot::classes::ProjectSettings;
use godot::prelude::*;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Where the game keeps the key it was given (tools/quest_earth.sh puts the daily headset app's there)
const KEPT: &str = "user://google_maps_key";
/// With a stand-in for Google (google::stand_in(), a test's): never the player's own, which a test would write over
const KEPT_IN_TEST: &str = "user://google_maps_key_test";

/// Where Google's sessions of the last day are counted (session.rs), and a test's
const STARTS: &str = "user://google_starts";
const STARTS_IN_TEST: &str = "user://google_starts_test";

fn path_of(own: &str, in_test: &str) -> PathBuf {
    let path = if google::stood_in() { in_test } else { own };
    ProjectSettings::singleton().globalize_path(path).to_string().into()
}

fn kept_path() -> PathBuf {
    path_of(KEPT, KEPT_IN_TEST)
}

/// The key, and where it's from: the environment's GOOGLE_MAPS_API_KEY, else the one given to the game, else the file in
/// the user's configuration, ~/.config/eternal_return/google_maps_key
fn find() -> Option<(String, &'static str)> {
    let read = |path: PathBuf| std::fs::read_to_string(path).ok().and_then(|text| google::key_in(&text));
    if google::stood_in() {
        return read(kept_path()).map(|key| (key, "kept"));
    }
    let configured = || Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/eternal_return/google_maps_key"));
    if let Some(text) = std::env::var("GOOGLE_MAPS_API_KEY").ok().filter(|text| !text.is_empty()) {
        // (the one said to be used, or none: whoever puts "none" there doesn't mean the file's)
        return google::key_in(&text).map(|key| (key, "environment"));
    }
    read(kept_path()).map(|key| (key, "kept")).or_else(|| configured().and_then(read).map(|key| (key, "configured")))
}

/// Whether this run may ask Google for its tiles: a test (--test=) only when it's told to fly them, by --tiles=google, or
/// where a stand-in answers for Google. Each run of one is a session its owner pays for, and one started on a map of
/// Google's without --tiles= asked for one unseen (the code review of 24 December 2026)
pub(crate) fn allowed(arguments: &[String]) -> bool {
    let test = arguments.iter().any(|a| a.starts_with("--test="));
    !test || arguments.iter().any(|a| a == "--tiles=google") || google::stood_in()
}

/// The key Google's tiles are asked for with, where they may be (allowed())
pub(crate) fn key(arguments: &[String]) -> Option<String> {
    if !allowed(arguments) {
        return None;
    }
    find().map(|(key, _)| key)
}

/// The key written to a file only its owner reads, whole or not at all
fn keep(key: &str) -> std::io::Result<()> {
    use std::io::Write;
    let path = kept_path();
    let part = path.with_extension("part");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    // (one left by a write cut short has the rights it had)
    let _ = std::fs::remove_file(&part);
    let mut file = options.open(&part)?;
    file.write_all(key.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(part, path)
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ErGoogleKey {
    /// The key being tried, and Google's answer to come
    asking: Option<(String, Receiver<&'static str>)>,
}

#[godot_api]
impl ErGoogleKey {
    /// Where there's a key: "kept" (given to the game), "configured" (the user's own file), "environment", or "" for none
    #[func]
    fn place() -> GString {
        GString::from(find().map_or("", |(_, place)| place))
    }

    /// The key's last four characters
    #[func]
    fn ending() -> GString {
        GString::from(find().map(|(key, _)| key[key.len() - 4..].to_string()).unwrap_or_default().as_str())
    }

    /// Whether there's a key in a text (google::key_in())
    #[func]
    fn is_in(text: GString) -> bool {
        google::key_in(&text.to_string()).is_some()
    }

    /// The key in a text tried with Google, by a question that costs nothing (google::check()). Whether there was one
    #[func]
    fn ask(&mut self, text: GString) -> bool {
        self.asking = google::key_in(&text.to_string()).map(|key| (key.clone(), google::check(key)));
        self.asking.is_some()
    }

    /// What Google said: "" while it hasn't, "good", and then the key is kept, or why not: google::refusal()'s words,
    /// "offline", or "unkept" where it couldn't be written. A key whose quota is used up is a good one.
    #[func]
    fn answer(&mut self) -> GString {
        let Some((key, answer)) = &self.asking else { return GString::new() };
        let said = match answer.try_recv() {
            Err(TryRecvError::Empty) => return GString::new(),
            Err(TryRecvError::Disconnected) => "offline",
            Ok("" | "quota") => keep(key).map_or("unkept", |()| "good"),
            Ok(refusal) => refusal,
        };
        self.asking = None;
        GString::from(said)
    }

    /// The key given to the game deleted. Whether there's none left (one of the user's own file or environment stays)
    #[func]
    fn forget() -> bool {
        let _ = std::fs::remove_file(kept_path());
        find().is_none()
    }

    /// Google's sessions, which it bills, held to so many in 24 hours from now on, and counted in a file of the app's own
    #[func]
    fn hold_starts(most: i64) {
        session::at_most(Some(most.max(0) as usize));
        session::keep_in(&path_of(STARTS, STARTS_IN_TEST));
    }

    /// How many were started since the app was opened, and in the last 24 hours, and how long (s) till there may be another
    /// (0: now)
    #[func]
    fn starts() -> PackedInt64Array {
        let starts = session::starts();
        PackedInt64Array::from([starts.run as i64, starts.day as i64, starts.wait as i64].as_slice())
    }

    /// A test's: Google's tiles and the question about a key asked of a server on this machine (google::stand_in())
    #[func]
    fn stand_in(root: GString) -> bool {
        let stood_in = google::stand_in(&root.to_string());
        if stood_in {
            session::keep_in(&path_of(STARTS, STARTS_IN_TEST));
        }
        stood_in
    }
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn a_test_asks_google_only_when_told_to() {
        let run = |arguments: &[&str]| allowed(&arguments.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert!(run(&["--map=res://maps/google_earth.earth.json"]));
        assert!(!run(&["--map=res://maps/google_earth.earth.json", "--test=res://tests/shape_views.gd"]));
        assert!(run(&["--test=res://tests/earth_view.gd", "--tiles=google"]));
    }
}
