//! The attributes of the web's `URL` class, https://url.spec.whatwg.org/#api, as functions.

use rattle_url_core::parse::port_colon;

use crate::{Host, ParseError, Position, Url, clean, idna};

/// The host in ASCII, or `""` if it isn't a name.
pub fn domain_to_ascii(domain: &str) -> String {
    match Host::parse(domain) {
        Ok(Host::Domain(domain)) => domain,
        _ => String::new(),
    }
}

/// The host as its owner reads it, or `""` if it isn't a name. Invalid punycode stays as it is.
pub fn domain_to_unicode(domain: &str) -> String {
    match Host::parse(domain) {
        Ok(Host::Domain(domain)) => idna::to_unicode(domain.as_str()).unwrap_or(domain),
        _ => String::new(),
    }
}

pub fn href(url: &Url) -> &str {
    url.as_str()
}

pub fn set_href(url: &mut Url, value: &str) -> Result<(), ParseError> {
    *url = Url::parse(value)?;
    Ok(())
}

pub fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

pub fn protocol(url: &Url) -> &str {
    &url.as_str()[..url.scheme().len() + 1]
}

#[allow(clippy::result_unit_err)]
pub fn set_protocol(url: &mut Url, new_protocol: &str) -> Result<(), ()> {
    url.change_scheme(new_protocol.split(':').next().unwrap_or(""))
}

pub fn username(url: &Url) -> &str {
    url.username()
}

#[allow(clippy::result_unit_err)]
pub fn set_username(url: &mut Url, new_username: &str) -> Result<(), ()> {
    url.set_username(new_username)
}

pub fn password(url: &Url) -> &str {
    url.password().unwrap_or("")
}

#[allow(clippy::result_unit_err)]
pub fn set_password(url: &mut Url, new_password: &str) -> Result<(), ()> {
    url.set_password(if new_password.is_empty() { None } else { Some(new_password) })
}

pub fn host(url: &Url) -> &str {
    url.between(Position::BeforeHost, Position::AfterPort)
}

/// Splits a new host from what follows it, which the host's parser would not read.
fn split_host(url: &Url, text: &str) -> (String, Option<String>) {
    let special = url.is_special();
    let end = text
        .find(|c: char| matches!(c, '/' | '?' | '#') || (c == '\\' && special))
        .unwrap_or(text.len());
    let text = &text[..end];
    if url.scheme() == "file" {
        return (text.to_string(), None);
    }
    let colon = port_colon(text.as_bytes());
    if colon < text.len() {
        (text[..colon].to_string(), Some(text[colon + 1..].to_string()))
    } else {
        (text.to_string(), None)
    }
}

fn change_host(url: &mut Url, new_host: &str, with_port: bool) -> Result<(), ()> {
    if url.cannot_be_a_base() {
        return Err(());
    }
    let cleaned = clean(new_host);
    let (name, port) = split_host(url, cleaned.as_ref());
    if port.is_some() && (!with_port || name.is_empty()) {
        return Err(());
    }
    if name.is_empty() {
        let is_bound = !url.username().is_empty() || url.password().is_some() || url.port().is_some();
        if is_bound || (url.is_special() && url.scheme() != "file") {
            return Err(());
        }
    }
    url.core.set_host(name.as_bytes()).map_err(|_| ())?;
    if url.scheme() == "file" && url.host_str() == Some("localhost") {
        url.core.set_host(b"").map_err(|_| ())?;
    }
    if let Some(port) = port
        && !port.is_empty()
    {
        let _ = set_port(url, port.as_str());
    }
    Ok(())
}

#[allow(clippy::result_unit_err)]
pub fn set_host(url: &mut Url, new_host: &str) -> Result<(), ()> {
    change_host(url, new_host, true)
}

pub fn hostname(url: &Url) -> &str {
    url.host_str().unwrap_or("")
}

#[allow(clippy::result_unit_err)]
pub fn set_hostname(url: &mut Url, new_hostname: &str) -> Result<(), ()> {
    change_host(url, new_hostname, false)
}

pub fn port(url: &Url) -> &str {
    url.between(Position::BeforePort, Position::AfterPort)
}

#[allow(clippy::result_unit_err)]
pub fn set_port(url: &mut Url, new_port: &str) -> Result<(), ()> {
    if new_port.is_empty() {
        return url.set_port(None);
    }
    let cleaned = clean(new_port);
    let text: &str = cleaned.as_ref();
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    // Leading digits are enough. Without any, or past 65535, nothing changes.
    let port: u16 = text[..end].parse().map_err(|_| ())?;
    url.set_port(Some(port))
}

pub fn pathname(url: &Url) -> &str {
    url.path()
}

pub fn set_pathname(url: &mut Url, new_pathname: &str) {
    if !url.cannot_be_a_base() {
        url.set_path(new_pathname);
    }
}

fn unless_alone(text: &str) -> &str {
    if text.len() == 1 { "" } else { text }
}

pub fn search(url: &Url) -> &str {
    unless_alone(url.between(Position::AfterPath, Position::AfterQuery))
}

pub fn set_search(url: &mut Url, new_search: &str) {
    url.set_query(if new_search.is_empty() {
        None
    } else {
        Some(new_search.strip_prefix('?').unwrap_or(new_search))
    });
}

pub fn hash(url: &Url) -> &str {
    unless_alone(url.between(Position::AfterQuery, Position::AfterFragment))
}

pub fn set_hash(url: &mut Url, new_hash: &str) {
    url.set_fragment(if new_hash.is_empty() {
        None
    } else {
        Some(new_hash.strip_prefix('#').unwrap_or(new_hash))
    });
}
