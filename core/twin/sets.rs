//! Which bytes each part of a URL escapes, as the URL Standard lists them.

/// Control characters, what isn't ASCII, and `extra`.
const fn set(extra: &[u8]) -> [bool; 256] {
    let mut out = [true; 256];
    let mut i = 32;
    while i < 127 {
        out[i] = false;
        i += 1;
    }
    let mut j = 0;
    while j < extra.len() {
        out[extra[j] as usize] = true;
        j += 1;
    }
    out
}

pub static CONTROLS: [bool; 256] = set(b"");
pub static FRAGMENT: [bool; 256] = set(b" \"<>`");
pub static QUERY: [bool; 256] = set(b" \"#<>");
pub static SPECIAL_QUERY: [bool; 256] = set(b" \"#<>'");
pub static PATH: [bool; 256] = set(b" \"#<>?^`{}");
pub static USERINFO: [bool; 256] = set(b" \"#<>?^`{}/:;=@[\\]|");
/// One segment that is added to a path, so that it stays one.
pub static SEGMENT: [bool; 256] = set(b" \"#<>?^`{}/%");
pub static SPECIAL_SEGMENT: [bool; 256] = set(b" \"#<>?^`{}/%\\");

/// The bytes that no domain name has, and what isn't ASCII.
pub static NOT_IN_DOMAINS: [bool; 256] = set(b" #/:<>?@[\\]^|%");

#[derive(Clone, Copy)]
pub enum Set {
    Controls,
    Fragment,
    Query,
    SpecialQuery,
    Path,
    Userinfo,
    Segment,
    SpecialSegment,
}

/// The bytes that `set` escapes.
pub fn table(set: Set) -> &'static [bool; 256]
{
    match set {
        Set::Controls => &CONTROLS,
        Set::Fragment => &FRAGMENT,
        Set::Query => &QUERY,
        Set::SpecialQuery => &SPECIAL_QUERY,
        Set::Path => &PATH,
        Set::Userinfo => &USERINFO,
        Set::Segment => &SEGMENT,
        Set::SpecialSegment => &SPECIAL_SEGMENT,
    }
}
