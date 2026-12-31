//! Reads the answer of the closed box, in which numbers are numbers. `glue.c` writes it. What comes out is the same as from
//! JSON, and as little to be trusted.

use serde_json::{Map, Value};

const NONE: u8 = 0;
const FALSE: u8 = 1;
const TRUE: u8 = 2;
const NUMBER: u8 = 3;
const TEXT: u8 = 4;
const LIST: u8 = 5;
const OBJECT: u8 = 6;
const END: u8 = 7;

/// A little more than `glue.c` writes.
const DEEPEST: usize = 40;

/// Gives `None` when this is not one whole value.
pub fn read(mut bytes: &[u8]) -> Option<Value> {
    let value = read_value(&mut bytes, 0)?;
    bytes.is_empty().then_some(value)
}

fn read_value(bytes: &mut &[u8], depth: usize) -> Option<Value> {
    if depth > DEEPEST {
        return None;
    }
    match take(bytes, 1)?[0] {
        LIST => read_list(bytes, depth).map(Value::Array),
        OBJECT => read_object(bytes, depth).map(Value::Object),
        kind => read_simple(kind, bytes),
    }
}

fn read_simple(kind: u8, bytes: &mut &[u8]) -> Option<Value> {
    match kind {
        NONE => Some(Value::Null),
        FALSE => Some(Value::Bool(false)),
        TRUE => Some(Value::Bool(true)),
        // One that is none becomes null, as in JSON.
        NUMBER => take(bytes, 8)?
            .try_into()
            .ok()
            .map(|it| f64::from_le_bytes(it).into()),
        TEXT => read_text(bytes).map(Value::String),
        _ => None,
    }
}

fn read_list(bytes: &mut &[u8], depth: usize) -> Option<Vec<Value>> {
    let mut list = Vec::new();
    while !ends(bytes) {
        list.push(read_value(bytes, depth + 1)?);
    }
    Some(list)
}

fn read_object(bytes: &mut &[u8], depth: usize) -> Option<Map<String, Value>> {
    let mut object = Map::new();
    while !ends(bytes) {
        if take(bytes, 1)?[0] != TEXT {
            return None;
        }
        let name = read_text(bytes)?;
        object.insert(name, read_value(bytes, depth + 1)?);
    }
    Some(object)
}

/// Steps over the end of a list or an object, when it is there.
fn ends(bytes: &mut &[u8]) -> bool {
    let is_end = bytes.first() == Some(&END);
    if is_end {
        *bytes = &bytes[1..];
    }
    is_end
}

fn read_text(bytes: &mut &[u8]) -> Option<String> {
    let length = u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?);
    let text = take(bytes, length as usize)?;
    Some(String::from_utf8_lossy(text).into_owned())
}

fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (taken, rest) = bytes.split_at_checked(count)?;
    *bytes = rest;
    Some(taken)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_the_box_gives_back_is_read_with_care() {
        let good = [
            6, 4, 1, 0, 0, 0, b'a', 5, 3, 0, 0, 0, 0, 0, 0, 0xF8, 0x3F, 2, 1, 0, 7, 7,
        ];
        assert_eq!(read(&good), Some(json!({"a": [1.5, true, false, null]})));
        for end in 0..good.len() {
            assert_eq!(read(&good[..end]), None, "{end} bytes");
        }
        assert_eq!(read(&[good.as_slice(), &[0]].concat()), None);
        assert_eq!(read(&[TEXT, 255, 255, 255, 255]), None);
        assert_eq!(read(&[9]), None);
        // The name of a field has to be a text.
        assert_eq!(read(&[OBJECT, NUMBER, 0, 0, 0, 0, NONE, END]), None);
    }

    #[test]
    fn lists_in_lists_have_an_end() {
        let deep = |count| [vec![LIST; count], vec![END; count]].concat();
        assert!(read(&deep(DEEPEST + 1)).is_some());
        assert_eq!(read(&deep(DEEPEST + 2)), None);
        assert_eq!(read(&[LIST; 100_000]), None);
        // The same for objects, each with a name of no letters.
        let deep = |count| {
            let begin = [OBJECT, TEXT, 0, 0, 0, 0].repeat(count);
            [begin, vec![NONE], vec![END; count]].concat()
        };
        assert!(read(&deep(DEEPEST)).is_some());
        assert_eq!(read(&deep(DEEPEST + 1)), None);
    }
}
