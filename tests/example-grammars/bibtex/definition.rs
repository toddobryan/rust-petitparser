//! Dart's `definition.dart` and `parser.dart`: the grammar of a BibTeX file.
//!
//! Adapted, as Dart's is, from the grammar Oscar Nierstrasz published at
//! <https://twitter.com/onierstrasz/status/1621600391946289155>.

use rust_petitparser::prelude::*;

use super::node::*;

/// Whether `name` is an entry type, not one of the directives `@string`, `@comment` and
/// `@preamble`, in any case. A longer name such as `commentary` is an entry.
fn is_entry_type(name: &str) -> bool {
    !["string", "comment", "preamble"]
        .iter()
        .any(|directive| name.eq_ignore_ascii_case(directive))
}

#[grammar]
pub mod bib_te_x_definition {
    pub fn start() -> impl Parser<Vec<BibTeXNode>> {
        nodes().end()
    }

    // Nodes

    pub fn nodes() -> impl Parser<Vec<BibTeXNode>> {
        seq2(node().star(), trailing_comment().opt())
            .map2(|mut items, trailing| {
                items.extend(trailing.map(BibTeXNode::Comment));
                items
            })
            .trim()
    }

    /// A single top-level node: Dart's `bibtexNodeParser` is built from this rule.
    pub fn node() -> impl Parser<BibTeXNode> {
        choice!(
            at_node(),
            line_comment().map(BibTeXNode::Comment),
            text_comment().map(BibTeXNode::Comment),
        )
        .trim()
    }

    fn at_node() -> impl Parser<BibTeXNode> {
        choice!(
            comment_directive().map(BibTeXNode::Comment),
            string_directive().map(BibTeXNode::String),
            preamble_directive().map(BibTeXNode::Preamble),
            entry_directive().map(BibTeXNode::Entry),
        )
        .skip_left(char('@'))
    }

    // Directives

    fn comment_directive() -> impl Parser<BibTeXComment> {
        seq3(
            string_ignore_case("comment"),
            letter().not(),
            delimited_block().skip_left(whitespace().star()),
        )
        .map3(|keyword, _, body| BibTeXComment::new(format!("@{keyword}{body}")))
    }

    fn string_directive() -> impl Parser<BibTeXString> {
        seq3(
            string_ignore_case("string"),
            letter().not(),
            choice!(
                seq3(char('{'), field().trim(), char('}')).map3(|_, field, _| field),
                seq3(char('('), field().trim(), char(')')).map3(|_, field, _| field),
            )
            .skip_left(whitespace().star()),
        )
        .map3(|_, _, field| BibTeXString::new(field))
    }

    fn preamble_directive() -> impl Parser<BibTeXPreamble> {
        seq3(
            string_ignore_case("preamble"),
            letter().not(),
            delimited_block().skip_left(whitespace().star()),
        )
        // The delimiters are one byte each.
        .map3(|_, _, body| BibTeXPreamble::new(body[1..body.len() - 1].trim()))
    }

    // Entries

    /// A single entry, such as `@article{key, ...}`.
    pub fn entry() -> impl Parser<BibTeXEntry> {
        entry_directive().skip_left(char('@'))
    }

    fn entry_directive() -> impl Parser<BibTeXEntry> {
        seq5(
            type_token().only_if_with_message(
                |name| is_entry_type(name),
                "entry type expected".to_string(),
            ),
            char('{').trim(),
            cite_key().skip_right(whitespace().star()),
            seq2(char(',').skip_right(whitespace().star()), fields())
                .map2(|_, fields| fields)
                .opt_with(Vec::new()),
            char('}').skip_left(whitespace().star()),
        )
        .map5(|r#type, _, key, fields, _| BibTeXEntry::new(r#type, key, fields))
    }

    // Fields

    fn fields() -> impl Parser<Vec<BibTeXField>> {
        field()
            .star_sep(char(',').trim(), Trailing::Disallowed)
            .skip_right(char(',').trim().opt())
    }

    fn field() -> impl Parser<BibTeXField> {
        seq3(field_name().trim(), char('=').trim(), field_value())
            .map3(|key, _, value| BibTeXField::new(key, value))
    }

    fn field_value() -> impl Parser<String> {
        seq2(
            field_value_part(),
            seq2(
                seq3(
                    whitespace().star_string(),
                    char('#'),
                    whitespace().star_string(),
                )
                .map3(|before, op, after| format!("{before}{op}{after}")),
                field_value_part(),
            )
            .map2(|separator, part| separator + &part)
            .star(),
        )
        .map2(|first, rest| first + &rest.concat())
    }

    fn field_value_part() -> impl Parser<String> {
        choice!(
            field_value_in_quotes(),
            field_value_in_braces(),
            raw_string()
        )
    }

    // Quoted strings

    fn field_value_in_quotes() -> impl Parser<String> {
        seq3(char('"'), field_string_within_quotes(), char('"'))
            .input_with_message("quoted string expected".to_string())
    }

    fn field_string_within_quotes() -> impl Parser<Vec<()>> {
        choice_unit!(field_char_within_quotes(), escape_char()).star()
    }

    fn field_char_within_quotes() -> impl Parser<String> {
        pattern("^\\\"").plus_string()
    }

    // Braced strings

    fn field_value_in_braces() -> impl Parser<String> {
        seq3(char('{'), field_string_within_braces(), char('}'))
            .input_with_message("braced string expected".to_string())
    }

    fn field_string_within_braces() -> impl Parser<Vec<()>> {
        choice_unit!(
            field_char_within_braces(),
            escape_char(),
            seq3(char('{'), field_string_within_braces(), char('}')),
        )
        .star()
    }

    fn field_char_within_braces() -> impl Parser<String> {
        pattern("^\\{}").plus_string()
    }

    // Parenthesized strings

    fn delimited_block() -> impl Parser<String> {
        choice!(field_value_in_braces(), parenthesized_block())
    }

    fn parenthesized_block() -> impl Parser<String> {
        seq3(char('('), pattern("^)").star_string(), char(')'))
            .input_with_message("parenthesized string expected".to_string())
    }

    // Comments

    fn line_comment() -> impl Parser<BibTeXComment> {
        line_comment_text()
            .skip_right(newline())
            .map(BibTeXComment::new)
    }

    fn text_comment() -> impl Parser<BibTeXComment> {
        text_comment_body()
            .skip_right(choice_unit!(newline(), any_of("@%").and()))
            .map(|text| BibTeXComment::new(text.trim_end()))
    }

    fn trailing_comment() -> impl Parser<BibTeXComment> {
        choice!(line_comment_text(), text_comment_body())
            .map(|text| BibTeXComment::new(text.trim_end()))
    }

    // Basic strings. Dart keeps these in fields; `type` is `type_token` here, since `type` is a
    // keyword.

    fn type_token() -> impl Parser<String> {
        letter().with_message("type expected").plus_string()
    }

    fn cite_key() -> impl Parser<String> {
        pattern("^ \t\n\r,{}()")
            .with_message("citation key expected")
            .plus_string()
    }

    fn field_name() -> impl Parser<String> {
        pattern("a-zA-Z0-9_-")
            .with_message("field name expected")
            .plus_string()
    }

    fn raw_string() -> impl Parser<String> {
        pattern("^ \t\n\r\"#%'(),={}")
            .with_message("raw string expected")
            .plus_string()
    }

    // Other tokens

    fn escape_char() -> impl Parser<(char, char)> {
        seq2(char('\\'), any())
    }

    fn line_comment_text() -> impl Parser<String> {
        seq2(char('%'), pattern("^\r\n").star_string())
            .input_with_message("line comment expected".to_string())
    }

    fn text_comment_body() -> impl Parser<String> {
        pattern("^@%\r\n").plus_string()
    }
}
