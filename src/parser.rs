//! The URL parser of https://url.spec.whatwg.org/, as url 2.5.9 has it.
//!
//! Tabs and newlines mean nothing anywhere in a URL. They are taken out first, so the parser
//! itself works on plain `&str`s.

use std::borrow::Cow;

use crate::Url;
use crate::error::ParseError;
use crate::host::Host;
use crate::percent::{Set, encode_into};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SchemeKind {
    File,
    /// http, https, ws, wss and ftp.
    Special,
    Other,
}

impl SchemeKind {
    pub fn of(scheme: &str) -> SchemeKind {
        match scheme {
            "http" | "https" | "ws" | "wss" | "ftp" => SchemeKind::Special,
            "file" => SchemeKind::File,
            _ => SchemeKind::Other,
        }
    }

    pub fn is_special(self) -> bool {
        self != SchemeKind::Other
    }

    pub fn is_file(self) -> bool {
        self == SchemeKind::File
    }
}

pub fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

/// What the text comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Context {
    Url,
    Setter,
    /// One segment, in which a slash is escaped.
    Segment,
}

/// The text without its tabs and newlines.
pub fn clean(input: &str) -> Cow<'_, str> {
    let ignored = |c: char| matches!(c, '\t' | '\n' | '\r');
    if input.contains(ignored) {
        let kept: String = input.chars().filter(|c| !ignored(*c)).collect();
        Cow::Owned(kept)
    } else {
        Cow::Borrowed(input)
    }
}

/// Splits after the leading slashes, which may be backslashes, and counts them.
fn skip_slashes(input: &str) -> (usize, &str) {
    let count = input
        .as_bytes()
        .iter()
        .take_while(|b| matches!(**b, b'/' | b'\\'))
        .count();
    (count, &input[count..])
}

fn first(input: &str) -> Option<u8> {
    input.as_bytes().first().copied()
}

/// Splits before the first byte that `ends` holds for, which has to be ASCII.
fn split_before<F: Fn(u8) -> bool>(input: &str, ends: F) -> (&str, &str) {
    match input.as_bytes().iter().position(|b| ends(*b)) {
        Some(i) => (&input[..i], &input[i..]),
        None => (input, ""),
    }
}

/// Where the parts of a URL end in the text written so far.
#[derive(Clone, Copy)]
struct Bounds {
    scheme_end: usize,
    username_end: usize,
    host_start: usize,
    host_end: usize,
    path_start: usize,
}

pub struct Parser {
    pub out: String,
    pub context: Context,
}

impl Parser {
    pub fn new(out: String, context: Context) -> Parser {
        Parser { out, context }
    }

    pub fn parse_url(mut self, input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
        let trimmed = input.trim_matches(|c: char| c <= ' ');
        let cleaned = clean(trimmed);
        let input: &str = cleaned.as_ref();
        if let Some(rest) = self.parse_scheme(input) {
            return self.parse_after_scheme(rest, base);
        }
        let Some(base) = base else {
            return Err(ParseError::RelativeUrlWithoutBase);
        };
        if input.starts_with('#') {
            return Ok(self.fragment_only(base, input));
        }
        if base.cannot_be_a_base() {
            return Err(ParseError::RelativeUrlWithCannotBeABaseBase);
        }
        let kind = SchemeKind::of(base.scheme());
        if kind.is_file() {
            self.parse_file(input, Some(base))
        } else {
            self.parse_relative(input, kind, base)
        }
    }

    /// Writes the scheme in lower case and gives what follows its colon.
    pub fn parse_scheme<'i>(&mut self, input: &'i str) -> Option<&'i str> {
        let bytes = input.as_bytes();
        if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
            return None;
        }
        for (i, b) in bytes.iter().enumerate() {
            match *b {
                b'a'..=b'z' | b'0'..=b'9' | b'+' | b'-' | b'.' => self.out.push(*b as char),
                b'A'..=b'Z' => self.out.push(b.to_ascii_lowercase() as char),
                b':' => return Some(&input[i + 1..]),
                _ => {
                    self.out.clear();
                    return None;
                }
            }
        }
        if self.context == Context::Setter {
            return Some("");
        }
        self.out.clear();
        None
    }

    fn parse_after_scheme(mut self, input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
        let scheme_end = self.out.len();
        let kind = SchemeKind::of(self.out.as_str());
        let base = base.filter(|b| b.scheme() == self.out.as_str());
        self.out.push(':');
        match kind {
            SchemeKind::File => {
                self.out.clear();
                self.parse_file(input, base)
            }
            SchemeKind::Special => {
                let (slashes, rest) = skip_slashes(input);
                if let Some(base) = base
                    && slashes < 2
                {
                    self.out.clear();
                    return self.parse_relative(input, kind, base);
                }
                self.parse_authority(rest, kind, scheme_end)
            }
            SchemeKind::Other => self.parse_other(input, scheme_end),
        }
    }

    /// Any scheme that isn't special.
    fn parse_other(mut self, input: &str, scheme_end: usize) -> Result<Url, ParseError> {
        if let Some(rest) = input.strip_prefix("//") {
            return self.parse_authority(rest, SchemeKind::Other, scheme_end);
        }
        let path_start = self.out.len();
        let rest = match input.strip_prefix('/') {
            Some(rest) => {
                self.out.push('/');
                self.parse_path(SchemeKind::Other, path_start, rest)
            }
            None => self.parse_opaque_path(input),
        };
        let bounds = Bounds {
            scheme_end,
            username_end: path_start,
            host_start: path_start,
            host_end: path_start,
            path_start,
        };
        Ok(self.finish(SchemeKind::Other, bounds, None, None, rest))
    }

    fn parse_file(mut self, input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
        let kind = SchemeKind::File;
        let start = "file://".len();
        let (slashes, _) = skip_slashes(input);
        if slashes >= 2 {
            self.out.push_str("file://");
            let (host, rest) = self.parse_file_host(&input[2..])?;
            let host_end = self.out.len();
            let rest = if host.is_some() {
                self.parse_path_start(kind, rest)
            } else {
                self.out.push('/');
                self.parse_path(kind, host_end, rest)
            };
            return Ok(self.file_url(host_end, host, rest));
        }
        if slashes == 1 {
            self.out.push_str("file://");
            let mut host = None;
            if !has_drive_letter(&input[1..])
                && let Some(base) = base
            {
                let first_segment = base.path_segments().and_then(|mut s| s.next()).unwrap_or("");
                if is_normal_drive_letter(first_segment) {
                    self.out.push('/');
                    self.out.push_str(first_segment);
                } else if let Some(name) = base.host_str() {
                    self.out.push_str(name);
                    host = base.host_owned();
                }
            }
            let host_end = if host.is_some() { self.out.len() } else { start };
            let rest = self.parse_path(kind, host_end, input);
            return Ok(self.file_url(host_end, host, rest));
        }
        let Some(base) = base else {
            self.out.push_str("file:///");
            let rest = self.parse_path(kind, start, input);
            return Ok(self.file_url(start, None, rest));
        };
        match first(input) {
            None => return Ok(self.same_document(base)),
            Some(b'?') => return Ok(self.query_only(base, kind, input)),
            Some(b'#') => return Ok(self.fragment_only(base, input)),
            _ => {}
        }
        if has_drive_letter(input) {
            self.out.push_str("file:///");
            let rest = self.parse_path(kind, start, input);
            return Ok(self.file_url(start, None, rest));
        }
        self.out.push_str(base.before_query());
        let bounds = bounds_of(base);
        self.shorten_path(kind, bounds.path_start);
        let rest = self.parse_path(kind, bounds.path_start, input);
        Ok(self.finish(kind, bounds, base.host_owned(), base.port(), rest))
    }

    fn file_url(self, host_end: usize, host: Option<Host<String>>, rest: &str) -> Url {
        let host_start = "file://".len();
        let bounds = Bounds {
            scheme_end: "file".len(),
            username_end: host_start,
            host_start,
            host_end,
            path_start: host_end,
        };
        self.with_query_and_fragment(SchemeKind::File, bounds, host, None, rest)
    }

    /// The base without its fragment.
    fn same_document(mut self, base: &Url) -> Url {
        self.out.push_str(base.before_fragment());
        base.with_text(self.out, base.query_start(), None)
    }

    fn query_only(mut self, base: &Url, kind: SchemeKind, input: &str) -> Url {
        self.out.push_str(base.before_query());
        let (query_start, fragment_start) = self.parse_query_and_fragment(kind, input);
        base.with_text(self.out, query_start, fragment_start)
    }

    /// The base with another fragment, which starts with `#`.
    fn fragment_only(mut self, base: &Url, input: &str) -> Url {
        self.out.push_str(base.before_fragment());
        let fragment_start = self.out.len();
        self.out.push('#');
        self.parse_fragment(&input[1..]);
        base.with_text(self.out, base.query_start(), Some(fragment_start))
    }

    fn parse_relative(
        mut self,
        input: &str,
        kind: SchemeKind,
        base: &Url,
    ) -> Result<Url, ParseError> {
        let bounds = bounds_of(base);
        match first(input) {
            None => return Ok(self.same_document(base)),
            Some(b'?') => return Ok(self.query_only(base, kind, input)),
            Some(b'#') => return Ok(self.fragment_only(base, input)),
            _ => {}
        }
        let (slashes, after_slashes) = skip_slashes(input);
        if slashes >= 2 {
            self.out.push_str(base.scheme());
            self.out.push(':');
            let rest = input.strip_prefix("//").unwrap_or(after_slashes);
            return self.parse_authority(rest, kind, bounds.scheme_end);
        }
        let rest = if slashes == 1 {
            self.out.push_str(&base.as_str()[..bounds.path_start]);
            self.out.push('/');
            &input[1..]
        } else {
            self.out.push_str(base.before_query());
            self.pop_path(kind, bounds.path_start);
            if self.out.len() == bounds.path_start {
                self.out.push('/');
            }
            input
        };
        let rest = self.parse_path(kind, bounds.path_start, rest);
        Ok(self.finish(kind, bounds, base.host_owned(), base.port(), rest))
    }

    /// Everything after `scheme://`. The scheme and its colon are written.
    fn parse_authority(
        mut self,
        input: &str,
        kind: SchemeKind,
        scheme_end: usize,
    ) -> Result<Url, ParseError> {
        self.out.push_str("//");
        let authority_start = self.out.len();
        let (username_end, rest) = self.parse_userinfo(input, kind)?;
        let host_start = self.out.len();
        let (host, rest) = parse_host(rest, kind)?;
        let empty = match &host {
            Host::Domain(name) => name.is_empty(),
            _ => false,
        };
        if empty && (kind.is_special() || rest.starts_with(':') || host_start != authority_start) {
            return Err(ParseError::EmptyHost);
        }
        self.push_host(&host);
        let host_end = self.out.len();
        let mut port = None;
        let mut rest = rest;
        if let Some(after_colon) = rest.strip_prefix(':') {
            let default = default_port(&self.out.as_str()[..scheme_end]);
            (port, rest) = parse_port(after_colon, default)?;
            if let Some(port) = port {
                self.out.push(':');
                self.out.push_str(port.to_string().as_str());
            }
        }
        let path_start = self.out.len();
        let rest = self.parse_path_start(kind, rest);
        let bounds = Bounds {
            scheme_end,
            username_end,
            host_start,
            host_end,
            path_start,
        };
        let host = if empty { None } else { Some(host) };
        Ok(self.finish(kind, bounds, host, port, rest))
    }

    fn push_host(&mut self, host: &Host<String>) {
        match host {
            Host::Domain(name) => self.out.push_str(name.as_str()),
            other => self.out.push_str(other.to_string().as_str()),
        }
    }

    /// Writes the user's name and password, and gives where the name ends and what follows the
    /// last `@`.
    fn parse_userinfo<'i>(
        &mut self,
        input: &'i str,
        kind: SchemeKind,
    ) -> Result<(usize, &'i str), ParseError> {
        let ends = |b: u8| matches!(b, b'/' | b'?' | b'#') || (b == b'\\' && kind.is_special());
        let (authority, _) = split_before(input, ends);
        let Some(at) = authority.rfind('@') else {
            return Ok((self.out.len(), input));
        };
        let rest = &input[at + 1..];
        if at == 0 {
            return match first(rest) {
                Some(b) if ends(b) => Err(ParseError::EmptyHost),
                _ => Ok((self.out.len(), rest)),
            };
        }
        let (name, password) = match authority[..at].find(':') {
            Some(colon) => (&authority[..colon], &authority[colon + 1..at]),
            None => (&authority[..at], ""),
        };
        encode_into(&mut self.out, name, Set::Userinfo);
        let username_end = self.out.len();
        if !password.is_empty() {
            self.out.push(':');
            encode_into(&mut self.out, password, Set::Userinfo);
        }
        if !(name.is_empty() && password.is_empty()) {
            self.out.push('@');
        }
        Ok((username_end, rest))
    }

    /// The host after `file://`. `localhost` is the same as none.
    fn parse_file_host<'i>(
        &mut self,
        input: &'i str,
    ) -> Result<(Option<Host<String>>, &'i str), ParseError> {
        let (text, rest) = split_before(input, |b| matches!(b, b'/' | b'\\' | b'?' | b'#'));
        if is_drive_letter(text) {
            return Ok((None, input));
        }
        if text.is_empty() {
            return Ok((None, rest));
        }
        let host = Host::parse(text)?;
        if let Host::Domain(name) = &host
            && name.as_str() == "localhost"
        {
            return Ok((None, rest));
        }
        self.push_host(&host);
        Ok((Some(host), rest))
    }

    /// The path after an authority.
    pub fn parse_path_start<'i>(&mut self, kind: SchemeKind, input: &'i str) -> &'i str {
        let path_start = self.out.len();
        let next = first(input);
        if kind.is_special() {
            // The path of a special URL is never empty.
            let mut rest = input;
            if !self.out.ends_with('/') {
                self.out.push('/');
                if matches!(next, Some(b'/' | b'\\')) {
                    rest = &input[1..];
                }
            }
            return self.parse_path(kind, path_start, rest);
        }
        match next {
            Some(b'?' | b'#') => return input,
            Some(b'/') | None => {}
            Some(_) => self.out.push('/'),
        }
        self.parse_path(kind, path_start, input)
    }

    /// Writes a path's segments up to the query or fragment, and resolves the dotted ones.
    pub fn parse_path<'i>(
        &mut self,
        kind: SchemeKind,
        path_start: usize,
        input: &'i str,
    ) -> &'i str {
        let context = self.context;
        let ends = |b: u8| match b {
            b'/' => context != Context::Segment,
            b'\\' => context != Context::Segment && kind.is_special(),
            b'?' | b'#' => context == Context::Url,
            _ => false,
        };
        let set = match (context, kind.is_special()) {
            (Context::Segment, true) => Set::SpecialPathSegment,
            (Context::Segment, false) => Set::PathSegment,
            _ => Set::Path,
        };
        let mut rest = input;
        loop {
            let mut segment_start = self.out.len();
            let (segment, after) = split_before(rest, ends);
            // A drive letter that the base's path ends with is a directory.
            if kind.is_file()
                && !segment.is_empty()
                && segment_start > path_start
                && is_normal_drive_letter(&self.out.as_str()[path_start + 1..])
            {
                self.out.push('/');
                segment_start += 1;
            }
            encode_into(&mut self.out, segment, set);
            let slash = matches!(first(after), Some(b'/' | b'\\'));
            rest = after;
            if slash {
                self.out.push('/');
                rest = &after[1..];
            }
            self.resolve_segment(kind, path_start, segment_start, slash);
            if !slash {
                break;
            }
        }
        if kind.is_file() {
            let path = self.out.split_off(path_start);
            self.out.push('/');
            self.out.push_str(path.trim_start_matches('/'));
        }
        rest
    }

    /// Applies the segment that starts at `segment_start` if it is `.`, `..` or a drive letter.
    fn resolve_segment(
        &mut self,
        kind: SchemeKind,
        path_start: usize,
        segment_start: usize,
        slash: bool,
    ) {
        let segment_end = self.out.len() - usize::from(slash);
        let segment = &self.out.as_str()[segment_start..segment_end];
        match dots(segment) {
            2 => {
                self.out.truncate(segment_start);
                if self.out.ends_with('/') && last_slash_can_go(self.out.as_str(), path_start) {
                    self.out.pop();
                }
                self.shorten_path(kind, path_start);
                if slash && !self.out.ends_with('/') {
                    self.out.push('/');
                }
            }
            1 => {
                self.out.truncate(segment_start);
                if !self.out.ends_with('/') {
                    self.out.push('/');
                }
            }
            _ => {
                if kind.is_file()
                    && segment_start == path_start + 1
                    && is_drive_letter(segment)
                {
                    let letter = segment.as_bytes()[0] as char;
                    self.out.truncate(segment_start);
                    self.out.push(letter);
                    self.out.push(':');
                    if slash {
                        self.out.push('/');
                    }
                }
            }
        }
    }

    fn shorten_path(&mut self, kind: SchemeKind, path_start: usize) {
        if self.out.len() == path_start
            || (kind.is_file() && is_normal_drive_letter(&self.out.as_str()[path_start..]))
        {
            return;
        }
        self.pop_path(kind, path_start);
    }

    /// Removes what follows the path's last slash.
    fn pop_path(&mut self, kind: SchemeKind, path_start: usize) {
        if self.out.len() <= path_start {
            return;
        }
        let slash = self.out.as_str()[path_start..]
            .rfind('/')
            .expect("a path has a slash");
        let segment_start = path_start + slash + 1;
        if !(kind.is_file() && is_normal_drive_letter(&self.out.as_str()[segment_start..])) {
            self.out.truncate(segment_start);
        }
    }

    pub fn parse_opaque_path<'i>(&mut self, input: &'i str) -> &'i str {
        let in_url = self.context == Context::Url;
        let (path, rest) = split_before(input, |b| in_url && matches!(b, b'?' | b'#'));
        encode_into(&mut self.out, path, Set::Controls);
        rest
    }

    fn finish(
        mut self,
        kind: SchemeKind,
        bounds: Bounds,
        host: Option<Host<String>>,
        port: Option<u16>,
        rest: &str,
    ) -> Url {
        let mut bounds = bounds;
        let after_colon = bounds.scheme_end + 1;
        // Without an authority, a path that starts with `//` is written after `/.`, or it would
        // read as one.
        if bounds.path_start == after_colon {
            if self.out.as_str()[after_colon..].starts_with("//") {
                self.out.insert_str(after_colon, "/.");
                bounds.path_start += 2;
            }
        } else if bounds.path_start == after_colon + 2
            && &self.out.as_str()[after_colon..bounds.path_start] == "/."
            && self.out.as_bytes().get(bounds.path_start + 1).copied() != Some(b'/')
        {
            let path = self.out.split_off(bounds.path_start);
            self.out.truncate(after_colon);
            self.out.push_str(path.as_str());
            bounds.path_start -= 2;
        }
        self.with_query_and_fragment(kind, bounds, host, port, rest)
    }

    fn with_query_and_fragment(
        mut self,
        kind: SchemeKind,
        bounds: Bounds,
        host: Option<Host<String>>,
        port: Option<u16>,
        rest: &str,
    ) -> Url {
        let (query_start, fragment_start) = self.parse_query_and_fragment(kind, rest);
        Url::from_parts(
            self.out,
            bounds.scheme_end,
            bounds.username_end,
            bounds.host_start,
            bounds.host_end,
            host,
            port,
            bounds.path_start,
            query_start,
            fragment_start,
        )
    }

    /// Writes what starts with `?` or `#`, if anything, and gives where each part starts.
    fn parse_query_and_fragment(
        &mut self,
        kind: SchemeKind,
        input: &str,
    ) -> (Option<usize>, Option<usize>) {
        let mut query_start = None;
        let mut rest = input;
        if let Some(after) = input.strip_prefix('?') {
            query_start = Some(self.out.len());
            self.out.push('?');
            let (query, fragment) = split_before(after, |b| b == b'#');
            self.parse_query(kind, query);
            rest = fragment;
        }
        let Some(fragment) = rest.strip_prefix('#') else {
            return (query_start, None);
        };
        let fragment_start = self.out.len();
        self.out.push('#');
        self.parse_fragment(fragment);
        (query_start, Some(fragment_start))
    }

    pub fn parse_query(&mut self, kind: SchemeKind, query: &str) {
        let set = if kind.is_special() {
            Set::SpecialQuery
        } else {
            Set::Query
        };
        encode_into(&mut self.out, query, set);
    }

    pub fn parse_fragment(&mut self, fragment: &str) {
        encode_into(&mut self.out, fragment, Set::Fragment);
    }
}

fn bounds_of(url: &Url) -> Bounds {
    let (scheme_end, username_end, host_start, host_end, path_start) = url.bounds();
    Bounds {
        scheme_end,
        username_end,
        host_start,
        host_end,
        path_start,
    }
}

/// The host of any URL but a file's.
fn parse_host(input: &str, kind: SchemeKind) -> Result<(Host<String>, &str), ParseError> {
    let mut brackets = false;
    let mut end = input.len();
    for (i, b) in input.as_bytes().iter().enumerate() {
        match *b {
            b'[' => brackets = true,
            b']' => brackets = false,
            b':' if !brackets => {
                end = i;
                break;
            }
            b'/' | b'?' | b'#' => {
                end = i;
                break;
            }
            b'\\' if kind.is_special() => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    let (text, rest) = (&input[..end], &input[end..]);
    if !kind.is_special() {
        return Ok((Host::parse_opaque(text)?, rest));
    }
    if text.is_empty() {
        return Err(ParseError::EmptyHost);
    }
    Ok((Host::parse(text)?, rest))
}

/// The port after a colon, or `None` for the scheme's own or an empty one.
fn parse_port(input: &str, default: Option<u16>) -> Result<(Option<u16>, &str), ParseError> {
    let (digits, rest) = split_before(input, |b| !b.is_ascii_digit());
    let mut port: u32 = 0;
    for b in digits.as_bytes() {
        port = port * 10 + u32::from(*b - b'0');
        if port > 65535 {
            return Err(ParseError::InvalidPort);
        }
    }
    match first(rest) {
        None | Some(b'/' | b'?' | b'#') => {}
        // Only a scheme with a port of its own is special here.
        Some(b'\\') if default.is_some() => {}
        Some(_) => return Err(ParseError::InvalidPort),
    }
    let port = Some(port as u16);
    if digits.is_empty() || port == default {
        return Ok((None, rest));
    }
    Ok((port, rest))
}

/// 1 for `.`, 2 for `..`, also with escaped dots, and 0 for any other segment.
fn dots(segment: &str) -> usize {
    match segment {
        "." | "%2e" | "%2E" => 1,
        ".." | "%2e%2e" | "%2e%2E" | "%2E%2e" | "%2E%2E" | "%2e." | "%2E." | ".%2e" | ".%2E" => 2,
        _ => 0,
    }
}

/// Whether the slash that `text` ends with may go: it isn't the path's first, nor a drive's.
fn last_slash_can_go(text: &str, path_start: usize) -> bool {
    let last = text.len() - 1;
    if last <= path_start {
        return false;
    }
    match text[path_start..last].rfind('/') {
        Some(slash) => !has_drive_letter(&text[path_start + slash + 1..]),
        None => false,
    }
}

/// `c:` or `c|`.
fn is_drive_letter(segment: &str) -> bool {
    segment.len() == 2 && has_drive_letter(segment)
}

fn is_normal_drive_letter(segment: &str) -> bool {
    is_drive_letter(segment) && segment.as_bytes()[1] == b':'
}

/// Whether the text starts with a drive letter that ends there or before the next part.
fn has_drive_letter(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && matches!(bytes[1], b':' | b'|')
        && (bytes.len() == 2 || matches!(bytes[2], b'/' | b'\\' | b'?' | b'#'))
}
