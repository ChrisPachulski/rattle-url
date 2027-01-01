//! Hosts: names, IPv4 and IPv6 addresses.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::error::ParseError;
use crate::idna;
use crate::percent::{self, Set};

/// The host of a URL.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Host<S = String> {
    /// A name. One of a special URL is lower-case ASCII, with punycode for other letters.
    Domain(S),
    Ipv4(Ipv4Addr),
    Ipv6(Ipv6Addr),
}

impl Host<&str> {
    pub fn to_owned(&self) -> Host<String> {
        match self {
            Host::Domain(name) => Host::Domain(name.to_string()),
            Host::Ipv4(ip) => Host::Ipv4(*ip),
            Host::Ipv6(ip) => Host::Ipv6(*ip),
        }
    }
}

impl Host<String> {
    /// The host of a special URL.
    pub fn parse(input: &str) -> Result<Host<String>, ParseError> {
        if let Some(rest) = input.strip_prefix('[') {
            return parse_bracketed(rest);
        }
        let decoded = percent::decode(input.as_bytes());
        let name = idna::to_ascii(decoded.as_slice())?;
        if name.is_empty() {
            return Err(ParseError::EmptyHost);
        }
        if ends_in_a_number(name.as_str()) {
            return Ok(Host::Ipv4(parse_ipv4(name.as_str())?));
        }
        Ok(Host::Domain(name))
    }

    /// The host of any other URL, which is only escaped.
    pub fn parse_opaque(input: &str) -> Result<Host<String>, ParseError> {
        if let Some(rest) = input.strip_prefix('[') {
            return parse_bracketed(rest);
        }
        let refused = |b: &u8| {
            matches!(
                *b,
                0 | b'\t'
                    | b'\n'
                    | b'\r'
                    | b' '
                    | b'#'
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
            )
        };
        if input.as_bytes().iter().any(refused) {
            return Err(ParseError::InvalidDomainCharacter);
        }
        let mut name = String::with_capacity(input.len());
        percent::encode_into(&mut name, input, Set::Controls);
        Ok(Host::Domain(name))
    }
}

impl<S: AsRef<str>> fmt::Display for Host<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Host::Domain(name) => f.write_str(name.as_ref()),
            Host::Ipv4(ip) => fmt::Display::fmt(ip, f),
            Host::Ipv6(ip) => write_ipv6(ip, f),
        }
    }
}

/// Lower-case hexadecimal, with the longest run of zero pieces left out.
fn write_ipv6(ip: &Ipv6Addr, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let pieces: [u16; 8] = ip.segments();
    let (gap_start, gap_end) = longest_zeros(&pieces);
    f.write_str("[")?;
    let mut i = 0;
    while i < 8 {
        if i == gap_start && gap_end > gap_start {
            f.write_str(if i == 0 { "::" } else { ":" })?;
            i = gap_end;
            continue;
        }
        write!(f, "{:x}", pieces[i])?;
        if i < 7 {
            f.write_str(":")?;
        }
        i += 1;
    }
    f.write_str("]")
}

/// The first of the longest runs of two or more zero pieces, or an empty range.
fn longest_zeros(pieces: &[u16; 8]) -> (usize, usize) {
    let mut best = (0, 0);
    let mut start = 0;
    while start < 8 {
        let mut end = start;
        while end < 8 && pieces[end] == 0 {
            end += 1;
        }
        if end - start >= 2 && end - start > best.1 - best.0 {
            best = (start, end);
        }
        start = end + 1;
    }
    best
}

/// Whether the last label is a number, which makes the host an IPv4 address or an error.
fn ends_in_a_number(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    let last = match name.rfind('.') {
        Some(dot) => &name[dot + 1..],
        None => name,
    };
    if last.is_empty() {
        return false;
    }
    last.as_bytes().iter().all(|b| b.is_ascii_digit()) || ipv4_number(last).is_some()
}

/// Decimal, octal after `0` or hexadecimal after `0x`. A number past `u32` is `u64::MAX`.
fn ipv4_number(text: &str) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    let (digits, radix) = if text.starts_with("0x") || text.starts_with("0X") {
        (&text[2..], 16u32)
    } else if text.len() >= 2 && text.starts_with('0') {
        (&text[1..], 8)
    } else {
        (text, 10)
    };
    let mut value: u64 = 0;
    for b in digits.as_bytes() {
        let digit = (*b as char).to_digit(radix)?;
        if value != u64::MAX {
            value = value * u64::from(radix) + u64::from(digit);
            if value > u64::from(u32::MAX) {
                value = u64::MAX;
            }
        }
    }
    Some(value)
}

fn parse_ipv4(name: &str) -> Result<Ipv4Addr, ParseError> {
    let name = name.strip_suffix('.').unwrap_or(name);
    let mut numbers: Vec<u64> = Vec::new();
    for part in name.split('.') {
        match ipv4_number(part) {
            Some(n) if numbers.len() < 4 => numbers.push(n),
            _ => return Err(ParseError::InvalidIpv4Address),
        }
    }
    let last_index = numbers.len() - 1;
    let last = numbers[last_index];
    // The last number fills the bytes that the others leave.
    if last > u64::from(u32::MAX >> (8 * last_index as u32)) {
        return Err(ParseError::InvalidIpv4Address);
    }
    let mut value = last as u32;
    for (i, n) in numbers[..last_index].iter().enumerate() {
        if *n > 255 {
            return Err(ParseError::InvalidIpv4Address);
        }
        value += (*n as u32) << (8 * (3 - i as u32));
    }
    Ok(Ipv4Addr::from(value))
}

/// An IPv6 address, from after its `[`.
fn parse_bracketed(rest: &str) -> Result<Host<String>, ParseError> {
    match rest.strip_suffix(']') {
        Some(inner) => match parse_ipv6(inner.as_bytes()) {
            Some(ip) => Ok(Host::Ipv6(ip)),
            None => Err(ParseError::InvalidIpv6Address),
        },
        None => Err(ParseError::InvalidIpv6Address),
    }
}

fn parse_ipv6(input: &[u8]) -> Option<Ipv6Addr> {
    let len = input.len();
    let mut pieces: [u16; 8] = [0; 8];
    let mut count = 0;
    let mut gap: Option<usize> = None;
    let mut i = 0;
    if len < 2 {
        return None;
    }
    if input[0] == b':' {
        if input[1] != b':' {
            return None;
        }
        i = 2;
        count = 1;
        gap = Some(1);
    }
    while i < len {
        if count == 8 {
            return None;
        }
        if input[i] == b':' {
            if gap.is_some() {
                return None;
            }
            i += 1;
            count += 1;
            gap = Some(count);
            continue;
        }
        let start = i;
        let end = if len < start + 4 { len } else { start + 4 };
        let mut value: u16 = 0;
        while i < end {
            match (input[i] as char).to_digit(16) {
                Some(digit) => {
                    value = value * 16 + digit as u16;
                    i += 1;
                }
                None => break,
            }
        }
        if i < len {
            match input[i] {
                b'.' => {
                    if i == start || count > 6 {
                        return None;
                    }
                    let (high, low) = trailing_ipv4(&input[start..])?;
                    pieces[count] = high;
                    pieces[count + 1] = low;
                    count += 2;
                    break;
                }
                b':' => {
                    i += 1;
                    if i == len {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        pieces[count] = value;
        count += 1;
    }
    match gap {
        Some(gap) => {
            let mut swaps = count - gap;
            let mut to = 7;
            while swaps > 0 {
                pieces.swap(to, gap + swaps - 1);
                swaps -= 1;
                to -= 1;
            }
        }
        None => {
            if count != 8 {
                return None;
            }
        }
    }
    Some(Ipv6Addr::new(
        pieces[0], pieces[1], pieces[2], pieces[3], pieces[4], pieces[5], pieces[6], pieces[7],
    ))
}

/// The last two pieces, written as an IPv4 address: four numbers without leading zeros.
fn trailing_ipv4(input: &[u8]) -> Option<(u16, u16)> {
    let mut numbers: [u16; 4] = [0; 4];
    let mut seen = 0;
    for part in input.split(|b| *b == b'.') {
        if seen == 4 || part.is_empty() || (part.len() > 1 && part[0] == b'0') {
            return None;
        }
        let mut value: u16 = 0;
        for b in part {
            if !b.is_ascii_digit() {
                return None;
            }
            value = value * 10 + u16::from(*b - b'0');
            if value > 255 {
                return None;
            }
        }
        numbers[seen] = value;
        seen += 1;
    }
    if seen != 4 {
        return None;
    }
    Some((numbers[0] * 256 + numbers[1], numbers[2] * 256 + numbers[3]))
}
