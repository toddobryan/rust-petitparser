use std::fmt::{Display, Formatter, Result};

/// A place in the input, as a line and column for people to read. Both start at 1, and columns count
/// chars. Displays as `line:column`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLocation {
    pub line: usize,
    pub column: usize,
}

impl Display for TextLocation {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// The location of `position` in `buffer`. `\n`, `\r` and `\r\n` each end a line, and a position
/// between the two chars of a `\r\n` is still on the line it ends.
///
/// This scans from the start of the buffer, so call it to report a location, not while parsing.
/// Panics if `position` is past the end.
pub(crate) fn location_at(buffer: &[char], position: usize) -> TextLocation {
    let mut line: usize = 1;
    let mut line_start = 0;
    for current in 0..position {
        if buffer[current] == '\n'
            || (buffer[current] == '\r' && buffer.get(current + 1) != Some(&'\n'))
        {
            line += 1;
            line_start = current + 1;
        }
    }
    TextLocation {
        line,
        column: position - line_start + 1,
    }
}
