//! Google's side of its Photorealistic 3D Tiles: where they're asked for, the key they're asked for with (the player's own:
//! whoever flies them has an account of theirs with Google), and why it says no.
//!
//! The one request Google bills is the root's, which starts a session: nothing here makes it. A key is tried with a
//! question that starts none (check()): a tile that isn't there. Google looks at the key before it looks for the tile, so
//! its answer says what's wrong with the key, or that there's no such tile, and then the key is good.

use crate::threads;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const ROOT: &str = "https://tile.googleapis.com/v1/3dtiles/root.json";
/// What the free question asks for, beside the root
const NO_TILE: &str = "datasets/none/files/none.glb";
/// How long the question waits for an answer (s)
const TIMEOUT: u64 = 15;
/// A key's length: Google's are 39 characters today; what's far off that isn't one
const LENGTHS: std::ops::RangeInclusive<usize> = 30..=128;

/// A server on this machine in Google's place, for tests (stand_in())
static STAND_IN: Mutex<Option<String>> = Mutex::new(None);

/// Google's tiles asked of a server on this machine from now on, by its root's URL: a test's. Not of any other machine's: the
/// key goes with every request. Whether it was one.
pub fn stand_in(root: &str) -> bool {
    let port = root.strip_prefix("http://127.0.0.1:").and_then(|rest| rest.split_once('/')).map(|(port, _)| port);
    let here = port.is_some_and(|port| port.parse::<u16>().is_ok()) && root.ends_with("/root.json");
    if here {
        *STAND_IN.lock().unwrap_or_else(|e| e.into_inner()) = Some(root.to_string());
    }
    here
}

/// Whether another server is in Google's place (stand_in())
pub fn stood_in() -> bool {
    STAND_IN.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The root's URL: the request for it is the billed one
pub fn root() -> String {
    STAND_IN.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| ROOT.to_string())
}

/// The key in a text that was typed, pasted or read from a file: Google's keys so far begin with AIza, and one is found
/// among other words by that (a line of its console, an address with the key in it); else the text's first line, if it could
/// be a key
pub fn key_in(text: &str) -> Option<String> {
    let of_key = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let words = || text.split(|c: char| !of_key(c)).filter(|w| LENGTHS.contains(&w.len()));
    if let Some(key) = words().find(|w| w.starts_with("AIza")) {
        return Some(key.to_string());
    }
    let line = text.trim().lines().next()?.trim();
    (words().next() == Some(line)).then(|| line.to_string())
}

/// Why Google said no to a request, from its answer: a word for the hosts to tell it by, or None where the answer is
/// about something other than who asks (a tile that isn't there).
///   key       not a key of Google's, or one deleted or expired
///   api       the key may not be used for the Map Tiles API (its API restrictions)
///   place     the key may be used only from certain websites, addresses or apps (its application restrictions)
///   off       the Map Tiles API isn't turned on in the key's project
///   billing   the key's project has no billing account
///   project   the key's project is suspended or gone
///   quota     asked too much: a limit of Google's, or one its owner set
///   region    refused with no more said: what an account in the European Economic Area gets for these tiles
///   later     Google's own trouble
pub fn refusal(status: u16, answer: &[u8]) -> Option<&'static str> {
    let parsed: Option<serde_json::Value> = serde_json::from_slice(answer).ok();
    // (the answer comes in a list, sometimes not)
    let body = parsed.as_ref().map(|b| b.get(0).unwrap_or(b));
    let details = body.and_then(|b| b.pointer("/error/details")).and_then(|d| d.as_array());
    let reason = details.into_iter().flatten().find_map(|d| d.get("reason")?.as_str()).unwrap_or("");
    match (reason, status) {
        ("API_KEY_INVALID", _) => Some("key"),
        ("API_KEY_SERVICE_BLOCKED", _) => Some("api"),
        ("SERVICE_DISABLED", _) => Some("off"),
        ("BILLING_DISABLED", _) => Some("billing"),
        ("CONSUMER_SUSPENDED" | "CONSUMER_INVALID", _) => Some("project"),
        (_, 429) => Some("quota"),
        (reason, _) if reason.starts_with("API_KEY_") && reason.ends_with("_BLOCKED") => Some("place"),
        (_, 401 | 403) => Some("region"),
        (_, 500..) => Some("later"),
        _ => None,
    }
}

/// Google asked whether a key is good for its tiles, by a request that starts no session and costs nothing. Its answer comes
/// by the channel: "" where the key is good, else why it isn't (refusal()'s words), or "offline" where there was no answer.
pub fn check(key: String) -> Receiver<&'static str> {
    let (tell, answer) = channel();
    let url = format!("{}?key={key}", root().replace("root.json", NO_TILE));
    let thread = std::thread::Builder::new().name("earth-key".into()).spawn(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(TIMEOUT)))
            .http_status_as_error(false)
            .user_agent("eternal_return")
            .build()
            .into();
        // (an error's text may have the address in it, and the key in that: it's told by no more than a word)
        let said = match agent.get(&url).call() {
            Ok(response) => {
                let status = response.status().as_u16();
                let body = response.into_body().with_config().limit(1 << 16).read_to_vec();
                body.map_or("offline", |body| refusal(status, &body).unwrap_or(""))
            }
            Err(_) => "offline",
        };
        let _ = tell.send(said);
    });
    threads::let_go(thread.ok());
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (made up, and put together here: a key's whole look isn't written in the repo, whose hook looks for one)
    fn made_up() -> String {
        format!("AI{}{}", "za", "Sy-made_up-0123456789-made_up-01234")
    }

    #[test]
    fn a_key_is_found_in_what_was_pasted() {
        let key = made_up();
        assert_eq!(key.len(), 39);
        for text in [
            key.clone(),
            format!("  {key}\n"),
            format!("API key: \"{key}\", unrestricted"),
            format!("https://tile.googleapis.com/v1/3dtiles/root.json?key={key}&x=1"),
            format!("Maps key\n{key}\nJan 5, 2027"),
        ] {
            assert_eq!(key_in(&text).as_ref(), Some(&key), "in {text:?}");
        }
        // (one that begins otherwise, as another day's may, by itself)
        assert_eq!(key_in("AQ.another-kind-of-key-0123456789-0123456789\n").unwrap().len(), 44);
        for text in [
            "",
            "hello",
            "my key is a secret that I won't tell you",
            "https://console.cloud.google.com/google/maps-apis",
        ] {
            assert_eq!(key_in(text), None, "in {text:?}");
        }
    }

    /// Google's answers: the first two as it gave them on 25 December 2026, to no key and to one made up
    #[test]
    fn why_google_says_no() {
        let answer = |reason: &str| {
            format!(
                "[{{\"error\": {{\"code\": 0, \"message\": \"...\", \"status\": \"...\", \"details\": [\
                 {{\"@type\": \"type.googleapis.com/google.rpc.ErrorInfo\", \"reason\": \"{reason}\", \
                 \"domain\": \"googleapis.com\", \"metadata\": {{\"service\": \"tile.googleapis.com\"}}}}, \
                 {{\"@type\": \"type.googleapis.com/google.rpc.LocalizedMessage\", \"locale\": \"en-US\"}}]}}}}\n]"
            )
        };
        for (status, reason, word) in [
            (403, "ACCESS_DENIED", Some("region")),
            (400, "API_KEY_INVALID", Some("key")),
            (403, "SERVICE_DISABLED", Some("off")),
            (403, "BILLING_DISABLED", Some("billing")),
            (403, "API_KEY_SERVICE_BLOCKED", Some("api")),
            (403, "API_KEY_HTTP_REFERRER_BLOCKED", Some("place")),
            (403, "API_KEY_IP_ADDRESS_BLOCKED", Some("place")),
            (403, "CONSUMER_SUSPENDED", Some("project")),
            (429, "RATE_LIMIT_EXCEEDED", Some("quota")),
            (400, "INVALID_SOMETHING_ELSE", None),
        ] {
            assert_eq!(refusal(status, answer(reason).as_bytes()), word, "{status} {reason}");
        }
        assert_eq!(refusal(404, b"Not found"), None);
        assert_eq!(refusal(403, b""), Some("region"));
        assert_eq!(refusal(503, b"<html>"), Some("later"));
    }

    #[test]
    fn a_stand_in_is_this_machine() {
        for other in ["http://example.com:80/", "https://127.0.0.1.example.com/", "http://127.0.0.1:80@example.com/"] {
            assert!(!stand_in(&format!("{other}root.json")), "{other}");
        }
        assert!(!stood_in() && root() == ROOT);
    }
}
