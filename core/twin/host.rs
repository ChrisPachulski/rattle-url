//! Hosts: names, and IPv4 and IPv6 addresses.

use crate::fault::Fault;
use crate::idna;
use crate::percent::{decode, digit, encode};
use crate::sets::{Set, table};

#[derive(Clone, Copy)]
pub enum Host {
    /// No host, or an empty one.
    Empty,
    Name,
    Ipv4(u32),
    Ipv6([u16; 8]),
}

/// Reads a host and appends it to `out` as a URL writes it.
pub fn parse(out: &mut Vec<u8>, input: &[u8], is_special: bool) -> Result<Host, Fault>
{
    if input.len() == 0 {
        return Ok(Host::Empty);
    }
    if input[0] == b'[' {
        if input[input.len() - 1] != b']' || input.len() < 2 {
            return Err(Fault::Ipv6);
        }
        return match parse_ipv6(&input[1..input.len() - 1]) {
            Some(pieces) => {
                write_ipv6(out, &pieces);
                Ok(Host::Ipv6(pieces))
            }
            None => Err(Fault::Ipv6),
        };
    }
    if !is_special {
        for &x in input {
            if is_forbidden(x) {
                return Err(Fault::DomainCharacter);
            }
        }
        encode(out, input, table(Set::Controls));
        return Ok(Host::Name);
    }
    let start = out.len();
    let is_name = if crate::form::find(input, b'%') < input.len() {
        idna::write_ascii(out, &decode(input, false))
    } else {
        idna::write_ascii(out, input)
    };
    if !is_name {
        return Err(Fault::Idna);
    }
    if out.len() == start {
        return Err(Fault::EmptyHost);
    }
    if ends_in_a_number(&out[start..]) {
        let Some(address) = parse_ipv4(&out[start..]) else {
            return Err(Fault::Ipv4);
        };
        out.truncate(start);
        write_ipv4(out, address);
        return Ok(Host::Ipv4(address));
    }
    Ok(Host::Name)
}

/// The forbidden host code points.
pub fn is_forbidden(x: u8) -> bool {
    x == 0
        || x == 9
        || x == 10
        || x == 13
        || x == b' '
        || x == b'#'
        || x == b'/'
        || x == b':'
        || x == b'<'
        || x == b'>'
        || x == b'?'
        || x == b'@'
        || (x >= b'[' && x <= b'^')
        || x == b'|'
}

/// Where the last label starts, without a dot that ends the name.
fn last_label(name: &[u8]) -> (usize, usize)
{
    let mut end = name.len();
    if end > 0 && name[end - 1] == b'.' {
        end -= 1;
    }
    let mut start = end;
    while start > 0 {
        if name[start - 1] == b'.' {
            return (start, end);
        }
        start -= 1;
    }
    (0, end)
}

/// Whether the last label is a number, which makes the host an IPv4 address or an error.
fn ends_in_a_number(name: &[u8]) -> bool {
    let (start, end) = last_label(name);
    let last = &name[start..end];
    if last.len() == 0 {
        return false;
    }
    let mut digits = true;
    for &x in last {
        if x < b'0' || x > b'9' {
            digits = false;
        }
    }
    if digits {
        return true;
    }
    match ipv4_number(last) {
        Some(_) => true,
        None => false,
    }
}

/// Decimal, octal after `0` or hexadecimal after `0x`. What is past a `u32` becomes 2^32.
fn ipv4_number(text: &[u8]) -> Option<u64>
{
    if text.len() == 0 {
        return None;
    }
    let mut at = 0;
    let mut radix: u64 = 10;
    if text.len() >= 2 && text[0] == b'0' {
        if text[1] == b'x' || text[1] == b'X' {
            at = 2;
            radix = 16;
        } else {
            at = 1;
            radix = 8;
        }
    }
    let mut value: u64 = 0;
    while at < text.len() {
        match digit(text[at]) {
            None => return None,
            Some(d) => {
                let d = d as u64;
                if d >= radix {
                    return None;
                }
                value = value * radix + d;
                if value > 4294967296 {
                    value = 4294967296;
                }
            }
        }
        at += 1;
    }
    Some(value)
}

fn parse_ipv4(name: &[u8]) -> Option<u32> {
    let mut end = name.len();
    if end > 0 && name[end - 1] == b'.' {
        end -= 1;
    }
    let mut start = 0;
    // The numbers before the last one, as the high bytes of the address.
    let mut high: u64 = 0;
    let mut count: u32 = 0;
    let mut at = 0;
    while at < end {
        if name[at] == b'.' {
            if count == 3 {
                return None;
            }
            match ipv4_number(&name[start..at]) {
                Some(n) if n < 256 => high = high * 256 + n,
                _ => return None,
            }
            count += 1;
            start = at + 1;
        }
        at += 1;
    }
    let last = ipv4_number(&name[start..end])?;
    // The last number fills the bytes that the others leave.
    let room: u64 = match count {
        0 => 4294967296,
        1 => 16777216,
        2 => 65536,
        _ => 256,
    };
    if last >= room {
        return None;
    }
    let value = high * room + last;
    if value > 4294967295 {
        return None;
    }
    Some(value as u32)
}

/// Appends `value` in decimal.
pub fn write_decimal(out: &mut Vec<u8>, value: u16)
{
    if value >= 10000 {
        out.push(48 + (value / 10000) as u8);
    }
    if value >= 1000 {
        out.push(48 + (value / 1000 % 10) as u8);
    }
    if value >= 100 {
        out.push(48 + (value / 100 % 10) as u8);
    }
    if value >= 10 {
        out.push(48 + (value / 10 % 10) as u8);
    }
    out.push(48 + (value % 10) as u8);
}

pub fn write_ipv4(out: &mut Vec<u8>, address: u32)
{
    write_part(out, (address / 16777216) as u16);
    write_part(out, (address / 65536 % 256) as u16);
    write_part(out, (address / 256 % 256) as u16);
    write_decimal(out, (address % 256) as u16);
}

/// Appends a number and a dot.
fn write_part(out: &mut Vec<u8>, value: u16)
{
    write_decimal(out, value);
    out.push(b'.');
}

/// Up to four hexadecimal digits from `at`: their value, and where they end.
fn piece(input: &[u8], at: usize) -> (u16, usize)
{
    let mut i = at;
    let mut value: u32 = 0;
    while i < input.len() && i - at < 4 {
        match digit(input[i]) {
            Some(d) => value = value % 4096 * 16 + d as u32 % 16,
            None => return (value as u16, i),
        }
        i += 1;
    }
    (value as u16, i)
}

/// The IPv6 parser of the URL Standard.
pub fn parse_ipv6(input: &[u8]) -> Option<[u16; 8]> {
    let mut pieces = [0u16; 8];
    let mut count = 0;
    // Where `::` stands, or 8.
    let mut gap = 8;
    let mut at = 0;
    if input.len() == 0 {
        return None;
    }
    if input[0] == b':' {
        if input.len() < 2 || input[1] != b':' {
            return None;
        }
        at = 2;
        gap = 0;
    }
    while at < input.len() {
        if count == 8 {
            return None;
        }
        if input[at] == b':' {
            if gap != 8 {
                return None;
            }
            at += 1;
            gap = count;
            continue;
        }
        let (value, end) = piece(input, at);
        if end < input.len() && input[end] == b'.' {
            if end == at || count > 6 {
                return None;
            }
            let (high, low) = trailing_ipv4(&input[at..])?;
            pieces[count] = high;
            pieces[count + 1] = low;
            count += 2;
            break;
        }
        if end < input.len() {
            if input[end] != b':' || end + 1 == input.len() {
                return None;
            }
            at = end + 1;
        } else {
            at = end;
        }
        pieces[count] = value;
        count += 1;
    }
    if gap == 8 {
        return if count == 8 { Some(pieces) } else { None };
    }
    // The gap stands for at least one piece.
    if count == 8 {
        return None;
    }
    // What follows the gap moves to the end.
    let mut out = [0u16; 8];
    let mut i = 0;
    while i < count {
        if i < gap {
            out[i] = pieces[i];
        } else {
            out[8 - count + i] = pieces[i];
        }
        i += 1;
    }
    Some(out)
}

/// The last two pieces, written as an IPv4 address: four numbers without leading zeros.
fn trailing_ipv4(input: &[u8]) -> Option<(u16, u16)> {
    let mut at = 0;
    let first = octet(input, &mut at)?;
    if !dot(input, &mut at) {
        return None;
    }
    let second = octet(input, &mut at)?;
    if !dot(input, &mut at) {
        return None;
    }
    let third = octet(input, &mut at)?;
    if !dot(input, &mut at) {
        return None;
    }
    let fourth = octet(input, &mut at)?;
    if at != input.len() {
        return None;
    }
    Some((first * 256 + second, third * 256 + fourth))
}

fn dot(input: &[u8], at: &mut usize) -> bool
{
    if *at < input.len() && input[*at] == b'.' {
        *at += 1;
        true
    } else {
        false
    }
}

fn octet(input: &[u8], at: &mut usize) -> Option<u16>
{
    let start = *at;
    let mut i = start;
    let mut value: u16 = 0;
    while i < input.len() && input[i] >= b'0' && input[i] <= b'9' {
        // No zero may lead.
        if i > start && value == 0 {
            return None;
        }
        value = value * 10 + (input[i] - b'0') as u16;
        if value > 255 {
            return None;
        }
        i += 1;
    }
    *at = i;
    if i == start { None } else { Some(value) }
}

/// The length of the run of zero pieces from `at`.
fn zeros(pieces: &[u16; 8], at: usize) -> usize
{
    let mut i = at;
    while i < 8 {
        if pieces[i] != 0 {
            return i - at;
        }
        i += 1;
    }
    8 - at
}

/// Lower-case hexadecimal without leading zeros.
fn write_piece(out: &mut Vec<u8>, piece: u16)
{
    if piece >= 4096 {
        out.push(lower_hex((piece / 4096) as u8));
    }
    if piece >= 256 {
        out.push(lower_hex((piece / 256 % 16) as u8));
    }
    if piece >= 16 {
        out.push(lower_hex((piece / 16 % 16) as u8));
    }
    out.push(lower_hex((piece % 16) as u8));
}

fn lower_hex(value: u8) -> u8
{
    if value < 10 { 48 + value } else { 87 + value }
}

/// Appends an address in brackets, with the longest run of zero pieces left out.
pub fn write_ipv6(out: &mut Vec<u8>, pieces: &[u16; 8])
{
    let mut gap = 8;
    let mut longest = 1;
    let mut i = 0;
    while i < 8 {
        let run = zeros(pieces, i);
        if run > longest {
            gap = i;
            longest = run;
        }
        i += 1;
    }
    out.push(b'[');
    let mut at = 0;
    while at < 8 {
        if at == gap {
            out.push(b':');
            if at == 0 {
                out.push(b':');
            }
            at += longest;
        } else {
            write_piece(out, pieces[at]);
            at += 1;
            if at < 8 {
                out.push(b':');
            }
        }
    }
    out.push(b']');
}
