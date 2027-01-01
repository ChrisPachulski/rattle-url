//! Small questions about bytes.


/// What a scheme means to the parser.
#[derive(Clone, Copy)]
pub enum Kind {
    File,
    /// http, https, ws, wss and ftp.
    Web,
    Other,
}

pub fn is_special(kind: Kind) -> bool {
    match kind {
        Kind::Other => false,
        _ => true,
    }
}

pub fn is_file(kind: Kind) -> bool {
    match kind {
        Kind::File => true,
        _ => false,
    }
}

pub fn same(one: &[u8], other: &[u8]) -> bool {
    if one.len() != other.len() {
        return false;
    }
    let mut i = 0;
    while i < one.len() && i < other.len() {
        if one[i] != other[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn kind_of(scheme: &[u8]) -> Kind {
    if same(scheme, b"http") || same(scheme, b"https") || same(scheme, b"ws") || same(scheme, b"wss") || same(scheme, b"ftp") {
        Kind::Web
    } else if same(scheme, b"file") {
        Kind::File
    } else {
        Kind::Other
    }
}

pub fn default_port(scheme: &[u8]) -> Option<u16> {
    if same(scheme, b"http") || same(scheme, b"ws") {
        Some(80)
    } else if same(scheme, b"https") || same(scheme, b"wss") {
        Some(443)
    } else if same(scheme, b"ftp") {
        Some(21)
    } else {
        None
    }
}

pub fn is_letter(x: u8) -> bool
{
    (x >= b'a' && x <= b'z') || (x >= b'A' && x <= b'Z')
}

/// A slash, or a backslash in a special URL.
pub fn is_slash(x: u8, kind: Kind) -> bool {
    x == b'/' || (x == b'\\' && is_special(kind))
}

/// The byte at `i`, or 0 past the end.
pub fn at(input: &[u8], i: usize) -> u8
{
    if i < input.len() { input[i] } else { 0 }
}

/// `C:` or `C|`.
pub fn is_drive(text: &[u8]) -> bool
{
    text.len() == 2 && is_letter(text[0]) && (text[1] == b':' || text[1] == b'|')
}

/// Whether a drive letter starts `input` and nothing else is in its segment.
pub fn starts_with_drive(input: &[u8]) -> bool {
    if input.len() < 2 || !is_drive(&input[..2]) {
        return false;
    }
    if input.len() == 2 {
        return true;
    }
    let x = input[2];
    x == b'/' || x == b'\\' || x == b'?' || x == b'#'
}

/// Without the control characters and spaces at both ends.
pub fn trim(input: &[u8]) -> &[u8] {
    let mut start = 0;
    while start < input.len() && input[start] <= 32 {
        start += 1;
    }
    let mut end = input.len();
    while end > start && input[end - 1] <= 32 {
        end -= 1;
    }
    &input[start..end]
}

pub fn has_breaks(input: &[u8]) -> bool {
    for &x in input {
        if x == 9 || x == 10 || x == 13 {
            return true;
        }
    }
    false
}

/// Without tabs and newlines, which mean nothing anywhere in a URL.
pub fn without_breaks(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    for &x in input {
        if x != 9 && x != 10 && x != 13 {
            out.push(x);
        }
    }
    out
}

/// Appends the bytes of `text` from `start` to `end`.
pub fn append(out: &mut Vec<u8>, text: &[u8], start: usize, end: usize)
{
    out.extend_from_slice(&text[start..end]);
}

/// A copy of the bytes of `text` from `start` to `end`.
pub fn part(text: &[u8], start: usize, end: usize) -> Vec<u8>
{
    let mut out = Vec::with_capacity(end - start + 32);
    append(&mut out, text, start, end);
    out
}
