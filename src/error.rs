use std::fmt;

use rattle_url_core::fault::Fault;

/// Why a text isn't a URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    EmptyHost,
    IdnaError,
    InvalidPort,
    InvalidIpv4Address,
    InvalidIpv6Address,
    InvalidDomainCharacter,
    RelativeUrlWithoutBase,
    RelativeUrlWithCannotBeABaseBase,
    SetHostOnCannotBeABaseUrl,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ParseError::EmptyHost => "empty host",
            ParseError::IdnaError => "invalid international domain name",
            ParseError::InvalidPort => "invalid port number",
            ParseError::InvalidIpv4Address => "invalid IPv4 address",
            ParseError::InvalidIpv6Address => "invalid IPv6 address",
            ParseError::InvalidDomainCharacter => "invalid domain character",
            ParseError::RelativeUrlWithoutBase => "relative URL without a base",
            ParseError::RelativeUrlWithCannotBeABaseBase => {
                "relative URL with a cannot-be-a-base base"
            }
            ParseError::SetHostOnCannotBeABaseUrl => {
                "a cannot-be-a-base URL doesn’t have a host to set"
            }
        })
    }
}

impl std::error::Error for ParseError {}

impl From<Fault> for ParseError {
    fn from(fault: Fault) -> ParseError {
        match fault {
            Fault::EmptyHost => ParseError::EmptyHost,
            Fault::Idna => ParseError::IdnaError,
            Fault::Port => ParseError::InvalidPort,
            Fault::Ipv4 => ParseError::InvalidIpv4Address,
            Fault::Ipv6 => ParseError::InvalidIpv6Address,
            Fault::DomainCharacter => ParseError::InvalidDomainCharacter,
            Fault::NoBase => ParseError::RelativeUrlWithoutBase,
            Fault::OpaqueBase => ParseError::RelativeUrlWithCannotBeABaseBase,
        }
    }
}
