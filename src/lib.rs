//! URLs by the WHATWG rules, with the names of `url` 2.5.9, which reqwest re-exports as
//! `reqwest::Url`.
//!
//! The parser and every change to a URL are in `core/`, which is proved. This crate is the API around
//! it.

mod error;
mod file_path;
pub mod form;
mod host;
pub mod idna;
mod options;
mod origin;
pub mod percent;
mod position;
pub mod quirks;
mod segments;
#[cfg(feature = "serde")]
mod serde;
#[cfg(test)]
mod tests;

use std::borrow::{Borrow, Cow};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, Ipv4Addr};

use rattle_url_core::text::Kind;
use rattle_url_core::{host as core_host, parse, text, url};

pub use error::ParseError;
pub use form::QueryPairs;
pub use host::Host;
pub use options::{EncodingOverride, ParseOptions};
pub use origin::Origin;
pub use position::Position;
pub use segments::PathSegmentsMut;

/// A parsed URL. It is one string, and where its parts start and end:
/// `scheme://username:password@host:port/path?query#fragment`.
pub struct Url {
    pub(crate) core: url::Url,
}

impl Clone for Url {
    fn clone(&self) -> Url {
        Url { core: self.core.copy() }
    }
}

/// The text without its tabs and newlines.
pub(crate) fn clean(input: &str) -> Cow<'_, str> {
    let ignored = |c: char| matches!(c, '\t' | '\n' | '\r');
    if input.contains(ignored) {
        let kept: String = input.chars().filter(|c| !ignored(*c)).collect();
        Cow::Owned(kept)
    } else {
        Cow::Borrowed(input)
    }
}

pub(crate) fn default_port(scheme: &str) -> Option<u16> {
    text::default_port(scheme.as_bytes())
}

impl Url {
    pub(crate) fn parse_with(input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
        Ok(Url { core: parse::parse(input.as_bytes(), base.map(|base| &base.core))? })
    }

    pub fn parse(input: &str) -> Result<Url, ParseError> {
        Url::parse_with(input, None)
    }

    /// Parses `input`, which may be relative, with this URL as its base.
    pub fn join(&self, input: &str) -> Result<Url, ParseError> {
        Url::parse_with(input, Some(self))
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

    /// Options for parsing: a base, and the encoding of the query.
    pub fn options<'a>() -> ParseOptions<'a> {
        ParseOptions::new()
    }

    /// The relative URL that gives `url` when it is joined to this one, if scheme, host and port are the
    /// same. User names and passwords are ignored.
    pub fn make_relative(&self, url: &Url) -> Option<String> {
        if self.cannot_be_a_base()
            || self.scheme() != url.scheme()
            || self.host() != url.host()
            || self.port() != url.port()
        {
            return None;
        }
        let split = |path: &str| -> (Vec<String>, String) {
            let mut parts: Vec<String> = path.split('/').map(|s| s.to_string()).collect();
            let name = parts.pop().unwrap_or_default();
            (parts, name)
        };
        let (from, from_name) = split(self.path());
        let (to, to_name) = split(url.path());
        let mut same = 0;
        while same < from.len() && same < to.len() && from[same] == to[same] {
            same += 1;
        }
        let mut relative = String::new();
        for segment in &from[same..] {
            if segment.is_empty() {
                break;
            }
            if !relative.is_empty() {
                relative.push('/');
            }
            relative.push_str("..");
        }
        for segment in &to[same..] {
            if !relative.is_empty() {
                relative.push('/');
            }
            relative.push_str(segment.as_str());
        }
        if !relative.is_empty() || from_name != to_name {
            if to_name.is_empty() || !relative.is_empty() {
                relative.push('/');
            }
            relative.push_str(to_name.as_str());
        }
        if let Some(query) = url.query() {
            relative.push('?');
            relative.push_str(query);
        }
        if let Some(fragment) = url.fragment() {
            relative.push('#');
            relative.push_str(fragment);
        }
        Some(relative)
    }

    pub fn as_str(&self) -> &str {
        self.core.as_str()
    }

    pub fn into_string(self) -> String {
        percent::lossy(self.core.into_bytes())
    }

    pub fn scheme(&self) -> &str {
        self.core.scheme()
    }

    pub fn is_special(&self) -> bool {
        text::is_special(self.core.kind())
    }

    fn is_file(&self) -> bool {
        matches!(self.core.kind(), Kind::File)
    }

    pub fn has_authority(&self) -> bool {
        self.core.has_authority()
    }

    /// User, host and port as they are written.
    pub fn authority(&self) -> &str {
        self.core.authority()
    }

    /// Whether nothing can be resolved against this URL, as with `data:` and `mailto:`.
    pub fn cannot_be_a_base(&self) -> bool {
        self.core.is_opaque()
    }

    /// The escaped user name, or `""`.
    pub fn username(&self) -> &str {
        self.core.username()
    }

    /// The escaped password.
    pub fn password(&self) -> Option<&str> {
        self.core.password()
    }

    pub fn has_host(&self) -> bool {
        !matches!(self.core.host(), core_host::Host::Empty)
    }

    /// The host as it is written, with the brackets of an IPv6 address.
    pub fn host_str(&self) -> Option<&str> {
        if self.has_host() { Some(self.core.host_text()) } else { None }
    }

    pub fn host(&self) -> Option<Host<&str>> {
        match self.core.host() {
            core_host::Host::Empty => None,
            core_host::Host::Name => Some(Host::Domain(self.core.host_text())),
            core_host::Host::Ipv4(address) => Some(Host::Ipv4(Ipv4Addr::from(address))),
            core_host::Host::Ipv6(pieces) => Some(Host::Ipv6(host::ipv6(pieces))),
        }
    }

    pub(crate) fn host_owned(&self) -> Option<Host<String>> {
        self.host().map(|h| h.to_owned())
    }

    /// The host if it is a name.
    pub fn domain(&self) -> Option<&str> {
        match self.core.host() {
            core_host::Host::Name => Some(self.core.host_text()),
            _ => None,
        }
    }

    /// The port, unless it is the scheme's own.
    pub fn port(&self) -> Option<u16> {
        self.core.port()
    }

    pub fn port_or_known_default(&self) -> Option<u16> {
        match self.core.port() {
            Some(port) => Some(port),
            None => self.core.default_port(),
        }
    }

    pub fn path(&self) -> &str {
        self.core.path()
    }

    /// The segments between the path's slashes, or `None` if the URL can't be a base.
    pub fn path_segments(&self) -> Option<std::str::Split<'_, char>> {
        self.path().strip_prefix('/').map(|rest| rest.split('/'))
    }

    pub fn query(&self) -> Option<&str> {
        self.core.query()
    }

    /// The query's names and values, decoded.
    pub fn query_pairs(&self) -> form::Parse<'_> {
        form::parse(self.query().unwrap_or("").as_bytes())
    }

    pub fn fragment(&self) -> Option<&str> {
        self.core.fragment()
    }

    pub fn origin(&self) -> Origin {
        Origin::of(self)
    }

    pub fn set_fragment(&mut self, fragment: Option<&str>) {
        match fragment {
            Some(fragment) => self.core.set_fragment(Some(clean(fragment).as_ref().as_bytes())),
            None => self.core.set_fragment(None),
        }
    }

    pub fn set_query(&mut self, query: Option<&str>) {
        match query {
            Some(query) => self.core.set_query(Some(clean(query).as_ref().as_bytes())),
            None => self.core.set_query(None),
        }
    }

    /// Changes the query as a list of names and values.
    pub fn query_pairs_mut(&mut self) -> QueryPairs<'_> {
        QueryPairs::new(self)
    }

    pub fn set_path(&mut self, path: &str) {
        let cleaned = clean(path);
        let bytes = cleaned.as_ref().as_bytes();
        if self.cannot_be_a_base() {
            self.core.set_opaque_path(bytes);
        } else {
            self.core.set_path(bytes);
        }
    }

    /// Changes the path segment by segment, unless the URL can't be a base.
    #[allow(clippy::result_unit_err)]
    pub fn path_segments_mut(&mut self) -> Result<PathSegmentsMut<'_>, ()> {
        if self.cannot_be_a_base() {
            return Err(());
        }
        Ok(PathSegmentsMut::new(self))
    }

    /// Nothing but a URL with a host can have a port. An error changes nothing.
    #[allow(clippy::result_unit_err)]
    pub fn set_port(&mut self, port: Option<u16>) -> Result<(), ()> {
        if !self.core.takes_credentials() {
            return Err(());
        }
        self.core.set_port(port);
        Ok(())
    }

    pub fn set_host(&mut self, host: Option<&str>) -> Result<(), ParseError> {
        if self.cannot_be_a_base() {
            return Err(ParseError::SetHostOnCannotBeABaseUrl);
        }
        let needs_host = self.is_special() && !self.is_file();
        let Some(host) = host else {
            if self.has_host() {
                if needs_host {
                    return Err(ParseError::EmptyHost);
                }
                self.core.remove_host();
            }
            return Ok(());
        };
        // Nor can a user or a port stand without a host. url 2.5.9 writes such a URL, which reads as none.
        let is_bound = !self.username().is_empty() || self.password().is_some() || self.port().is_some();
        if host.is_empty() && (self.is_special() || is_bound) {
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
        self.core.set_host(name.as_bytes())?;
        Ok(())
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_ip_host(&mut self, address: IpAddr) -> Result<(), ()> {
        if self.cannot_be_a_base() {
            return Err(());
        }
        self.core.set_address(match address {
            IpAddr::V4(ip) => core_host::Host::Ipv4(u32::from(ip)),
            IpAddr::V6(ip) => core_host::Host::Ipv6(ip.segments()),
        });
        Ok(())
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_username(&mut self, username: &str) -> Result<(), ()> {
        if !self.core.takes_credentials() {
            return Err(());
        }
        self.core.set_username(username.as_bytes());
        Ok(())
    }

    #[allow(clippy::result_unit_err)]
    pub fn set_password(&mut self, password: Option<&str>) -> Result<(), ()> {
        if !self.core.takes_credentials() {
            return Err(());
        }
        self.core.set_password(password.unwrap_or("").as_bytes());
        Ok(())
    }

    /// Only a special scheme can take a special one's place. `quirks::set_protocol` can also give a URL
    /// that has a host the scheme `file`.
    #[allow(clippy::result_unit_err)]
    pub fn set_scheme(&mut self, scheme: &str) -> Result<(), ()> {
        if self.has_authority() && clean(scheme).eq_ignore_ascii_case("file") {
            return Err(());
        }
        self.change_scheme(scheme)
    }

    pub(crate) fn change_scheme(&mut self, scheme: &str) -> Result<(), ()> {
        if self.core.set_scheme(clean(scheme).as_ref().as_bytes()) { Ok(()) } else { Err(()) }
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
        url.into_string()
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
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
        self.as_str() == other.as_str()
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
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for Url {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl AsRef<str> for Url {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
