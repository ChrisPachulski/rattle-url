//! Hosts: names, IPv4 and IPv6 addresses.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use rattle_url_core::host;

use crate::error::ParseError;
use crate::percent::lossy;

/// The host of a URL.
#[cfg_attr(feature = "serde", derive(serde_derive::Serialize, serde_derive::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

pub(crate) fn ipv6(pieces: [u16; 8]) -> Ipv6Addr {
    let [a, b, c, d, e, f, g, h] = pieces;
    Ipv6Addr::new(a, b, c, d, e, f, g, h)
}

fn read(input: &str, is_special: bool) -> Result<Host<String>, ParseError> {
    let mut text: Vec<u8> = Vec::new();
    Ok(match host::parse(&mut text, input.as_bytes(), is_special)? {
        host::Host::Ipv4(address) => Host::Ipv4(Ipv4Addr::from(address)),
        host::Host::Ipv6(pieces) => Host::Ipv6(ipv6(pieces)),
        _ => Host::Domain(lossy(text)),
    })
}

impl Host<String> {
    /// The host of a special URL.
    pub fn parse(input: &str) -> Result<Host<String>, ParseError> {
        if input.is_empty() {
            return Err(ParseError::EmptyHost);
        }
        read(input, true)
    }

    /// The host of any other URL, which is only escaped.
    pub fn parse_opaque(input: &str) -> Result<Host<String>, ParseError> {
        read(input, false)
    }
}

impl<S: AsRef<str>> fmt::Display for Host<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Host::Domain(name) => f.write_str(name.as_ref()),
            Host::Ipv4(ip) => fmt::Display::fmt(ip, f),
            Host::Ipv6(ip) => {
                let mut text: Vec<u8> = Vec::new();
                host::write_ipv6(&mut text, &ip.segments());
                f.write_str(lossy(text).as_str())
            }
        }
    }
}
