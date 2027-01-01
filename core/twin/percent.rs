//! Percent-encoding, on bytes.


use crate::text::append;

/// The upper-case hexadecimal digit for `value`.
pub fn hex(value: u8) -> u8
{
    if value < 10 { 48 + value } else { 55 + value }
}

/// What a hexadecimal digit stands for.
pub fn digit(byte: u8) -> Option<u8>
{
    if byte >= 48 && byte <= 57 {
        Some(byte - 48)
    } else if byte >= 65 && byte <= 70 {
        Some(byte - 55)
    } else if byte >= 97 && byte <= 102 {
        Some(byte - 87)
    } else {
        None
    }
}

/// Appends `input`, with `%XX` for each byte that `escaped` is set for. If `%` is among those,
/// decoding gives `input` back.
pub fn encode(out: &mut Vec<u8>, input: &[u8], escaped: &[bool; 256])
{
    let mut i = 0;
    while i < input.len() {
        let end = plain_end(input, i, escaped);
        append(out, input, i, end);
        i = end;
        if end < input.len() {
            push_escape(out, input[end]);
            i = end + 1;
        }
    }
}

/// Where the run of bytes from `i` that stay as they are ends.
fn plain_end(input: &[u8], i: usize, escaped: &[bool; 256]) -> usize
{
    let mut end = i;
    while end < input.len() {
        if escaped[input[end] as usize] {
            return end;
        }
        end += 1;
    }
    end
}

/// Appends `%XX`.
fn push_escape(out: &mut Vec<u8>, x: u8)
{
    out.extend_from_slice(&[37, hex(x / 16), hex(x % 16)]);
}

/// What the decoder gives for the escape or the byte at `i`, and where the next one starts.
fn unit(input: &[u8], i: usize, plus_is_space: bool) -> (u8, usize)
{
    let x = input[i];
    if x != 37 {
        return (if plus_is_space && x == 43 { 32 } else { x }, i + 1);
    }
    if input.len() - i <= 2 {
        return (37, i + 1);
    }
    match (digit(input[i + 1]), digit(input[i + 2])) {
        (Some(high), Some(low)) => (high * 16 + low, i + 3),
        _ => (37, i + 1),
    }
}

/// Where the run of bytes from `i` that stand for themselves ends.
fn literal_end(input: &[u8], i: usize, plus_is_space: bool) -> usize
{
    let mut end = i;
    while end < input.len() {
        let x = input[end];
        if x == 37 || (x == 43 && plus_is_space) {
            return end;
        }
        end += 1;
    }
    end
}

/// Undoes percent-encoding. A `%` without two digits after it stands for itself. With
/// `plus_is_space`, as in a form, `+` is a space.
pub fn decode(input: &[u8], plus_is_space: bool) -> Vec<u8>
{
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let x = input[i];
        if x == 37 || (x == 43 && plus_is_space) {
            let (byte, next) = unit(input, i, plus_is_space);
            out.push(byte);
            i = next;
        } else {
            let end = literal_end(input, i, plus_is_space);
            append(&mut out, input, i, end);
            i = end;
        }
    }
    out
}
