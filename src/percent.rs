//! Percent-encoding and its sets of characters.

use std::borrow::Cow;

use rattle_url_core::percent;
use rattle_url_core::sets;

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

fn table(set: Set) -> &'static [bool; 256] {
    sets::table(match set {
        Set::Controls => sets::Set::Controls,
        Set::Fragment => sets::Set::Fragment,
        Set::Query => sets::Set::Query,
        Set::SpecialQuery => sets::Set::SpecialQuery,
        Set::Path => sets::Set::Path,
        Set::PathSegment => sets::Set::Segment,
        Set::SpecialPathSegment => sets::Set::SpecialSegment,
        Set::Userinfo => sets::Set::Userinfo,
    })
}

/// Appends `text` with the bytes of `set` escaped.
pub fn encode_into(out: &mut String, text: &str, set: Set) {
    let mut bytes: Vec<u8> = Vec::with_capacity(text.len());
    percent::encode(&mut bytes, text.as_bytes(), table(set));
    let encoded = lossy(bytes);
    if out.is_empty() {
        *out = encoded;
    } else {
        out.push_str(encoded.as_str());
    }
}

/// The bytes with every escape replaced. A `%` that starts none stays.
pub fn decode(bytes: &[u8]) -> Vec<u8> {
    percent::decode(bytes, false)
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
