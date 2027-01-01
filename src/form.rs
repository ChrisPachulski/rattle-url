//! `application/x-www-form-urlencoded`, as form_urlencoded writes and reads it.

use std::borrow::{Borrow, Cow};

use crate::Url;
use crate::percent::{decode, lossy, push_escape};

/// The pairs of a query or a form's body.
pub fn parse(input: &[u8]) -> Parse<'_> {
    Parse { input }
}

#[derive(Clone, Copy, Debug)]
pub struct Parse<'a> {
    input: &'a [u8],
}

fn split_at_byte(input: &[u8], byte: u8) -> (&[u8], &[u8]) {
    match input.iter().position(|b| *b == byte) {
        Some(i) => (&input[..i], &input[i + 1..]),
        None => (input, &[]),
    }
}

impl<'a> Iterator for Parse<'a> {
    type Item = (Cow<'a, str>, Cow<'a, str>);

    fn next(&mut self) -> Option<(Cow<'a, str>, Cow<'a, str>)> {
        while !self.input.is_empty() {
            let (pair, rest) = split_at_byte(self.input, b'&');
            self.input = rest;
            if !pair.is_empty() {
                let (name, value) = split_at_byte(pair, b'=');
                return Some((decode_part(name), decode_part(value)));
            }
        }
        None
    }
}

fn decode_part(part: &[u8]) -> Cow<'_, str> {
    if !part.iter().any(|b| matches!(*b, b'+' | b'%')) {
        return String::from_utf8_lossy(part);
    }
    let mut spaced = part.to_vec();
    for b in spaced.iter_mut() {
        if *b == b'+' {
            *b = b' ';
        }
    }
    Cow::Owned(lossy(decode(spaced.as_slice())))
}

/// Appends `text` as a form's name or value.
pub fn encode_into(out: &mut String, text: &str) {
    let bytes = text.as_bytes();
    let mut start = 0;
    for (i, b) in bytes.iter().enumerate() {
        let plain = b.is_ascii_alphanumeric() || matches!(*b, b'*' | b'-' | b'.' | b'_');
        if !plain {
            if start < i {
                out.push_str(&text[start..i]);
            }
            if *b == b' ' {
                out.push('+');
            } else {
                push_escape(out, *b);
            }
            start = i + 1;
        }
    }
    out.push_str(&text[start..]);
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

/// Changes a URL's query as a list of pairs. The URL gets its fragment back when this is dropped.
pub struct QueryPairs<'a> {
    url: &'a mut Url,
    fragment: Option<String>,
    start: usize,
}

impl<'a> QueryPairs<'a> {
    pub(crate) fn new(url: &'a mut Url) -> QueryPairs<'a> {
        let (start, fragment) = url.open_query();
        QueryPairs {
            url,
            fragment,
            start,
        }
    }

    /// Removes all pairs.
    pub fn clear(&mut self) -> &mut Self {
        self.url.query_text().truncate(self.start);
        self
    }

    pub fn append_pair(&mut self, name: &str, value: &str) -> &mut Self {
        let start = self.start;
        append_pair(self.url.query_text(), start, name, value);
        self
    }

    pub fn append_key_only(&mut self, name: &str) -> &mut Self {
        let start = self.start;
        let out = self.url.query_text();
        if out.len() > start {
            out.push('&');
        }
        encode_into(out, name);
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

    /// Nothing is left to do here: the drop restores the fragment.
    pub fn finish(&mut self) {}
}

impl Drop for QueryPairs<'_> {
    fn drop(&mut self) {
        self.url.restore_fragment(self.fragment.take());
    }
}
