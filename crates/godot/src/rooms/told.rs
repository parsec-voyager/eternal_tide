//! The walls crossed as a flight's log tells them. They're as many as the flight is long: told whole ten times a second,
//! an hour's flight straight on was 522 MB. So a log's state tells how many of the walls of the one before it are still
//! there from the first room on ("keep") and how many at the end ("end"), and those between: a wall crossed can come
//! before the last ones, those whose walls meet its own. main.gd has one of so many told whole, which the others are read
//! back from.

use eternal_return_engine::rooms::Address;
use serde_json::{Value, json};

/// A state's "place" (or "picked") with the walls to its room, but those it has of another's told only as how many
pub fn walls(mut place: Value, address: &Address, before: &Address) -> Value {
    let (walls, before) = (address.walls(), before.walls());
    let most = walls.len().min(before.len());
    let keep = walls.iter().zip(before).take_while(|(a, b)| a == b).count();
    let last = walls.iter().rev().zip(before.iter().rev()).take(most - keep);
    let end = last.take_while(|(a, b)| a == b).count();
    if keep + end > 0 {
        (place["keep"], place["end"]) = (json!(keep), json!(end));
    }
    place["walls"] = json!(walls[keep..walls.len() - end]);
    place
}

/// The walls to the room that walls() told by those before
fn read(place: &Value, before: &[u8]) -> Result<Vec<u8>, String> {
    let count = |key: &str| place.get(key).map_or(Some(0), Value::as_u64).ok_or(format!("{key}: no number"));
    let (keep, end) = (count("keep")? as usize, count("end")? as usize);
    let last = before.len().checked_sub(end).filter(|&last| keep <= last).ok_or("more walls kept than there were")?;
    let new = place.get("walls").and_then(Value::as_array).ok_or("no walls crossed")?;
    let new = new.iter().map(|wall| wall.as_u64().and_then(|w| u8::try_from(w).ok()));
    let new = new.collect::<Option<Vec<u8>>>().ok_or("a wall there isn't")?;
    Ok([&before[..keep], &new, &before[last..]].concat())
}

/// A log's state at a place in it as flight_state() has it, by the ones before it: any that keeps no walls, and any
/// other map's, is that already
pub fn whole(at: usize, text: impl Fn(usize) -> String) -> Result<String, String> {
    let told = text(at);
    if !told.contains("\"keep\":") {
        return Ok(told);
    }
    let parsed = |text: &str| serde_json::from_str::<Value>(text).map_err(|e| format!("a flight state unread: {e}"));
    let mut state = parsed(&told)?;
    // Back to the last one told whole, and on from there
    let mut places = vec![state["place"].clone()];
    let mut before = at;
    while places.last().is_some_and(|place| place.get("keep").is_some()) {
        before = before.checked_sub(1).ok_or("no state before it told whole")?;
        places.push(parsed(&text(before))?["place"].take());
    }
    let crossed = places.iter().rev().try_fold(vec![], |walls, place| read(place, &walls))?;
    // (the point picked's room is told by the drone's)
    if let Some(picked) = state.get_mut("picked").filter(|picked| !picked.is_null()) {
        let walls = read(picked, &crossed)?;
        *picked = json!({"at": picked["at"], "walls": walls});
    }
    let place = state["place"].as_object_mut().ok_or("no place")?;
    place.retain(|key, _| key != "keep" && key != "end");
    place.insert("walls".into(), json!(crossed));
    Ok(state.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eternal_return_engine::rooms::{Room, Space};

    /// A box's rooms, opposite walls beside each other: whose crossings change places where their walls meet
    fn room() -> Room {
        let ways =
            [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
        Room::new(Space::Flat, &ways.map(|way| (way, 1.0))).unwrap()
    }

    fn state(address: &Address, picked: Option<&Address>, before: &Address, about: &Address) -> String {
        let picked = picked.map_or(Value::Null, |picked| walls(json!({"at": ["0", "1"]}), picked, about));
        json!({"v": 1, "place": walls(json!({"at": ["0.1"]}), address, before), "picked": picked}).to_string()
    }

    /// Out through the rooms, back a little now and then, and all the way back in the end: each state read back is the
    /// one told whole
    #[test]
    fn read_back_whole() {
        let (room, none) = (room(), Address::default());
        let (mut address, mut before, mut seed) = (none.clone(), none.clone(), 7u64);
        let (mut logged, mut truth) = (vec![], vec![]);
        for k in 0..3000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let random = (seed >> 33) as usize;
            let on = |wall: usize| {
                let mut next = address.clone();
                next.cross(&room, wall);
                next
            };
            let farther = (0..6).map(|w| on((random / 5 + w) % 6)).find(|n| n.walls().len() > address.walls().len());
            address = match (farther, address.walls().last()) {
                (Some(next), _) if k < 2000 && !random.is_multiple_of(5) => next,
                (_, Some(&last)) => on(last as usize),
                _ => address,
            };
            let mut picked = address.clone();
            picked.cross(&room, random / 30 % 6);
            let picked = (!random.is_multiple_of(3)).then_some(&picked);
            if k % 100 == 0 {
                before = none.clone();
            }
            logged.push(state(&address, picked, &before, &address));
            truth.push(state(&address, picked, &none, &none));
            before = address.clone();
        }
        assert!(truth.iter().any(|state| state.len() > 1000));
        assert!(logged.iter().enumerate().all(|(k, state)| k % 100 == 0 || state.len() < 200));
        for at in 0..logged.len() {
            assert_eq!(whole(at, |k| logged[k].clone()).unwrap(), truth[at], "the state at {at}");
        }
        // (its beginning lost: said, not made up)
        assert!(whole(50, |k| logged[k + 1].clone()).is_err());
    }

    /// Another map's state is left as it's written
    #[test]
    fn others_as_they_are() {
        let text = r#"{ "v":1, "world": {"walls": 3} }"#;
        assert_eq!(whole(0, |_| text.into()).unwrap(), text);
    }
}
