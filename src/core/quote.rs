//! How default messages quote what a parser expected or found.

/// `text` in backticks, as Rust's own messages quote code, with control characters escaped so a
/// newline reads as `\n`. Everything else, quotes, backslashes and non-ASCII letters included, is
/// written as it is.
///
/// Dart quotes with double quotes (`"begin" expected`); we chose backticks (2026-12-23), the way
/// Rust quotes code.
pub(crate) fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('`');
    for c in text.chars() {
        if c.is_control() {
            quoted.extend(c.escape_debug());
        } else {
            quoted.push(c);
        }
    }
    quoted.push('`');
    quoted
}

/// `c` in backticks, escaped as [`quoted`] escapes it.
pub(crate) fn quoted_char(c: char) -> String {
    quoted(c.encode_utf8(&mut [0; 4]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_control_characters_only() {
        assert_eq!(quoted("begin"), "`begin`");
        assert_eq!(quoted("a\nb\t"), "`a\\nb\\t`");
        assert_eq!(quoted(r#"\d+ "x" 'y'"#), r#"`\d+ "x" 'y'`"#);
        assert_eq!(quoted("é\u{200b}"), "`é\u{200b}`");
        assert_eq!(quoted_char('\0'), "`\\0`");
        assert_eq!(quoted_char('\''), "`'`");
    }
}
