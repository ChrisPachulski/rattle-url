//! `application/x-www-form-urlencoded`, as form_urlencoded writes and reads it.

use std::borrow::{Borrow, Cow};

use rattle_url_core::form;
use rattle_url_core::percent::decode;

use crate::Url;
use crate::percent::lossy;

/// The pairs of a query or a form's body.
pub fn parse(input: &[u8]) -> Parse<'_> {
    Parse { input }
}

#[derive(Clone, Copy, Debug)]
pub struct Parse<'a> {
    input: &'a [u8],
}

impl<'a> Parse<'a> {
    /// The same pairs as `String`s.
    pub fn into_owned(self) -> ParseIntoOwned<'a> {
        ParseIntoOwned { inner: self }
    }
}

impl<'a> Iterator for Parse<'a> {
    type Item = (Cow<'a, str>, Cow<'a, str>);

    fn next(&mut self) -> Option<(Cow<'a, str>, Cow<'a, str>)> {
        let pair = form::next_pair(self.input)?;
        self.input = pair.rest;
        Some((decode_part(pair.name), decode_part(pair.value)))
    }
}

/// The pairs of a form as `String`s.
pub struct ParseIntoOwned<'a> {
    inner: Parse<'a>,
}

impl Iterator for ParseIntoOwned<'_> {
    type Item = (String, String);

    fn next(&mut self) -> Option<(String, String)> {
        self.inner.next().map(|(name, value)| (name.into_owned(), value.into_owned()))
    }
}

fn decode_part(part: &[u8]) -> Cow<'_, str> {
    if !part.iter().any(|b| matches!(*b, b'+' | b'%')) {
        return String::from_utf8_lossy(part);
    }
    Cow::Owned(lossy(decode(part, true)))
}

/// Appends `text` as a form's name or value.
pub fn encode_into(out: &mut String, text: &str) {
    let mut bytes: Vec<u8> = Vec::with_capacity(text.len());
    form::encode(&mut bytes, text.as_bytes());
    out.push_str(lossy(bytes).as_str());
}

/// Appends `name=value`, after a `&` if `out` is longer than `start`.
pub fn append_pair(out: &mut String, start: usize, name: &str, value: &str) {
    if out.len() > start {
        out.push('&');
    }
    encode_into(out, name);
    out.push('=');
    encode_into(out, value);
}

/// Changes a URL's query as a list of pairs.
pub struct QueryPairs<'a> {
    url: &'a mut Url,
}

impl<'a> QueryPairs<'a> {
    pub(crate) fn new(url: &'a mut Url) -> QueryPairs<'a> {
        url.core.open_query(false);
        QueryPairs { url }
    }

    /// Removes all pairs.
    pub fn clear(&mut self) -> &mut Self {
        self.url.core.open_query(true);
        self
    }

    pub fn append_pair(&mut self, name: &str, value: &str) -> &mut Self {
        self.url.core.push_pair(name.as_bytes(), Some(value.as_bytes()));
        self
    }

    pub fn append_key_only(&mut self, name: &str) -> &mut Self {
        self.url.core.push_pair(name.as_bytes(), None);
        self
    }

    pub fn extend_pairs<I, K, V>(&mut self, pairs: I) -> &mut Self
    where
        I: IntoIterator,
        I::Item: Borrow<(K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        for pair in pairs {
            let (name, value) = pair.borrow();
            self.append_pair(name.as_ref(), value.as_ref());
        }
        self
    }

    pub fn extend_keys_only<I, K>(&mut self, names: I) -> &mut Self
    where
        I: IntoIterator,
        I::Item: Borrow<K>,
        K: AsRef<str>,
    {
        for name in names {
            self.append_key_only(name.borrow().as_ref());
        }
        self
    }

    /// Nothing is left to do here.
    pub fn finish(&mut self) {}
}
