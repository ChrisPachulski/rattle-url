//! `application/x-www-form-urlencoded` text, on bytes.

use crate::percent::{decode, hex};
use crate::text::append;

/// Where `byte` stands first, or the end.
pub fn find(input: &[u8], byte: u8) -> usize
{
    let mut i = 0;
    while i < input.len() {
        if input[i] == byte {
            return i;
        }
        i += 1;
    }
    i
}

/// What follows the byte at `end`, or nothing.
fn past(input: &[u8], end: usize) -> &[u8]
{
    if end < input.len() { &input[end + 1..] } else { &[] }
}

#[derive(Clone, Copy)]
pub struct Pair<'a> {
    /// Still encoded.
    pub name: &'a [u8],
    pub value: &'a [u8],
    /// What follows the pair.
    pub rest: &'a [u8],
}

/// The first pair of a form. Empty pieces between `&`s are skipped.
pub fn next_pair(input: &[u8]) -> Option<Pair<'_>>
{
    let mut left = input;
    while left.len() > 0 {
        let end = find(left, 38);
        let piece = &left[..end];
        let rest = past(left, end);
        if piece.len() > 0 {
            let equals = find(piece, 61);
            return Some(Pair { name: &piece[..equals], value: past(piece, equals), rest });
        }
        left = rest;
    }
    None
}

/// All pairs of a form, decoded: the parser of the URL Standard, before it reads the bytes as UTF-8.
pub fn parse(input: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)>
{
    let mut pairs = Vec::new();
    let mut left = input;
    while let Some(pair) = next_pair(left) {
        pairs.push((decode(pair.name, true), decode(pair.value, true)));
        left = pair.rest;
    }
    pairs
}

/// Whether a form leaves `byte` as it is.
pub fn stays(byte: u8) -> bool
{
    (byte >= 97 && byte <= 122)
        || (byte >= 65 && byte <= 90)
        || (byte >= 48 && byte <= 57)
        || byte == 42
        || byte == 45
        || byte == 46
        || byte == 95
}

/// Appends `x` as a form writes it.
fn encode_byte(out: &mut Vec<u8>, x: u8)
{
    if stays(x) {
        out.push(x);
    } else if x == 32 {
        out.push(43);
    } else {
        out.push(37);
        out.push(hex(x / 16));
        out.push(hex(x % 16));
    }
}

/// Appends `input` as a form writes it. Decoding gives it back.
pub fn encode(out: &mut Vec<u8>, input: &[u8])
{
    let mut i = 0;
    while i < input.len() {
        let end = kept_end(input, i);
        append(out, input, i, end);
        i = end;
        if end < input.len() {
            encode_byte(out, input[end]);
            i = end + 1;
        }
    }
}

/// Where the run of bytes from `i` that a form leaves as they are ends.
fn kept_end(input: &[u8], i: usize) -> usize
{
    let mut end = i;
    while end < input.len() {
        if !stays(input[end]) {
            return end;
        }
        end += 1;
    }
    end
}

/// Appends a name and its value.
fn encode_pair(out: &mut Vec<u8>, name: &[u8], value: &[u8])
{
    encode(out, name);
    out.push(61);
    encode(out, value);
}

/// The text of a form with these pairs. Parsing it gives them back.
pub fn serialize(pairs: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8>
{
    let mut out = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        if i > 0 {
            out.push(38);
        }
        encode_pair(&mut out, &pairs[i].0, &pairs[i].1);
        i += 1;
    }
    out
}
