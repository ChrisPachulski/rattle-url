//! The URL parser of https://url.spec.whatwg.org/.


use crate::fault::Fault;
use crate::host::{self, Host};
use crate::path::{mark, parse_opaque, parse_path, parse_path_start, shorten};
use crate::percent::encode;
use crate::sets::{Set, table};
use crate::text::{
    Kind, append, at, default_port, has_breaks, is_drive, is_file, is_letter, is_slash, is_special, kind_of, part, same,
    starts_with_drive, trim, without_breaks,
};
use crate::url::{Head, Url, push_credentials, push_port};

/// Reads a URL, which may be relative to `base`.
pub fn parse(input: &[u8], base: Option<&Url>) -> Result<Url, Fault> {
    let trimmed = trim(input);
    if has_breaks(trimmed) {
        let cleaned = without_breaks(trimmed);
        return parse_clean(&cleaned, base);
    }
    parse_clean(trimmed, base)
}

/// The length of the scheme that `input` starts with, before its colon. With `may_end`, the end of
/// the text will do for the colon.
pub fn scheme_length(input: &[u8], may_end: bool) -> Option<usize>
{
    if input.len() == 0 || !is_letter(input[0]) {
        return None;
    }
    let mut i = 1;
    while i < input.len() {
        let x = input[i];
        if x == b':' {
            return Some(i);
        }
        if !(is_letter(x) || (x >= b'0' && x <= b'9') || x == b'+' || x == b'-' || x == b'.') {
            return None;
        }
        i += 1;
    }
    if may_end { Some(i) } else { None }
}

/// `input` in lower case. What isn't ASCII loses its high bit, and a scheme has none of that.
pub fn lower(input: &[u8]) -> Vec<u8>
{
    let mut out = Vec::with_capacity(input.len() + 16);
    push_lower(&mut out, input);
    out
}

fn push_lower(out: &mut Vec<u8>, input: &[u8])
{
    for &x in input {
        out.push(if x >= b'A' && x <= b'Z' { x + 32 } else { x % 128 });
    }
}

fn parse_clean(input: &[u8], base: Option<&Url>) -> Result<Url, Fault> {
    if let Some(end) = scheme_length(input, false) {
        let mut out = Vec::with_capacity(input.len() + 16);
        push_lower(&mut out, &input[..end]);
        let kind = kind_of(&out);
        let base = match base {
            Some(base) if same(base.scheme_bytes(), &out) => Some(base),
            _ => None,
        };
        if end < input.len() {
            return parse_after_scheme(out, kind, &input[end + 1..], base);
        }
        return Err(Fault::NoBase);
    }
    let Some(base) = base else {
        return Err(Fault::NoBase);
    };
    if input.len() > 0 && input[0] == b'#' {
        return Ok(with_fragment(base, input));
    }
    if base.is_opaque() {
        return Err(Fault::OpaqueBase);
    }
    let kind = base.kind();
    if is_file(kind) { parse_file(input, Some(base)) } else { parse_relative(input, kind, base) }
}

/// How many slashes `input` starts with. In a special URL a backslash is one too.
fn slashes(input: &[u8], kind: Kind) -> usize
{
    let mut i = 0;
    while i < input.len() && is_slash(input[i], kind) {
        i += 1;
    }
    i
}

/// `out` is the scheme. `base` is there only if its scheme is the same.
fn parse_after_scheme(out: Vec<u8>, kind: Kind, input: &[u8], base: Option<&Url>) -> Result<Url, Fault>
{
    let mut out = out;
    let scheme_end = out.len();
    out.push(b':');
    match kind {
        Kind::File => parse_file(input, base),
        Kind::Web => {
            let count = slashes(input, kind);
            if count < 2 {
                if let Some(base) = base {
                    return parse_relative(input, kind, base);
                }
            }
            parse_authority(out, scheme_end, kind, &input[count..])
        }
        Kind::Other => {
            if at(input, 0) == b'/' && at(input, 1) == b'/' {
                return parse_authority(out, scheme_end, kind, &input[2..]);
            }
            let start = out.len();
            let mut path_start = start;
            let end = if at(input, 0) == b'/' {
                let end = parse_path_start(&mut out, kind, input, true);
                path_start = mark(&mut out, start);
                end
            } else {
                parse_opaque(&mut out, input, true)
            };
            let head = Head {
                scheme_end,
                username_end: start,
                host_start: start,
                host_end: start,
                host: Host::Empty,
                port: None,
            };
            Ok(finish(out, head, path_start, kind, &input[end..]))
        }
    }
}

/// Adds the query and the fragment that `input` starts with.
fn finish(out: Vec<u8>, head: Head, path_start: usize, kind: Kind, input: &[u8]) -> Url
{
    let mut out = out;
    let path_end = out.len();
    let mut rest = input;
    if rest.len() > 0 && rest[0] == b'?' {
        let end = crate::form::find(rest, b'#');
        let set = if is_special(kind) { Set::SpecialQuery } else { Set::Query };
        out.push(b'?');
        encode(&mut out, &rest[1..max(1, end)], table(set));
        rest = &rest[end..];
    }
    let query_end = out.len();
    if rest.len() > 0 {
        out.push(b'#');
        encode(&mut out, &rest[1..], table(Set::Fragment));
    }
    Url {
        text: out,
        scheme_end: head.scheme_end,
        username_end: head.username_end,
        host_start: head.host_start,
        host_end: head.host_end,
        path_start,
        path_end,
        query_end,
        host: head.host,
        port: head.port,
    }
}

fn max(a: usize, b: usize) -> usize
{
    if a < b { b } else { a }
}

/// The base with another fragment. `input` starts with `#`.
fn with_fragment(base: &Url, input: &[u8]) -> Url {
    let mut url = base.copy();
    url.set_fragment(if input.len() > 0 { Some(&input[1..]) } else { None });
    url
}

/// The base with another query, which may be empty or missing, and another fragment.
fn with_query(base: &Url, kind: Kind, input: &[u8]) -> Url {
    let out = part(&base.text, 0, base.path_end);
    finish(out, base.head(), base.path_start, kind, input)
}

/// A URL with the base's scheme and, as far as `input` doesn't replace them, its parts.
fn parse_relative(input: &[u8], kind: Kind, base: &Url) -> Result<Url, Fault> {
    if input.len() == 0 {
        return Ok(with_fragment(base, input));
    }
    if input[0] == b'#' {
        return Ok(with_fragment(base, input));
    }
    if input[0] == b'?' {
        return Ok(with_query(base, kind, input));
    }
    let count = slashes(input, kind);
    if count >= 2 {
        let end = base.scheme_end;
        let out = part(&base.text, 0, end + 1);
        // Only a special URL may have more slashes before its host.
        let skipped = if is_special(kind) { count } else { 2 };
        return parse_authority(out, end, kind, &input[skipped..]);
    }
    Ok(parse_relative_path(input, kind, base, count == 0))
}

/// The base with another path. `keeps` says that the new one is relative to the old one.
fn parse_relative_path(input: &[u8], kind: Kind, base: &Url, keeps: bool) -> Url {
    let start = base.head_end();
    let mut out = part(&base.text, 0, start);
    if keeps {
        append(&mut out, &base.text, base.path_start, base.path_end);
        shorten(&mut out, start, kind);
    }
    let end = if keeps {
        parse_path(&mut out, start, kind, input, true)
    } else {
        parse_path_start(&mut out, kind, input, true)
    };
    let mut path_start = start;
    if !base.has_authority() {
        path_start = mark(&mut out, start);
    }
    finish(out, base.head(), path_start, kind, &input[end..])
}

/// What follows `file:`, or a relative URL whose base is a file.
fn parse_file(input: &[u8], base: Option<&Url>) -> Result<Url, Fault> {
    let kind = Kind::File;
    let count = slashes(input, kind);
    if count >= 2 {
        return parse_file_host(&input[2..]);
    }
    if let Some(base) = base {
        if input.len() == 0 || input[0] == b'#' {
            return Ok(with_fragment(base, input));
        }
        if input[0] == b'?' {
            return Ok(with_query(base, kind, input));
        }
        // A drive letter replaces the path, and so does a slash, but for the base's drive.
        let start = base.head_end();
        let mut out = part(&base.text, 0, start);
        if count == 0 {
            if !starts_with_drive(input) {
                append(&mut out, &base.text, base.path_start, base.path_end);
                shorten(&mut out, start, kind);
            }
        } else if !starts_with_drive(&input[1..]) {
            let path = &base.text[base.path_start..base.path_end];
            if path.len() >= 3
                && path[0] == b'/'
                && is_letter(path[1])
                && path[2] == b':'
                && (path.len() == 3 || path[3] == b'/')
            {
                append(&mut out, path, 0, 3);
            }
        }
        let end = count + parse_path(&mut out, start, kind, &input[count..], true);
        return Ok(finish(out, base.head(), start, kind, &input[end..]));
    }
    let mut out = b"file://".to_vec();
    let end = count + parse_path(&mut out, 7, kind, &input[count..], true);
    Ok(finish(out, file_head(7, Host::Empty), 7, kind, &input[end..]))
}

/// The parts of a file URL whose host ends at `host_end`.
fn file_head(host_end: usize, host: Host) -> Head
{
    Head { scheme_end: 4, username_end: 7, host_start: 7, host_end, host, port: None }
}

/// What follows `file://`.
fn parse_file_host(input: &[u8]) -> Result<Url, Fault> {
    let kind = Kind::File;
    let mut out = b"file://".to_vec();
    let end = authority_end(input, kind);
    let text = &input[..end];
    if is_drive(text) {
        let path_end = parse_path(&mut out, 7, kind, input, true);
        return Ok(finish(out, file_head(7, Host::Empty), 7, kind, &input[path_end..]));
    }
    let mut host = Host::Empty;
    if end > 0 {
        host = host::parse(&mut out, text, true)?;
        if same(&out, b"file://localhost") {
            out.truncate(7);
            host = Host::Empty;
        }
    }
    let host_end = out.len();
    let rest = &input[end..];
    let path_end = parse_path_start(&mut out, kind, rest, true);
    Ok(finish(out, file_head(host_end, host), host_end, kind, &rest[path_end..]))
}

/// Where the user, host and port end.
fn authority_end(input: &[u8], kind: Kind) -> usize
{
    let mut i = 0;
    while i < input.len() {
        let x = input[i];
        if is_slash(x, kind) || x == b'?' || x == b'#' {
            return i;
        }
        i += 1;
    }
    i
}

/// The place after the last `@`, or 0.
fn after_user(input: &[u8]) -> usize
{
    let mut i = input.len();
    while i > 0 {
        if input[i - 1] == b'@' {
            return i;
        }
        i -= 1;
    }
    0
}

/// The colon before a port, which isn't in brackets, or the end.
pub fn port_colon(input: &[u8]) -> usize
{
    let mut i = 0;
    let mut in_brackets = false;
    while i < input.len() {
        let x = input[i];
        if x == b':' && !in_brackets {
            return i;
        }
        if x == b'[' {
            in_brackets = true;
        }
        if x == b']' {
            in_brackets = false;
        }
        i += 1;
    }
    i
}

/// A port's digits. `None` is the scheme's own port, or no digits.
fn parse_port(input: &[u8], default: Option<u16>) -> Result<Option<u16>, Fault> {
    if input.len() == 0 {
        return Ok(None);
    }
    let mut value: u32 = 0;
    for &x in input {
        if x < b'0' || x > b'9' {
            return Err(Fault::Port);
        }
        value = value * 10 + (x - b'0') as u32;
        if value > 65535 {
            return Err(Fault::Port);
        }
    }
    let port = value as u16;
    match default {
        Some(own) if own == port => Ok(None),
        _ => Ok(Some(port)),
    }
}

/// What follows `//`. `out` is the scheme and its colon.
fn parse_authority(out: Vec<u8>, scheme_end: usize, kind: Kind, input: &[u8]) -> Result<Url, Fault>
{
    let mut out = out;
    out.push(b'/');
    out.push(b'/');
    let end = authority_end(input, kind);
    let authority = &input[..end];
    let user_end = after_user(authority);
    let mut username_end = out.len();
    if user_end > 0 {
        if user_end == end {
            return Err(Fault::EmptyHost);
        }
        let user = &authority[..user_end - 1];
        let colon = crate::form::find(user, b':');
        let password = if colon < user.len() { &user[colon + 1..] } else { &user[colon..] };
        username_end = push_credentials(&mut out, &user[..colon], password);
    }
    let host_start = out.len();
    let host_and_port = &authority[user_end..];
    let colon = port_colon(host_and_port);
    let has_port = colon < host_and_port.len();
    if colon == 0 && (has_port || is_special(kind)) {
        return Err(Fault::EmptyHost);
    }
    let host = host::parse(&mut out, &host_and_port[..colon], is_special(kind))?;
    let host_end = out.len();
    let mut port = None;
    if has_port {
        port = parse_port(&host_and_port[colon + 1..], default_port(&out[..scheme_end]))?;
        push_port(&mut out, port);
    }
    let path_start = out.len();
    let rest = &input[end..];
    let path_end = parse_path_start(&mut out, kind, rest, true);
    let head = Head { scheme_end, username_end, host_start, host_end, host, port };
    Ok(finish(out, head, path_start, kind, &rest[path_end..]))
}
