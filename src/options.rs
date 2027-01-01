use std::borrow::Cow;

use crate::{ParseError, Url, clean};

/// Turns a query into the bytes of another encoding.
pub type EncodingOverride<'a> = Option<&'a dyn Fn(&str) -> Cow<'_, [u8]>>;

/// How to parse a URL: from `Url::options()`.
#[derive(Clone, Copy)]
pub struct ParseOptions<'a> {
    base_url: Option<&'a Url>,
    encoding_override: EncodingOverride<'a>,
}

impl<'a> ParseOptions<'a> {
    pub(crate) fn new() -> ParseOptions<'a> {
        ParseOptions { base_url: None, encoding_override: None }
    }

    /// What a relative URL is relative to.
    pub fn base_url(mut self, new: Option<&'a Url>) -> Self {
        self.base_url = new;
        self
    }

    /// The encoding of the page that the URL is from, for the query of http, https, ftp and file.
    pub fn encoding_override(mut self, new: EncodingOverride<'a>) -> Self {
        self.encoding_override = new;
        self
    }

    pub fn parse(self, input: &str) -> Result<Url, ParseError> {
        let mut url = Url::parse_with(input, self.base_url)?;
        if let Some(encode) = self.encoding_override
            && url.is_special()
            && !matches!(url.scheme(), "ws" | "wss")
        {
            // In every URL, the query runs from the first `?` to the first `#`.
            let trimmed = input.trim_matches(|c: char| c <= ' ');
            let cleaned = clean(trimmed);
            let text: &str = cleaned.as_ref();
            let before = text.split('#').next().unwrap_or("");
            if let Some(at) = before.find('?') {
                url.core.set_query(Some(encode(&before[at + 1..]).as_ref()));
            }
        }
        Ok(url)
    }
}
