use crate::Url;
use crate::parser::{Context, Parser, SchemeKind, clean};

/// Changes a URL's path by segments. The URL gets its query and fragment back when this is
/// dropped.
pub struct PathSegmentsMut<'a> {
    url: &'a mut Url,
    path_start: usize,
    old_end: usize,
    after: String,
}

impl<'a> PathSegmentsMut<'a> {
    pub(crate) fn new(url: &'a mut Url) -> PathSegmentsMut<'a> {
        let after = url.take_after_path();
        let old_end = url.as_str().len();
        let path_start = url.bounds().4;
        PathSegmentsMut {
            url,
            path_start,
            old_end,
            after,
        }
    }

    /// Removes all segments, which leaves the path `/`.
    pub fn clear(&mut self) -> &mut Self {
        let end = self.path_start + 1;
        self.url.query_text().truncate(end);
        self
    }

    /// Removes the last segment if it is empty, as after a trailing slash.
    pub fn pop_if_empty(&mut self) -> &mut Self {
        if self.has_segments() && self.url.as_str().ends_with('/') {
            self.url.query_text().pop();
        }
        self
    }

    /// Removes the last segment.
    pub fn pop(&mut self) -> &mut Self {
        if self.has_segments() {
            let start = self.path_start + 1;
            let slash = self.url.as_str()[start..].rfind('/').unwrap_or(0);
            self.url.query_text().truncate(start + slash);
        }
        self
    }

    fn has_segments(&self) -> bool {
        self.url.as_str().len() > self.path_start + 1
    }

    pub fn push(&mut self, segment: &str) -> &mut Self {
        // As when a path is parsed, these would not be segments.
        if segment == "." || segment == ".." {
            return self;
        }
        let kind = SchemeKind::of(self.url.scheme());
        let path_start = self.path_start;
        let text = self.url.query_text();
        if text.len() != path_start + 1 {
            text.push('/');
        }
        let mut parser = Parser::new(std::mem::take(text), Context::Segment);
        parser.parse_path(kind, path_start, clean(segment).as_ref());
        *self.url.query_text() = parser.out;
        self
    }

    pub fn extend<I>(&mut self, segments: I) -> &mut Self
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        for segment in segments {
            self.push(segment.as_ref());
        }
        self
    }
}

impl Drop for PathSegmentsMut<'_> {
    fn drop(&mut self) {
        let after = std::mem::take(&mut self.after);
        self.url.restore_after_path(self.old_end, after.as_str());
    }
}
