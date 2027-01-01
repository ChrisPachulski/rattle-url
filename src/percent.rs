//! Percent-encoding and its sets of characters.

use std::borrow::Cow;

/// The bytes that a part of a URL can't hold as they are. Every set has the controls and
/// everything that isn't ASCII.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Controls,
    Fragment,
    Query,
    /// The query of http, https, ws, wss, ftp and file.
    SpecialQuery,
    Path,
    PathSegment,
    /// A segment where a backslash would end it.
    SpecialPathSegment,
    Userinfo,
}

impl Set {
    fn contains(self, b: u8) -> bool {
        if b < 0x20 || b >= 0x7f {
            return true;
        }
        match self {
            Set::Controls => false,
            Set::Fragment => matches!(b, b' ' | b'"' | b'<' | b'>' | b'`'),
            Set::Query => in_query(b),
            Set::SpecialQuery => in_query(b) || b == b'\'',
            Set::Path => in_path(b),
            Set::PathSegment => in_path(b) || matches!(b, b'/' | b'%'),
            Set::SpecialPathSegment => in_path(b) || matches!(b, b'/' | b'%' | b'\\'),
            Set::Userinfo => {
                in_path(b)
                    || matches!(
                        b,
                        b'/' | b':' | b';' | b'=' | b'@' | b'[' | b'\\' | b']' | b'|'
                    )
            }
        }
    }
}

fn in_query(b: u8) -> bool {
    matches!(b, b' ' | b'"' | b'#' | b'<' | b'>')
}

fn in_path(b: u8) -> bool {
    in_query(b) || matches!(b, b'?' | b'^' | b'`' | b'{' | b'}')
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub fn push_escape(out: &mut String, b: u8) {
    out.push('%');
    out.push(HEX[usize::from(b >> 4)] as char);
    out.push(HEX[usize::from(b & 15)] as char);
}

/// Appends `text` with the bytes of `set` escaped.
pub fn encode_into(out: &mut String, text: &str, set: Set) {
    let bytes = text.as_bytes();
    let mut start = 0;
    for (i, b) in bytes.iter().enumerate() {
        if set.contains(*b) {
            // What stays as it is is ASCII, so a run of it has the bounds of characters.
            if start < i {
                out.push_str(&text[start..i]);
            }
            push_escape(out, *b);
            start = i + 1;
        }
    }
    out.push_str(&text[start..]);
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// The byte that an escape at `i` stands for, if there is one.
fn escape_at(bytes: &[u8], i: usize) -> Option<u8> {
    if bytes[i] != b'%' || i + 2 >= bytes.len() {
        return None;
    }
    let high = hex_value(bytes[i + 1])?;
    let low = hex_value(bytes[i + 2])?;
    Some(high * 16 + low)
}

/// The bytes with every escape replaced. A `%` that starts none stays.
pub fn decode(bytes: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match escape_at(bytes, i) {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    out
}

/// `text` with every escape replaced, and with U+FFFD for what isn't UTF-8 then.
pub fn decode_lossy(text: &str) -> Cow<'_, str> {
    if !text.contains('%') {
        return Cow::Borrowed(text);
    }
    Cow::Owned(lossy(decode(text.as_bytes())))
}

pub(crate) fn lossy(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    }
}
