//! URLs without dependencies: `url::Url` 2.5.9, which reqwest re-exports as `reqwest::Url`,
//! with its names and results.
//!
//! Non-ASCII host names are handled for the letters in [`idna`]'s table and refused otherwise.

mod error;
pub mod form;
mod host;
pub mod idna;
mod origin;
mod parser;
pub mod percent;
mod segments;
mod tables;
#[cfg(test)]
mod tests;

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::net::IpAddr;

pub use error::ParseError;
pub use form::QueryPairs;
pub use host::Host;
pub use origin::Origin;
pub use segments::PathSegmentsMut;

use parser::{Context, Parser, SchemeKind, clean, default_port};
use percent::{Set, encode_into};

/// A parsed URL. It is one string, and where its parts start and end:
/// `scheme://username:password@host:port/path?query#fragment`.
#[derive(Clone)]
pub struct Url {
    text: String,
    /// Before the `:`.
    scheme_end: usize,
    /// Before the `:` of a password or the `@`.
    username_end: usize,
    host_start: usize,
    host_end: usize,
    host: Option<Host<()>>,
    port: Option<u16>,
    path_start: usize,
    /// At the `?`.
    query_start: Option<usize>,
    /// At the `#`.
    fragment_start: Option<usize>,
}

fn without_name(host: Host<String>) -> Host<()> {
    match host {
        Host::Domain(_) => Host::Domain(()),
        Host::Ipv4(ip) => Host::Ipv4(ip),
        Host::Ipv6(ip) => Host::Ipv6(ip),
    }
}

impl Url {
    pub fn parse(input: &str) -> Result<Url, ParseError> {
        Parser::new(String::with_capacity(input.len() + 1), Context::Url).parse_url(input, None)
    }

    /// Parses `input`, which may be relative, with this URL as its base.
    pub fn join(&self, input: &str) -> Result<Url, ParseError> {
        let room = self.text.len() + input.len() + 1;
        Parser::new(String::with_capacity(room), Context::Url).parse_url(input, Some(self))
    }

    /// Parses `input` and adds `pairs` to its query.
    pub fn parse_with_params<I, K, V>(input: &str, pairs: I) -> Result<Url, ParseError>
    where
        I: IntoIterator,
        I::Item: Borrow<(K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut url = Url::parse(input)?;
        url.query_pairs_mut().extend_pairs(pairs);
        Ok(url)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_parts(
        text: String,
        scheme_end: usize,
        username_end: usize,
        host_start: usize,
        host_end: usize,
        host: Option<Host<String>>,
        port: Option<u16>,
        path_start: usize,
        query_start: Option<usize>,
        fragment_start: Option<usize>,
    ) -> Url {
        Url {
            text,
            scheme_end,
            username_end,
            host_start,
            host_end,
            host: host.map(without_name),
            port,
            path_start,
            query_start,
            fragment_start,
        }
    }

    /// This URL with another query and fragment, which `text` has.
    pub(crate) fn with_text(
        &self,
        text: String,
        query_start: Option<usize>,
        fragment_start: Option<usize>,
    ) -> Url {
        Url {
            text,
            scheme_end: self.scheme_end,
            username_end: self.username_end,
            host_start: self.host_start,
            host_end: self.host_end,
            host: self.host.clone(),
            port: self.port,
            path_start: self.path_start,
            query_start,
            fragment_start,
        }
    }

    pub(crate) fn bounds(&self) -> (usize, usize, usize, usize, usize) {
        (
            self.scheme_end,
            self.username_end,
            self.host_start,
            self.host_end,
            self.path_start,
        )
    }

    pub(crate) fn query_start(&self) -> Option<usize> {
        self.query_start
    }

    pub(crate) fn before_fragment(&self) -> &str {
        match self.fragment_start {
            Some(i) => &self.text[..i],
            None => self.text.as_str(),
        }
    }

    pub(crate) fn before_query(&self) -> &str {
        &self.text[..self.path_end()]
    }

    fn path_end(&self) -> usize {
        self.query_start
            .or(self.fragment_start)
            .unwrap_or(self.text.len())
    }

    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }

    pub fn into_string(self) -> String {
        self.text
    }

    pub fn scheme(&self) -> &str {
        &self.text[..self.scheme_end]
    }

    pub fn is_special(&self) -> bool {
        self.kind().is_special()
    }

    fn kind(&self) -> SchemeKind {
        SchemeKind::of(self.scheme())
    }

    pub fn has_authority(&self) -> bool {
        self.text[self.scheme_end..].starts_with("://")
    }

    /// User, host and port as they are written.
    pub fn authority(&self) -> &str {
        // After its host was removed, a URL's path may start with `//` too.
        if self.has_authority() && self.path_start > self.scheme_end + 3 {
            &self.text[self.scheme_end + 3..self.path_start]
        } else {
            ""
        }
    }

    /// Whether nothing can be resolved against this URL, as with `data:` and `mailto:`.
    pub fn cannot_be_a_base(&self) -> bool {
        !self.text[self.scheme_end + 1..].starts_with('/')
    }

    /// The escaped user name, or `""`.
    pub fn username(&self) -> &str {
        if self.has_authority() && self.username_end > self.scheme_end + 3 {
            &self.text[self.scheme_end + 3..self.username_end]
        } else {
            ""
        }
    }

    /// The escaped password.
    pub fn password(&self) -> Option<&str> {
        if self.has_authority() && self.byte_at(self.username_end) == Some(b':') {
            // A port's colon follows the host, which is after the user's name.
            if self.username_end < self.host_start {
                return Some(&self.text[self.username_end + 1..self.host_start - 1]);
            }
        }
        None
    }

    fn byte_at(&self, i: usize) -> Option<u8> {
        self.text.as_bytes().get(i).copied()
    }

    pub fn has_host(&self) -> bool {
        self.host.is_some()
    }

    /// The host as it is written, with the brackets of an IPv6 address.
    pub fn host_str(&self) -> Option<&str> {
        match self.host {
            Some(_) => Some(&self.text[self.host_start..self.host_end]),
            None => None,
        }
    }

    pub fn host(&self) -> Option<Host<&str>> {
        match &self.host {
            None => None,
            Some(Host::Domain(_)) => {
                Some(Host::Domain(&self.text[self.host_start..self.host_end]))
            }
            Some(Host::Ipv4(ip)) => Some(Host::Ipv4(*ip)),
            Some(Host::Ipv6(ip)) => Some(Host::Ipv6(*ip)),
        }
    }

    pub(crate) fn host_owned(&self) -> Option<Host<String>> {
        self.host().map(|h| h.to_owned())
    }

    /// The host if it is a name.
    pub fn domain(&self) -> Option<&str> {
        match &self.host {
            Some(Host::Domain(_)) => self.host_str(),
            _ => None,
        }
    }

    /// The port, unless it is the scheme's own.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    pub fn port_or_known_default(&self) -> Option<u16> {
        match self.port {
            Some(port) => Some(port),
            None => default_port(self.scheme()),
        }
    }

    pub fn path(&self) -> &str {
        &self.text[self.path_start..self.path_end()]
    }

    /// The segments between the path's slashes, or `None` if the URL can't be a base.
    pub fn path_segments(&self) -> Option<std::str::Split<'_, char>> {
        match self.path().strip_prefix('/') {
            Some(rest) => Some(rest.split('/')),
            None => None,
        }
    }

    pub fn query(&self) -> Option<&str> {
        let start = self.query_start?;
        let end = self.fragment_start.unwrap_or(self.text.len());
        Some(&self.text[start + 1..end])
    }

    /// The query's names and values, decoded.
    pub fn query_pairs(&self) -> form::Parse<'_> {
        form::parse(self.query().unwrap_or("").as_bytes())
    }

    pub fn fragment(&self) -> Option<&str> {
        let start = self.fragment_start?;
        Some(&self.text[start + 1..])
    }

    pub fn origin(&self) -> Origin {
        Origin::of(self)
    }

    /// Moves everything from `at` on, after the text before it changed its length.
    fn shift(&mut self, at: usize, old: usize, new: usize) {
        let moved = |i: usize| if i >= at { i - old + new } else { i };
        self.host_start = moved(self.host_start);
        self.host_end = moved(self.host_end);
        self.path_start = moved(self.path_start);
        self.query_start = self.query_start.map(moved);
        self.fragment_start = self.fragment_start.map(moved);
    }

    fn edit<F: FnOnce(&mut Parser)>(&mut self, f: F) {
        let mut parser = Parser::new(std::mem::take(&mut self.text), Context::Setter);
        f(&mut parser);
        self.text = parser.out;
    }

    /// Without a query or fragment after it, an opaque path ends without spaces.
    fn strip_opaque_path(&mut self) {
        if self.cannot_be_a_base()
            && self.query_start.is_none()
            && self.fragment_start.is_none()
        {
            let end = self.text.trim_end_matches(' ').len();
            self.text.truncate(end);
        }
    }

    pub fn set_fragment(&mut self, fragment: Option<&str>) {
        self.take_fragment();
        match fragment {
            Some(fragment) => {
                self.fragment_start = Some(self.text.len());
                self.text.push('#');
                self.edit(|p| p.parse_fragment(clean(fragment).as_ref()));
            }
            None => self.strip_opaque_path(),
        }
    }

    /// The fragment with its `#`.
    fn take_fragment(&mut self) -> Option<String> {
        let start = self.fragment_start.take()?;
        Some(self.text.split_off(start))
    }

    pub(crate) fn restore_fragment(&mut self, fragment: Option<String>) {
        if let Some(fragment) = fragment {
            self.fragment_start = Some(self.text.len());
            self.text.push_str(fragment.as_str());
        }
    }

    pub fn set_query(&mut self, query: Option<&str>) {
        let fragment = self.take_fragment();
        if let Some(start) = self.query_start.take() {
            self.text.truncate(start);
        }
        match query {
            Some(query) => {
                self.query_start = Some(self.text.len());
                self.text.push('?');
                let kind = self.kind();
                self.edit(|p| p.parse_query(kind, clean(query).as_ref()));
            }
            None => {
                if fragment.is_none() {
                    self.strip_opaque_path();
                }
            }
        }
        self.restore_fragment(fragment);
    }

    /// Changes the query as a list of names and values.
    pub fn query_pairs_mut(&mut self) -> QueryPairs<'_> {
        QueryPairs::new(self)
    }

    /// Takes the fragment off, and gives where the query's text starts.
    pub(crate) fn open_query(&mut self) -> (usize, Option<String>) {
        let fragment = self.take_fragment();
        let start = match self.query_start {
            Some(start) => start,
            None => {
                let start = self.text.len();
                self.query_start = Some(start);
                self.text.push('?');
                start
            }
        };
        (start + 1, fragment)
    }

    pub(crate) fn query_text(&mut self) -> &mut String {
        &mut self.text
    }

    pub(crate) fn take_after_path(&mut self) -> String {
        let end = self.path_end();
        self.text.split_off(end)
    }

    /// Puts the query and fragment back after a new path.
    pub(crate) fn restore_after_path(&mut self, old_end: usize, after: &str) {
        let new_end = self.text.len();
        let moved = |i: usize| i - old_end + new_end;
        self.query_start = self.query_start.map(moved);
        self.fragment_start = self.fragment_start.map(moved);
        self.text.push_str(after);
    }

    pub fn set_path(&mut self, path: &str) {
        let after = self.take_after_path();
        let old_end = self.text.len();
        let opaque = self.cannot_be_a_base();
        let kind = self.kind();
        self.text.truncate(self.path_start);
        self.edit(|p| {
            let cleaned = clean(path);
            if !opaque {
                p.parse_path_start(kind, cleaned.as_ref());
            } else if let Some(rest) = path.strip_prefix('/') {
                p.out.push_str("%2F");
                p.parse_opaque_path(clean(rest).as_ref());
            } else {
                p.parse_opaque_path(cleaned.as_ref());
            }
        });
        self.restore_after_path(old_end, after.as_str());
    }

    /// Changes the path segment by segment, unless the URL can't be a base.
    #[allow(clippy::result_unit_err)]
    pub fn path_segments_mut(&mut self) -> Result<PathSegmentsMut<'_>, ()> {
        if self.cannot_be_a_base() {
            return Err(());
        }
        Ok(PathSegmentsMut::new(self))
    }

    /// Whether the URL can have a user, a password and a port.
    fn takes_credentials(&self) -> bool {
        self.host_end > self.host_start && self.has_host() && self.scheme() != "file"
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_port(&mut self, port: Option<u16>) -> Result<(), ()> {
        if !self.takes_credentials() {
            return Err(());
        }
        let port = if port == default_port(self.scheme()) {
            None
        } else {
            port
        };
        if port != self.port {
            self.write_port(port);
        }
        Ok(())
    }

    fn write_port(&mut self, port: Option<u16>) {
        let old = self.path_start;
        let after = self.text.split_off(old);
        self.text.truncate(self.host_end);
        if let Some(port) = port {
            self.text.push(':');
            self.text.push_str(port.to_string().as_str());
        }
        let new = self.text.len();
        self.text.push_str(after.as_str());
        let moved = |i: usize| i - old + new;
        self.path_start = new;
        self.query_start = self.query_start.map(moved);
        self.fragment_start = self.fragment_start.map(moved);
        self.port = port;
    }

    pub fn set_host(&mut self, host: Option<&str>) -> Result<(), ParseError> {
        if self.cannot_be_a_base() {
            return Err(ParseError::SetHostOnCannotBeABaseUrl);
        }
        let kind = self.kind();
        let needs_host = kind.is_special() && !kind.is_file();
        let Some(host) = host else {
            if self.has_host() {
                if needs_host {
                    return Err(ParseError::EmptyHost);
                }
                self.remove_host(kind);
            }
            return Ok(());
        };
        if host.is_empty() && needs_host {
            return Err(ParseError::EmptyHost);
        }
        let mut name = host;
        if !(host.starts_with('[') && host.ends_with(']')) {
            match host.find(':') {
                Some(0) => return Err(ParseError::InvalidDomainCharacter),
                // The rest is dropped, and not taken as a port.
                Some(colon) => name = &host[..colon],
                None => {}
            }
        }
        let parsed = if kind.is_special() {
            Host::parse(name)?
        } else {
            Host::parse_opaque(name)?
        };
        self.write_host(parsed);
        Ok(())
    }

    fn remove_host(&mut self, kind: SchemeKind) {
        if self.text.len() == self.path_start {
            self.text.push('/');
        }
        let old = self.path_start;
        let new = self.scheme_end + if kind.is_file() { 3 } else { 1 };
        let after = self.text.split_off(old);
        self.text.truncate(new);
        self.text.push_str(after.as_str());
        let moved = |i: usize| i - old + new;
        self.path_start = new;
        self.username_end = new;
        self.host_start = new;
        self.host_end = new;
        self.host = None;
        self.port = None;
        self.query_start = self.query_start.map(moved);
        self.fragment_start = self.fragment_start.map(moved);
    }

    fn write_host(&mut self, host: Host<String>) {
        let old = self.host_end;
        let after = self.text.split_off(old);
        self.text.truncate(self.host_start);
        if !self.has_authority() {
            self.text.truncate(self.scheme_end + 1);
            self.text.push_str("//");
            self.host_start = self.text.len();
            self.username_end = self.host_start;
        }
        self.text.push_str(host.to_string().as_str());
        let new = self.text.len();
        self.text.push_str(after.as_str());
        let moved = |i: usize| i - old + new;
        self.host_end = new;
        self.path_start = moved(self.path_start);
        self.query_start = self.query_start.map(moved);
        self.fragment_start = self.fragment_start.map(moved);
        self.host = match host {
            Host::Domain(name) if name.is_empty() => None,
            other => Some(without_name(other)),
        };
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_ip_host(&mut self, address: IpAddr) -> Result<(), ()> {
        if self.cannot_be_a_base() {
            return Err(());
        }
        self.write_host(match address {
            IpAddr::V4(ip) => Host::Ipv4(ip),
            IpAddr::V6(ip) => Host::Ipv6(ip),
        });
        Ok(())
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_username(&mut self, username: &str) -> Result<(), ()> {
        if !self.takes_credentials() {
            return Err(());
        }
        let mut name = String::new();
        encode_into(&mut name, username, Set::Userinfo);
        let password = self.password().unwrap_or("").to_string();
        self.write_credentials(name.as_str(), password.as_str());
        Ok(())
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_password(&mut self, password: Option<&str>) -> Result<(), ()> {
        if !self.takes_credentials() {
            return Err(());
        }
        let mut escaped = String::new();
        encode_into(&mut escaped, password.unwrap_or(""), Set::Userinfo);
        let name = self.username().to_string();
        self.write_credentials(name.as_str(), escaped.as_str());
        Ok(())
    }

    /// Both are escaped already.
    fn write_credentials(&mut self, name: &str, password: &str) {
        let old = self.host_start;
        let after = self.text.split_off(old);
        self.text.truncate(self.scheme_end + 3);
        self.text.push_str(name);
        self.username_end = self.text.len();
        if !password.is_empty() {
            self.text.push(':');
            self.text.push_str(password);
        }
        if self.text.len() > self.scheme_end + 3 {
            self.text.push('@');
        }
        let new = self.text.len();
        self.text.push_str(after.as_str());
        self.shift(old, old, new);
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_scheme(&mut self, scheme: &str) -> Result<(), ()> {
        let mut parser = Parser::new(String::new(), Context::Setter);
        let cleaned = clean(scheme);
        let Some(rest) = parser.parse_scheme(cleaned.as_ref()) else {
            return Err(());
        };
        let (new_kind, old_kind) = (SchemeKind::of(parser.out.as_str()), self.kind());
        if new_kind.is_special() != old_kind.is_special()
            || (new_kind.is_file() && self.has_authority())
            || !rest.is_empty()
            || (!self.has_host() && new_kind.is_special())
        {
            return Err(());
        }
        let old = self.scheme_end;
        let after = self.text.split_off(old);
        self.text = parser.out;
        let new = self.text.len();
        self.text.push_str(after.as_str());
        self.scheme_end = new;
        self.username_end = self.username_end - old + new;
        self.shift(old, old, new);
        // The port may be the new scheme's own.
        let port = self.port;
        let _ = self.set_port(port);
        Ok(())
    }
}

impl std::str::FromStr for Url {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Url, ParseError> {
        Url::parse(input)
    }
}

impl TryFrom<&str> for Url {
    type Error = ParseError;

    fn try_from(input: &str) -> Result<Url, ParseError> {
        Url::parse(input)
    }
}

impl From<Url> for String {
    fn from(url: Url) -> String {
        url.text
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.text.as_str(), f)
    }
}

impl fmt::Debug for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Url")
            .field("scheme", &self.scheme())
            .field("cannot_be_a_base", &self.cannot_be_a_base())
            .field("username", &self.username())
            .field("password", &self.password())
            .field("host", &self.host())
            .field("port", &self.port())
            .field("path", &self.path())
            .field("query", &self.query())
            .field("fragment", &self.fragment())
            .finish()
    }
}

// Two URLs are equal if their texts are.
impl PartialEq for Url {
    fn eq(&self, other: &Url) -> bool {
        self.text == other.text
    }
}

impl Eq for Url {}

impl PartialOrd for Url {
    fn partial_cmp(&self, other: &Url) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Url {
    fn cmp(&self, other: &Url) -> Ordering {
        self.text.cmp(&other.text)
    }
}

impl Hash for Url {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl AsRef<str> for Url {
    fn as_ref(&self) -> &str {
        self.text.as_str()
    }
}
