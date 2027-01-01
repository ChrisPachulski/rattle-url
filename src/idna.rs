//! International host names.

use rattle_url_core::idna;

use crate::error::ParseError;
use crate::percent::lossy;

/// The name in lower-case ASCII, with punycode for other letters.
pub fn to_ascii(name: &[u8]) -> Result<String, ParseError> {
    Ok(lossy(idna::to_ascii(name)?))
}

/// The name as its owner reads it, or `None` if it isn't a valid one.
pub fn to_unicode(name: &str) -> Option<String> {
    let letters = idna::to_unicode(name.as_bytes())?;
    Some(letters.iter().filter_map(|c| char::from_u32(*c)).collect())
}
