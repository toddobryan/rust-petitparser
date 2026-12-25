use googletest::prelude::*;
use rust_petitparser::prelude::*;
use rust_petitparser::{assert_failure, assert_success};
use std::rc::Rc;

#[derive(Debug)]
pub struct TabularDefinition {
    quote: Rc<dyn Parser<String>>,
    escape: Rc<dyn Parser<String>>,
    delimiter: Rc<dyn Parser<String>>,
    newline: Rc<dyn Parser<String>>,
}

impl ParserNode for TabularDefinition {
    // Lines separated by newlines, each of them fields separated by delimiters, as in `lines` and
    // `records` below. A field is only approximated: ordinary characters aren't children, so they
    // can't be listed, and nothing says that quotes come in pairs.
    fn shape(&self) -> NodeShape {
        let field = NodeShape::Repeat {
            body: Box::new(NodeShape::Choice(vec![
                NodeShape::Child(self.quote.clone()),
                NodeShape::Child(self.escape.clone()),
            ])),
            separator: None,
            min: 0,
            max: None,
        };
        let records = NodeShape::Repeat {
            body: Box::new(field),
            separator: Some((
                Box::new(NodeShape::Child(self.delimiter.clone())),
                Trailing::Disallowed,
            )),
            min: 0,
            max: None,
        };
        NodeShape::Repeat {
            body: Box::new(records),
            separator: Some((
                Box::new(NodeShape::Child(self.newline.clone())),
                Trailing::Disallowed,
            )),
            min: 0,
            max: None,
        }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![
            self.quote.clone(),
            self.escape.clone(),
            self.delimiter.clone(),
            self.newline.clone(),
        ]
    }

    // Bespoke parser with no dedicated NodeKind variant → the custom catch-all. Its identity is
    // entirely its four config sub-parsers (which structural_eq compares as children), so its own
    // CustomNodeKind is just a type check: two TabularDefinitions are equal iff their children
    // are. This opts TabularDefinition into the linter's equality-based rules.
    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Other(Rc::new(TabularKind))
    }
}

#[derive(Debug)]
struct TabularKind;

impl CustomNodeKind for TabularKind {
    fn eq_custom(&self, other: &dyn CustomNodeKind) -> bool {
        (other as &dyn std::any::Any)
            .downcast_ref::<TabularKind>()
            .is_some()
    }
}

impl Parser<Vec<Vec<String>>> for TabularDefinition {
    fn parse_on(&self, context: &Context) -> ParseResult<Vec<Vec<String>>> {
        self.start().parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<Vec<Vec<String>>>> {
        Rc::new(TabularDefinition {
            quote: r.transformed(&self.quote),
            escape: r.transformed(&self.escape),
            delimiter: r.transformed(&self.delimiter),
            newline: r.transformed(&self.newline),
        })
    }
}

impl TabularDefinition {
    pub fn csv() -> Self {
        TabularDefinition {
            quote: Rc::new(string("\"")),
            escape: Rc::new(string("\"\"").constant("\"".to_string())),
            delimiter: Rc::new(string(",")),
            newline: Rc::new(newline()),
        }
    }

    pub fn tsv() -> Self {
        TabularDefinition {
            quote: Rc::new(failure()),
            escape: Rc::new(seq!(char('\\'), any() => |_, value| match value {
                't' => "\t".to_string(),
                'n' => "\n".to_string(),
                'r' => "\r".to_string(),
                c => c.to_string(),
            })),
            delimiter: Rc::new(string("\t")),
            newline: Rc::new(newline()),
        }
    }

    fn start(&self) -> impl Parser<Vec<Vec<String>>> {
        self.lines().end()
    }

    fn lines(&self) -> impl Parser<Vec<Vec<String>>> {
        self.records()
            .star_sep(self.newline.clone(), Trailing::Disallowed)
    }

    fn records(&self) -> impl Parser<Vec<String>> {
        self.field()
            .star_sep(self.delimiter.clone(), Trailing::Disallowed)
    }

    fn field(&self) -> impl Parser<String> {
        choice!(self.quoted_field(), self.plain_field())
    }

    fn quoted_field(&self) -> impl Parser<String> {
        self.quoted_field_content()
            .skip(self.quote.clone(), self.quote.clone())
    }

    fn quoted_field_content(&self) -> impl Parser<String> {
        self.quoted_field_char()
            .star()
            .map(|v: Vec<String>| v.concat())
    }

    fn quoted_field_char(&self) -> impl Parser<String> {
        choice!(
            self.escape.clone(),
            self.quote.clone().neg().map(|c: char| c.to_string()),
        )
    }

    fn plain_field(&self) -> impl Parser<String> {
        self.plain_field_content()
    }

    fn plain_field_content(&self) -> impl Parser<String> {
        self.plain_field_char()
            .star()
            .map(|v: Vec<String>| v.concat())
    }

    fn plain_field_char(&self) -> impl Parser<String> {
        choice!(
            self.escape.clone(),
            choice!(self.delimiter.clone(), self.newline.clone())
                .neg()
                .map(|c: char| c.to_string()),
        )
    }
}

fn row(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|s| s.to_string()).collect()
}

/// The non-Info issues, as Dart's `linter` reports by default, in the grammar `definition`
/// builds: Dart lints `build()`'s result, which here is `start()`, since the definition's own
/// children are only its four settings.
fn lint(definition: TabularDefinition) -> Vec<String> {
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    linter(Rc::new(definition.start()), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect()
}

#[gtest]
fn csv_linter_reports_nothing() {
    expect_that!(lint(TabularDefinition::csv()), is_empty());
}

#[gtest]
fn tsv_linter_reports_nothing() {
    expect_that!(lint(TabularDefinition::tsv()), is_empty());
}

#[gtest]
fn csv_basic_string() {
    let p = TabularDefinition::csv();
    assert_success!(p, "a", &vec![row(&["a"])], 1);
    assert_success!(p, "ab", &vec![row(&["ab"])], 2);
    assert_success!(p, "abc", &vec![row(&["abc"])], 3);
}

/// `TabularDefinition` is a custom parser, so its `rebuild` is ours to write; the copy must parse
/// the same.
#[gtest]
fn csv_copy_parses_like_the_original() {
    let original: Rc<dyn Parser<Vec<Vec<String>>>> = Rc::new(TabularDefinition::csv());
    let copy = transform(&original, |_| Action::Keep);
    drop(original);
    assert_success!(
        copy,
        "a,\"b,c\"\nd",
        &vec![row(&["a", "b,c"]), row(&["d"])],
        9
    );
}

#[gtest]
fn csv_quoted_string() {
    let p = TabularDefinition::csv();
    assert_success!(p, "\"\"", &vec![row(&[""])], 2);
    assert_success!(p, "\"a\"", &vec![row(&["a"])], 3);
    assert_success!(p, "\"ab\"", &vec![row(&["ab"])], 4);
    assert_success!(p, "\"abc\"", &vec![row(&["abc"])], 5);
    assert_success!(p, "\"\"\"\"", &vec![row(&["\""])], 4);
}

#[gtest]
fn csv_fields() {
    let p = TabularDefinition::csv();
    assert_success!(p, "a", &vec![row(&["a"])], 1);
    assert_success!(p, "a,b", &vec![row(&["a", "b"])], 3);
    assert_success!(p, "a,b,c", &vec![row(&["a", "b", "c"])], 5);
}

#[gtest]
fn csv_fields_empty() {
    let p = TabularDefinition::csv();
    assert_success!(p, "", &vec![row(&[""])], 0);
    assert_success!(p, ",", &vec![row(&["", ""])], 1);
    assert_success!(p, ",,", &vec![row(&["", "", ""])], 2);
}

#[gtest]
fn csv_lines() {
    let p = TabularDefinition::csv();
    assert_success!(p, "a", &vec![row(&["a"])], 1);
    assert_success!(p, "a\nb", &vec![row(&["a"]), row(&["b"])], 3);
    assert_success!(
        p,
        "a\nb\nc",
        &vec![row(&["a"]), row(&["b"]), row(&["c"])],
        5
    );
    assert_success!(p, "\n", &vec![row(&[""]), row(&[""])], 1);
    assert_success!(p, "\n\n", &vec![row(&[""]), row(&[""]), row(&[""])], 2);
}

#[gtest]
fn csv_failures() {
    let p = TabularDefinition::csv();
    assert_failure!(p, "\"abc\"xyz", "end of input expected", 5);
    assert_failure!(p, "\"a\"b\"c\"", "end of input expected", 3);
}

#[gtest]
fn tsv_basic_string() {
    let p = TabularDefinition::tsv();
    assert_success!(p, "a", &vec![row(&["a"])], 1);
    assert_success!(p, "ab", &vec![row(&["ab"])], 2);
    assert_success!(p, "abc", &vec![row(&["abc"])], 3);
}

#[gtest]
fn tsv_escaped_string() {
    let p = TabularDefinition::tsv();
    assert_success!(p, "\\t", &vec![row(&["\t"])], 2);
    assert_success!(p, "\\n", &vec![row(&["\n"])], 2);
    assert_success!(p, "\\r", &vec![row(&["\r"])], 2);
    assert_success!(p, "\\\\", &vec![row(&["\\"])], 2);
}

#[gtest]
fn tsv_fields() {
    let p = TabularDefinition::tsv();
    assert_success!(p, "a", &vec![row(&["a"])], 1);
    assert_success!(p, "a\tb", &vec![row(&["a", "b"])], 3);
    assert_success!(p, "a\tb\tc", &vec![row(&["a", "b", "c"])], 5);
}

#[gtest]
fn tsv_fields_empty() {
    let p = TabularDefinition::tsv();
    assert_success!(p, "", &vec![row(&[""])], 0);
    assert_success!(p, "\t", &vec![row(&["", ""])], 1);
    assert_success!(p, "\t\t", &vec![row(&["", "", ""])], 2);
}

#[gtest]
fn tsv_lines() {
    let p = TabularDefinition::tsv();
    assert_success!(p, "a", &vec![row(&["a"])], 1);
    assert_success!(p, "a\nb", &vec![row(&["a"]), row(&["b"])], 3);
    assert_success!(
        p,
        "a\nb\nc",
        &vec![row(&["a"]), row(&["b"]), row(&["c"])],
        5
    );
    assert_success!(p, "\n", &vec![row(&[""]), row(&[""])], 1);
    assert_success!(p, "\n\n", &vec![row(&[""]), row(&[""]), row(&[""])], 2);
}
