//! Dart's `pattern.dart`: matching built on `try_match`. Dart implements its `Pattern` interface;
//! Rust's `std::str::pattern::Pattern` is unstable, so this is a trait of its own with the same
//! methods.

/// Something that can match a prefix of the input, dart's `RegexpPattern`.
pub trait RegexpPattern {
    /// The end of the longest match of `input[start..end]` that starts at `start`, if any.
    fn try_match(&self, input: &[char], start: usize, end: usize) -> Option<usize>;

    /// The longest match that starts at char `start`. Panics if `start` is past the end of
    /// `input`, where dart throws a `RangeError`.
    fn match_as_prefix<'a>(&'a self, input: &'a str, start: usize) -> Option<RegexpMatch<'a>>
    where
        Self: Sized,
    {
        let chars: Vec<char> = input.chars().collect();
        assert!(
            start <= chars.len(),
            "start {start} is past the end of the input ({} chars)",
            chars.len()
        );
        self.try_match(&chars, start, chars.len())
            .map(|end| RegexpMatch::new(self, input, start, end))
    }

    /// Each match from `start` on, left to right, without overlapping. After an empty match the
    /// search moves on one char.
    fn all_matches<'a>(
        &'a self,
        input: &'a str,
        start: usize,
    ) -> impl Iterator<Item = RegexpMatch<'a>>
    where
        Self: Sized,
    {
        let chars: Vec<char> = input.chars().collect();
        let mut start = start;
        std::iter::from_fn(move || {
            while start <= chars.len() {
                match self.try_match(&chars, start, chars.len()) {
                    None => start += 1,
                    Some(end) => {
                        let found = RegexpMatch::new(self, input, start, end);
                        start = if start < end { end } else { start + 1 };
                        return Some(found);
                    }
                }
            }
            None
        })
    }
}

/// A match of a [`RegexpPattern`], dart's `RegexpMatch`. `start` and `end` count chars.
pub struct RegexpMatch<'a> {
    pub pattern: &'a dyn RegexpPattern,
    pub input: &'a str,
    pub start: usize,
    pub end: usize,
}

impl<'a> RegexpMatch<'a> {
    pub fn new(
        pattern: &'a dyn RegexpPattern,
        input: &'a str,
        start: usize,
        end: usize,
    ) -> RegexpMatch<'a> {
        RegexpMatch {
            pattern,
            input,
            start,
            end,
        }
    }

    /// Always 0: the engine has no capturing groups.
    pub fn group_count(&self) -> usize {
        0
    }

    /// The matched text for group 0, and `None` for any other group.
    pub fn group(&self, group: usize) -> Option<String> {
        (group == 0).then(|| {
            self.input
                .chars()
                .skip(self.start)
                .take(self.end - self.start)
                .collect()
        })
    }

    pub fn groups(&self, groups: &[usize]) -> Vec<Option<String>> {
        groups.iter().map(|&group| self.group(group)).collect()
    }
}
