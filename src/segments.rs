use crate::Url;

/// Changes a URL's path by segments.
pub struct PathSegmentsMut<'a> {
    url: &'a mut Url,
}

impl<'a> PathSegmentsMut<'a> {
    pub(crate) fn new(url: &'a mut Url) -> PathSegmentsMut<'a> {
        PathSegmentsMut { url }
    }

    /// Removes all segments, which leaves the path `/`.
    pub fn clear(&mut self) -> &mut Self {
        self.url.core.clear_path();
        self
    }

    /// Removes the last segment if it is empty, as after a trailing slash.
    pub fn pop_if_empty(&mut self) -> &mut Self {
        self.url.core.pop_empty_segment();
        self
    }

    /// Removes the last segment.
    pub fn pop(&mut self) -> &mut Self {
        self.url.core.pop_segment();
        self
    }

    pub fn push(&mut self, segment: &str) -> &mut Self {
        // As when a path is parsed, these would not be segments.
        if segment == "." || segment == ".." {
            return self;
        }
        let cleaned = crate::clean(segment);
        self.url.core.push_segment(cleaned.as_ref().as_bytes());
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
