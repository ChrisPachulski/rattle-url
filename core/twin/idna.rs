//! International host names, by UTS #46 with the options of the URL Standard: non-transitional,
//! with CheckBidi and CheckJoiners, without CheckHyphens, UseSTD3ASCIIRules and VerifyDnsLength.

pub mod bidi;
pub mod normalize;
pub mod punycode;
pub mod tables;

use crate::fault::Fault;
use crate::sets::NOT_IN_DOMAINS;

/// The longest labels that are converted, since punycode takes quadratic time.
const MAX_LETTERS: usize = 1000;
const MAX_PUNYCODE: usize = 2000;

const DOT: u32 = 46;

/// Appends the name in lower-case ASCII. One that is ASCII already is taken as it is, even if it has
/// punycode that stands for nothing, as the Standard asks since 2026. `input` is UTF-8, unless the name
/// is refused.
pub fn write_ascii(out: &mut Vec<u8>, input: &[u8]) -> bool
{
    if is_plain(input) {
        return write_name(out, input);
    }
    let Some(name) = to_unicode(input) else {
        return false;
    };
    let mut labels = Vec::with_capacity(input.len() + 16);
    write_labels(&mut labels, &name) && write_name(out, &labels)
}

/// The same as a text of its own.
pub fn to_ascii(input: &[u8]) -> Result<Vec<u8>, Fault> {
    let mut out = Vec::with_capacity(input.len());
    if write_ascii(&mut out, input) { Ok(out) } else { Err(Fault::Idna) }
}

/// Appends an ASCII name in lower case, unless it has a byte that no name may have.
fn write_name(out: &mut Vec<u8>, name: &[u8]) -> bool
{
    for &x in name {
        if x >= 128 || NOT_IN_DOMAINS[x as usize] {
            return false;
        }
        out.push(if x >= b'A' && x <= b'Z' { x + 32 } else { x });
    }
    true
}

fn is_plain(input: &[u8]) -> bool {
    for &x in input {
        if x >= 128 {
            return false;
        }
    }
    true
}

/// The name as its owner reads it, if every label is valid.
pub fn to_unicode(input: &[u8]) -> Option<Vec<u32>> {
    let letters = decode_utf8(input)?;
    let mut mapped = Vec::with_capacity(letters.len());
    for &c in &letters {
        if !map_into(&mut mapped, c) {
            return None;
        }
    }
    let name = normalize::to_nfc(&mapped);
    let mut out = Vec::with_capacity(name.len());
    let mut start = 0;
    while start <= name.len() {
        let end = next_dot(&name, start);
        if start > 0 {
            out.push(DOT);
        }
        if !read_label(&mut out, &name[start..end]) {
            return None;
        }
        start = end + 1;
    }
    if bidi::is_valid(&out) { Some(out) } else { None }
}

/// The place of the next dot from `start`, or the end.
pub fn next_dot(name: &[u32], start: usize) -> usize
{
    let mut i = start;
    while i < name.len() {
        if name[i] == DOT {
            return i;
        }
        i += 1;
    }
    i
}

/// Appends a label, decoded if it is punycode. False if it isn't valid.
fn read_label(out: &mut Vec<u32>, label: &[u32]) -> bool {
    if starts_with_xn(label) {
        let encoded = &label[4..];
        if encoded.len() > MAX_PUNYCODE {
            return false;
        }
        let decoded = match punycode::decode(encoded) {
            Some(decoded) => decoded,
            None => return false,
        };
        if is_ascii(&decoded) || starts_with_xn(&decoded) || !is_label(&decoded) {
            return false;
        }
        for &c in &decoded {
            if !is_kept(c) {
                return false;
            }
        }
        if !normalize::is_nfc(&decoded) {
            return false;
        }
        out.extend_from_slice(&decoded);
        return true;
    }
    if is_ascii(label) {
        out.extend_from_slice(label);
        return true;
    }
    if label.len() > MAX_LETTERS || !is_label(label) {
        return false;
    }
    out.extend_from_slice(label);
    true
}

fn starts_with_xn(label: &[u32]) -> bool
{
    label.len() >= 4 && label[0] == 120 && label[1] == 110 && label[2] == 45 && label[3] == 45
}

fn is_ascii(label: &[u32]) -> bool {
    for &c in label {
        if c >= 128 {
            return false;
        }
    }
    true
}

/// Whether the label starts with no mark, and its joiners stand where they may.
fn is_label(label: &[u32]) -> bool {
    if label.len() == 0 {
        return true;
    }
    if tables::is_mark(tables::properties(label[0])) {
        return false;
    }
    let mut i = 0;
    while i < label.len() {
        let c = label[i];
        if c == 0x200c || c == 0x200d {
            if i == 0 {
                return false;
            }
            // After a virama, both may stand.
            if tables::class(tables::properties(label[i - 1])) != 9 {
                if c == 0x200d || !joins(label, i) {
                    return false;
                }
            }
        }
        i += 1;
    }
    true
}

/// Whether the letters around the non-joiner at `at` would join without it.
fn joins(label: &[u32], at: usize) -> bool
{
    let mut i = at;
    loop {
        if i == 0 {
            return false;
        }
        i -= 1;
        let joining = tables::joining(tables::properties(label[i]));
        if joining == tables::LEFT || joining == tables::DUAL {
            break;
        }
        if joining != tables::TRANSPARENT {
            return false;
        }
    }
    let mut j = at + 1;
    while j < label.len() {
        let joining = tables::joining(tables::properties(label[j]));
        if joining == tables::RIGHT || joining == tables::DUAL {
            return true;
        }
        if joining != tables::TRANSPARENT {
            return false;
        }
        j += 1;
    }
    false
}

/// Appends what the mapping table makes of `c`. False if it refuses it.
fn map_into(out: &mut Vec<u32>, c: u32) -> bool {
    if c < 128 {
        out.push(if c >= 65 && c <= 90 { c + 32 } else { c });
        return true;
    }
    let (kind, value, start) = tables::mapping(c);
    if kind == tables::KEPT {
        out.push(c);
        return true;
    }
    if kind == tables::IGNORED {
        return true;
    }
    if kind == tables::SHIFTED {
        out.push(value.wrapping_add(c.wrapping_sub(start)));
        return true;
    }
    if kind == tables::TEXT {
        out.extend_from_slice(tables::text(tables::mapped(), value));
        return true;
    }
    false
}

/// Whether the mapping table leaves `c` as it is.
fn is_kept(c: u32) -> bool {
    if c < 128 {
        return !(c >= 65 && c <= 90);
    }
    let (kind, _, _) = tables::mapping(c);
    kind == tables::KEPT
}

/// Appends the labels, in punycode where they aren't ASCII. False if one is too long.
fn write_labels(out: &mut Vec<u8>, name: &[u32]) -> bool {
    let mut start = 0;
    while start <= name.len() {
        let end = next_dot(name, start);
        if start > 0 {
            out.push(b'.');
        }
        let label = &name[start..end];
        if is_ascii(label) {
            for &c in label {
                out.push((c % 128) as u8);
            }
        } else {
            if label.len() > MAX_PUNYCODE {
                return false;
            }
            out.push(b'x');
            out.push(b'n');
            out.push(b'-');
            out.push(b'-');
            punycode::encode(out, label);
        }
        start = end + 1;
    }
    true
}

/// The characters of UTF-8 text, or `None` if it isn't that.
pub fn decode_utf8(input: &[u8]) -> Option<Vec<u32>> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let (c, next) = character(input, i)?;
        out.push(c);
        i = next;
    }
    Some(out)
}

/// The character at `i`, and where the next one starts.
fn character(input: &[u8], i: usize) -> Option<(u32, usize)>
{
    let first = input[i];
    if first < 0x80 {
        return Some((first as u32, i + 1));
    }
    let left = input.len() - i;
    if first < 0xc2 || first > 0xf4 || left < 2 {
        return None;
    }
    let second = input[i + 1];
    if !continues(second) {
        return None;
    }
    let one = (second % 64) as u32;
    if first < 0xe0 {
        return Some(((first % 32) as u32 * 64 + one, i + 2));
    }
    if left < 3 || !continues(input[i + 2]) {
        return None;
    }
    let two = (input[i + 2] % 64) as u32;
    if first < 0xf0 {
        let c = (first % 16) as u32 * 4096 + one * 64 + two;
        if c < 0x800 || (c >= 0xd800 && c < 0xe000) {
            return None;
        }
        return Some((c, i + 3));
    }
    if left < 4 || !continues(input[i + 3]) {
        return None;
    }
    let c = (first % 8) as u32 * 262144 + one * 4096 + two * 64 + (input[i + 3] % 64) as u32;
    if c < 0x10000 || c > 0x10ffff {
        return None;
    }
    Some((c, i + 4))
}

fn continues(x: u8) -> bool {
    x >= 0x80 && x < 0xc0
}
