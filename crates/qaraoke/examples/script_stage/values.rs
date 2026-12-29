//! Reads the answer of the closed box, in which numbers are numbers. `glue.c` writes it. What comes out is the same as from
//! JSON, and as little to be trusted.

use serde_json::{Map, Value};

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
    Some(match take(bytes, 1)?[0] {
        0 => Value::Null,
        FALSE => Value::Bool(false),
        TRUE => Value::Bool(true),
        // One that is none becomes null, as in JSON.
        NUMBER => f64::from_le_bytes(take(bytes, 8)?.try_into().ok()?).into(),
        TEXT => Value::String(read_text(bytes)?),
        LIST => {
            let mut list = Vec::new();
            while !ends(bytes) {
                list.push(read_value(bytes, depth + 1)?);
            }
            Value::Array(list)
        }
        OBJECT => {
            let mut object = Map::new();
            while !ends(bytes) {
                if take(bytes, 1)?[0] != TEXT {
                    return None;
                }
                let name = read_text(bytes)?;
                object.insert(name, read_value(bytes, depth + 1)?);
            }
            Value::Object(object)
        }
        _ => return None,
    })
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
