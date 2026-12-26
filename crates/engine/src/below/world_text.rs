//! A world's text as what's drawn and remembered keeps it: shared, and found by a hash worked out once.

use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

/// A world's text (its levels, faces and anchor), for keeping: a copy shares the letters, two are told apart by their
/// hashes, and a map finds one by the hash it already has. The text is as long as the dive is deep, and a dive leaves
/// a world a loop behind it: each of them hashed and compared letter by letter every tick was a third of the Penrose
/// plane's tick 500 levels down and grew with the depth squared (26 December 2026).
#[derive(Debug, Clone)]
pub struct WorldText {
    text: Arc<str>,
    hash: u64,
}

impl Deref for WorldText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl PartialEq for WorldText {
    fn eq(&self, other: &WorldText) -> bool {
        // (the same letters shared, the usual case, need no reading)
        Arc::ptr_eq(&self.text, &other.text) || self.hash == other.hash && self.text == other.text
    }
}

impl Eq for WorldText {}

impl Hash for WorldText {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

impl From<&str> for WorldText {
    fn from(text: &str) -> WorldText {
        let mut hash = crate::hash::Fx::default();
        hash.write(text.as_bytes());
        WorldText { text: text.into(), hash: hash.finish() }
    }
}

impl From<String> for WorldText {
    fn from(text: String) -> WorldText {
        text.as_str().into()
    }
}

#[cfg(test)]
mod tests {
    use super::WorldText;

    /// A text's copy, and the same letters read again (a build's, from another thread), are one world; another's isn't,
    /// though its hash be the same
    #[test]
    fn a_worlds_text_is_found_by_its_letters() {
        let text = "1201 2 0 6f650487f9370efabf741eba 45339bcf0a8f7d5670787e75";
        let kept = WorldText::from(text);
        let mut places = crate::hash::Map::default();
        places.insert(kept.clone(), 1);
        assert_eq!(places.get(&kept), Some(&1));
        assert_eq!(places.get(&WorldText::from(text.to_owned())), Some(&1));
        assert_eq!(&*kept, text);
        let other = WorldText { hash: kept.hash, ..WorldText::from("1202 2 0 decaf 1") };
        assert_eq!(places.get(&other), None);
        assert_eq!(places.get(&WorldText::from("1202 2 0 decaf 1")), None);
    }
}
