use crate::Url;

/// A place between the parts of a URL, for `url.between(Position::BeforeHost, Position::AfterPort)`.
/// With cargo, `&url[Position::BeforeHost..Position::AfterPort]` works too. Rattle has no such indexing.
///
/// The end of a part and the start of the next are the same, or a delimiter stands between them. The
/// first slash of a path belongs to the path.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Position {
    BeforeScheme,
    AfterScheme,
    BeforeUsername,
    AfterUsername,
    BeforePassword,
    AfterPassword,
    BeforeHost,
    AfterHost,
    BeforePort,
    AfterPort,
    BeforePath,
    AfterPath,
    BeforeQuery,
    AfterQuery,
    BeforeFragment,
    AfterFragment,
}

impl Url {
    fn place(&self, position: Position) -> usize {
        let [scheme_end, username_end, host_start, host_end, path_start, path_end, query_end] =
            self.core.offsets();
        let end = self.as_str().len();
        let has_password = self.password().is_some();
        match position {
            Position::BeforeScheme => 0,
            Position::AfterScheme => scheme_end,
            Position::BeforeUsername => scheme_end + if self.has_authority() { 3 } else { 1 },
            Position::AfterUsername => username_end,
            Position::BeforePassword => username_end + usize::from(has_password),
            Position::AfterPassword => host_start - usize::from(has_password),
            Position::BeforeHost => host_start,
            Position::AfterHost => host_end,
            Position::BeforePort => host_end + usize::from(self.port().is_some()),
            Position::AfterPort => {
                // Without a port, a mark may stand between the host and the path.
                if self.port().is_some() { path_start } else { host_end }
            }
            Position::BeforePath => path_start,
            Position::AfterPath => path_end,
            Position::BeforeQuery => path_end + usize::from(path_end < query_end),
            Position::AfterQuery => query_end,
            Position::BeforeFragment => query_end + usize::from(query_end < end),
            Position::AfterFragment => end,
        }
    }

    /// The text from one place to another, or `""` if they are in the other order.
    pub fn between(&self, from: Position, to: Position) -> &str {
        self.core.slice(self.place(from), self.place(to))
    }
}

/// Rattle can't name `str` as an index's output yet.
#[cfg(feature = "index")]
mod index {
    use std::ops::{Index, Range, RangeFrom, RangeFull, RangeTo};

    use super::Position;
    use crate::Url;

    impl Index<RangeFull> for Url {
        type Output = str;

        fn index(&self, _: RangeFull) -> &str {
            self.as_str()
        }
    }

    impl Index<RangeFrom<Position>> for Url {
        type Output = str;

        fn index(&self, range: RangeFrom<Position>) -> &str {
            &self.as_str()[self.place(range.start)..]
        }
    }

    impl Index<RangeTo<Position>> for Url {
        type Output = str;

        fn index(&self, range: RangeTo<Position>) -> &str {
            &self.as_str()[..self.place(range.end)]
        }
    }

    impl Index<Range<Position>> for Url {
        type Output = str;

        fn index(&self, range: Range<Position>) -> &str {
            &self.as_str()[self.place(range.start)..self.place(range.end)]
        }
    }
}
