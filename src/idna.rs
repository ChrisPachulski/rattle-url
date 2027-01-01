//! Host names in ASCII, as UTS #46 has them: lower case, with punycode for other letters.
//!
//! The tables cover the letters, digits and symbols that stand alone: Latin, Greek, Cyrillic,
//! Han, Kana, Hangul syllables, Thai and so on. A name with a combining mark, a joiner or a
//! right-to-left letter is refused, since those need rules about their neighbours. So is a
//! `xn--` label that stands for one.

use crate::error::ParseError;
use crate::tables::{ALTERNATING, MAPPED, SHIFTED, VALID};

/// What a character becomes.
enum Mapping {
    Valid,
    Char(char),
    Text(&'static str),
    Refused,
}

fn in_ranges(ranges: &[(u32, u32)], c: u32) -> bool {
    range_of(ranges, c).is_some()
}

fn range_of(ranges: &[(u32, u32)], c: u32) -> Option<(u32, u32)> {
    let (mut low, mut high) = (0, ranges.len());
    while low < high {
        let middle = (low + high) / 2;
        let (start, end) = ranges[middle];
        if c < start {
            high = middle;
        } else if c > end {
            low = middle + 1;
        } else {
            return Some((start, end));
        }
    }
    None
}

fn map(c: char) -> Mapping {
    let code = c as u32;
    if let Some((start, _)) = range_of(&ALTERNATING, code) {
        // Capital and small letters take turns.
        if (code - start) % 2 == 1 {
            return Mapping::Valid;
        }
        return match char::from_u32(code + 1) {
            Some(small) => Mapping::Char(small),
            None => Mapping::Refused,
        };
    }
    if matches!(code, 0xfe00..=0xfe0f | 0xe0100..=0xe01ef) {
        // Variation selectors.
        return Mapping::Text("");
    }
    if in_ranges(&VALID, code) {
        return Mapping::Valid;
    }
    for (start, end, to) in SHIFTED.iter() {
        if code >= *start && code <= *end {
            return match char::from_u32(code - *start + *to) {
                Some(mapped) => Mapping::Char(mapped),
                None => Mapping::Refused,
            };
        }
    }
    match MAPPED.binary_search_by(|entry| entry.0.cmp(&code)) {
        Ok(i) => Mapping::Text(MAPPED[i].1),
        Err(_) => Mapping::Refused,
    }
}

/// ASCII that no host name has.
fn is_denied(b: u8) -> bool {
    b <= b' '
        || matches!(
            b,
            b'%' | b'#'
                | b'/'
                | b':'
                | b'<'
                | b'>'
                | b'?'
                | b'@'
                | b'['
                | b'\\'
                | b']'
                | b'^'
                | b'|'
                | 0x7f
        )
}

/// Longer labels are refused, since punycode takes quadratic time.
const LONGEST_DECODED: usize = 2000;
const LONGEST_ENCODED: usize = 1000;

/// The name in ASCII, or an error if it can't be a host.
pub fn to_ascii(name: &[u8]) -> Result<String, ParseError> {
    let mut out = String::with_capacity(name.len());
    for (i, label) in name.split(|b| *b == b'.').enumerate() {
        if i > 0 {
            out.push('.');
        }
        if label.is_ascii() {
            push_ascii_label(&mut out, label)?;
        } else {
            push_other_labels(&mut out, label)?;
        }
    }
    Ok(out)
}

fn push_ascii_label(out: &mut String, label: &[u8]) -> Result<(), ParseError> {
    let start = out.len();
    for b in label {
        if is_denied(*b) {
            return Err(ParseError::IdnaError);
        }
        out.push(b.to_ascii_lowercase() as char);
    }
    match out.as_str()[start..].strip_prefix("xn--") {
        Some(code) => check_punycode(code),
        None => Ok(()),
    }
}

/// Whether the text after `xn--` stands for a label that would be written so.
fn check_punycode(code: &str) -> Result<(), ParseError> {
    if code.is_empty() || code.ends_with('-') || code.len() > LONGEST_DECODED {
        return Err(ParseError::IdnaError);
    }
    let label = punycode_decode(code.as_bytes()).ok_or(ParseError::IdnaError)?;
    let allowed = |c: &char| c.is_ascii() || matches!(map(*c), Mapping::Valid);
    if label.len() > LONGEST_ENCODED || !label.iter().all(allowed) {
        return Err(ParseError::IdnaError);
    }
    Ok(())
}

/// Maps a label, which may turn into several: some characters stand for a dot.
fn push_other_labels(out: &mut String, label: &[u8]) -> Result<(), ParseError> {
    let Ok(text) = std::str::from_utf8(label) else {
        return Err(ParseError::IdnaError);
    };
    let mut mapped = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            mapped.push(c.to_ascii_lowercase());
            continue;
        }
        match map(c) {
            Mapping::Valid => mapped.push(c),
            Mapping::Char(c) => mapped.push(c),
            Mapping::Text(s) => mapped.push_str(s),
            Mapping::Refused => return Err(ParseError::IdnaError),
        }
    }
    for (i, label) in mapped.split('.').enumerate() {
        if i > 0 {
            out.push('.');
        }
        if label.is_ascii() {
            push_ascii_label(out, label.as_bytes())?;
            continue;
        }
        let chars: Vec<char> = label.chars().collect();
        let denied = |b: &u8| is_denied(*b);
        if label.starts_with("xn--")
            || chars.len() > LONGEST_ENCODED
            || label.as_bytes().iter().any(denied)
        {
            return Err(ParseError::IdnaError);
        }
        out.push_str("xn--");
        punycode_encode(out, chars.as_slice());
    }
    Ok(())
}

// Punycode, RFC 3492.

const BASE: u32 = 36;
const SMALLEST: u32 = 1;
const LARGEST: u32 = 26;

fn adapt(delta: u32, points: u32, first: bool) -> u32 {
    let mut delta = if first { delta / 700 } else { delta / 2 };
    delta += delta / points;
    let mut k = 0;
    while delta > ((BASE - SMALLEST) * LARGEST) / 2 {
        delta /= BASE - SMALLEST;
        k += BASE;
    }
    k + (BASE - SMALLEST + 1) * delta / (delta + 38)
}

fn threshold(k: u32, bias: u32) -> u32 {
    if k <= bias {
        SMALLEST
    } else if k >= bias + LARGEST {
        LARGEST
    } else {
        k - bias
    }
}

/// `code` is ASCII in lower case.
fn punycode_decode(code: &[u8]) -> Option<Vec<char>> {
    let mut out: Vec<char> = Vec::with_capacity(code.len());
    let mut rest = code;
    if let Some(dash) = code.iter().rposition(|b| *b == b'-') {
        for b in &code[..dash] {
            out.push(*b as char);
        }
        // A dash at the start is read as a digit, which it isn't.
        if dash > 0 {
            rest = &code[dash + 1..];
        }
    }
    let mut point: u32 = 128;
    let mut bias: u32 = 72;
    let mut i: u32 = 0;
    let mut at = 0;
    while at < rest.len() {
        let previous = i;
        let mut weight: u32 = 1;
        let mut k = BASE;
        loop {
            let digit = match rest.get(at).copied()? {
                b @ b'0'..=b'9' => u32::from(b - b'0') + 26,
                b @ b'a'..=b'z' => u32::from(b - b'a'),
                _ => return None,
            };
            at += 1;
            i = i.checked_add(digit.checked_mul(weight)?)?;
            let t = threshold(k, bias);
            if digit < t {
                break;
            }
            weight = weight.checked_mul(BASE - t)?;
            k += BASE;
        }
        let points = out.len() as u32 + 1;
        bias = adapt(i - previous, points, previous == 0);
        point = point.checked_add(i / points)?;
        i %= points;
        out.insert(i as usize, char::from_u32(point)?);
        i += 1;
    }
    Some(out)
}

fn push_digit(out: &mut String, digit: u32) {
    let b = if digit < 26 {
        b'a' + digit as u8
    } else {
        b'0' + (digit - 26) as u8
    };
    out.push(b as char);
}

/// No label is long enough for this to overflow.
fn punycode_encode(out: &mut String, label: &[char]) {
    let mut done: u32 = 0;
    for c in label {
        if c.is_ascii() {
            out.push(*c);
            done += 1;
        }
    }
    let basic = done;
    if basic > 0 {
        out.push('-');
    }
    let mut point: u32 = 128;
    let mut delta: u32 = 0;
    let mut bias: u32 = 72;
    while (done as usize) < label.len() {
        let mut next = u32::MAX;
        for c in label {
            let code = *c as u32;
            if code >= point && code < next {
                next = code;
            }
        }
        delta += (next - point) * (done + 1);
        point = next;
        for c in label {
            let code = *c as u32;
            if code < point {
                delta += 1;
            }
            if code == point {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = threshold(k, bias);
                    if q < t {
                        break;
                    }
                    push_digit(out, t + (q - t) % (BASE - t));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                push_digit(out, q);
                bias = adapt(delta, done + 1, done == basic);
                delta = 0;
                done += 1;
            }
        }
        delta += 1;
        point += 1;
    }
}
