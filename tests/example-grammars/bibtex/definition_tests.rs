//! Dart's `test/bibtex/definition_test.dart`.

use googletest::prelude::*;

use super::definition::BibTeXDefinition;
use super::helpers::{document_fails, lint, parse_document};
use super::node::*;

const REN10C: &str = concat!(
    "@inproceedings{Reng10c,\n",
    "\tTitle = \"Practical Dynamic Grammars for Dynamic Languages\",\n",
    "\tAuthor = {Lukas Renggli and St\\'ephane Ducasse and Tudor G\\^irba and Oscar Nierstrasz},\n",
    "\tMonth = jun,\n",
    "\tYear = 2010,\n",
    "\tUrl = {http://scg.unibe.ch/archive/papers/Reng10cDynamicGrammars.pdf}}",
);

/// The one node `input` holds, which has to be an entry.
fn single_entry(input: &str) -> BibTeXEntry {
    let nodes = parse_document(input);
    assert_eq!(nodes.len(), 1, "{nodes:?}");
    match nodes.into_iter().next() {
        Some(BibTeXNode::Entry(entry)) => entry,
        other => panic!("expected an entry, got {other:?}"),
    }
}

fn entries(input: &str) -> Vec<BibTeXEntry> {
    parse_document(input)
        .into_iter()
        .filter_map(|node| node.as_entry().cloned())
        .collect()
}

fn comment(text: &str) -> BibTeXNode {
    BibTeXNode::Comment(BibTeXComment::new(text))
}

#[gtest]
fn linter_reports_nothing() {
    let definition = BibTeXDefinition::new();
    let excluded = ["Duplicate parser"];
    expect_that!(lint(BibTeXDefinition::new(), &excluded), is_empty());
    expect_that!(lint(definition.node(), &excluded), is_empty());
    expect_that!(lint(definition.entry(), &excluded), is_empty());
}

// grammar

#[gtest]
fn grammar_raw_preserves_original_values() {
    let entry = single_entry(REN10C);
    expect_that!(entry.r#type, eq("inproceedings"));
    expect_that!(entry.key, eq("Reng10c"));
    expect_that!(
        entry.fields,
        eq(&vec![
            BibTeXField::new(
                "Title",
                "\"Practical Dynamic Grammars for Dynamic Languages\""
            ),
            BibTeXField::new(
                "Author",
                "{Lukas Renggli and St\\'ephane Ducasse and Tudor G\\^irba and Oscar Nierstrasz}"
            ),
            BibTeXField::new("Month", "jun"),
            BibTeXField::new("Year", "2010"),
            BibTeXField::new(
                "Url",
                "{http://scg.unibe.ch/archive/papers/Reng10cDynamicGrammars.pdf}"
            ),
        ])
    );
}

#[gtest]
fn grammar_to_string_round_trips_via_raw() {
    expect_that!(single_entry(REN10C).to_string(), eq(REN10C));
}

#[gtest]
fn grammar_readme_example() {
    let entries = entries(
        "@inproceedings{Reng10c,\n\
         \x20 title = \"Practical Dynamic Grammars for Dynamic Languages\",\n\
         \x20 author = \"Lukas Renggli and Stéphane Ducasse and Tudor Gîrba and Oscar Nierstrasz\",\n\
         \x20 year = 2010\n\
         }",
    );
    assert_that!(entries.len(), eq(1));
    let entry = &entries[0];
    expect_that!(entry.key, eq("Reng10c"));
    expect_that!(entry.r#type, eq("inproceedings"));
    expect_that!(
        entry.fields,
        eq(&vec![
            BibTeXField::new(
                "title",
                "\"Practical Dynamic Grammars for Dynamic Languages\""
            ),
            BibTeXField::new(
                "author",
                "\"Lukas Renggli and Stéphane Ducasse and Tudor Gîrba and Oscar Nierstrasz\""
            ),
            BibTeXField::new("year", "2010"),
        ])
    );
    let author = "Lukas Renggli and Stéphane Ducasse and Tudor Gîrba and Oscar Nierstrasz";
    expect_that!(
        entry.get("title"),
        some(eq("Practical Dynamic Grammars for Dynamic Languages"))
    );
    expect_that!(entry.get("author"), some(eq(author)));
    expect_that!(entry.get("year"), some(eq("2010")));
    expect_that!(
        entry.get_field("title").map(BibTeXField::value),
        some(eq("Practical Dynamic Grammars for Dynamic Languages"))
    );
    expect_that!(
        entry.get_field("author").map(BibTeXField::value),
        some(eq(author))
    );
    expect_that!(
        entry.get_field("year").map(BibTeXField::value),
        some(eq("2010"))
    );
}

#[gtest]
fn grammar_entry_type_supports_uppercase_and_mixed_case() {
    let entry = single_entry("@ARTICLE{k1, title = \"A\"}");
    expect_that!(entry.r#type, eq("ARTICLE"));
    expect_that!(entry.key, eq("k1"));
    expect_that!(entry.get("title"), some(eq("A")));
}

#[gtest]
fn grammar_entry_type_starting_with_directive_prefix_parses_as_entry() {
    let entry = single_entry("@commentary{c1, title = \"Note\"}");
    expect_that!(entry.r#type, eq("commentary"));
    expect_that!(entry.key, eq("c1"));
    expect_that!(entry.get("title"), some(eq("Note")));
}

#[gtest]
fn grammar_macro_names_with_underscores_hyphens_and_ampersands() {
    let source = "@article{a1,\n\
                  \tjournal = TOG_SIGGRAPHASIA,\n\
                  \tvenue = CG&A,\n\
                  \tpublisher = dagstuhl-lzi}";
    let entry = single_entry(source);
    expect_that!(entry.get("journal"), some(eq("TOG_SIGGRAPHASIA")));
    expect_that!(entry.get("venue"), some(eq("CG&A")));
    expect_that!(entry.get("publisher"), some(eq("dagstuhl-lzi")));
    expect_that!(entry.to_string(), eq(source));
}

#[gtest]
fn grammar_string_concatenation_with_hash_preserves_raw_value() {
    let source = "@incollection{AarKorMic2005,\n\
                  \tauthor = Aarts #and# Korst_JHM #and# {Last, First},\n\
                  \tnote = {Supervised by } # Knowles}";
    let entry = single_entry(source);
    expect_that!(
        entry.get_raw("author"),
        some(eq("Aarts #and# Korst_JHM #and# {Last, First}"))
    );
    expect_that!(
        entry.get_raw("note"),
        some(eq("{Supervised by } # Knowles"))
    );
    expect_that!(entry.to_string(), eq(source));
}

#[gtest]
fn grammar_citation_keys_with_plus_and_bar_parse_cleanly() {
    let keys: Vec<String> = entries(
        "@article{Mattausch:2015:CHC+RT, year = 2015}\n\
         @inproceedings{Plachetka:1998:POV||RAY, year = 1998}",
    )
    .into_iter()
    .map(|entry| entry.key)
    .collect();
    expect_that!(
        keys,
        elements_are![eq("Mattausch:2015:CHC+RT"), eq("Plachetka:1998:POV||RAY")]
    );
}

// dashes in grammar

#[gtest]
fn dashes_raw_preserves_two() {
    let entry = single_entry("@article{foo, pages = {10--20}}");
    let field = entry.get_field("pages").unwrap();
    expect_that!(field, eq(&BibTeXField::new("pages", "{10--20}")));
    expect_that!(field.raw_key, eq("pages"));
    expect_that!(field.raw_value, eq("{10--20}"));
}

#[gtest]
fn dashes_raw_preserves_three() {
    let entry = single_entry("@article{foo, title = {A---B}}");
    let field = entry.get_field("title").unwrap();
    expect_that!(field, eq(&BibTeXField::new("title", "{A---B}")));
    expect_that!(field.raw_key, eq("title"));
    expect_that!(field.raw_value, eq("{A---B}"));
}

#[gtest]
fn dashes_single_hyphens_are_preserved() {
    let entry = single_entry("@article{foo, note = {well-known}}");
    let field = entry.get_field("note").unwrap();
    expect_that!(field, eq(&BibTeXField::new("note", "{well-known}")));
    expect_that!(field.raw_key, eq("note"));
    expect_that!(field.raw_value, eq("{well-known}"));
}

// directives, comments, and interstitial content

#[gtest]
fn tex_style_percent_comments_before_between_and_after_entries() {
    let input = "%%%%% File Header Comment %%%%%\n\
                 % Another line of comment\n\
                 @article{a1,\n\
                 \x20 title = \"Paper 1\"\n\
                 }\n\
                 % Comment between entries\n\
                 %%%%% Section 2 %%%%%\n\
                 @book{b1,\n\
                 \x20 title = \"Book 1\",\n\
                 }\n\
                 % Trailing comment at EOF without newline";
    expect_that!(
        parse_document(input),
        eq(&vec![
            comment("%%%%% File Header Comment %%%%%"),
            comment("% Another line of comment"),
            BibTeXNode::Entry(BibTeXEntry::new(
                "article",
                "a1",
                vec![BibTeXField::new("title", "\"Paper 1\"")]
            )),
            comment("% Comment between entries"),
            comment("%%%%% Section 2 %%%%%"),
            BibTeXNode::Entry(BibTeXEntry::new(
                "book",
                "b1",
                vec![BibTeXField::new("title", "\"Book 1\"")]
            )),
            comment("% Trailing comment at EOF without newline"),
        ])
    );
}

#[gtest]
fn comment_string_and_preamble_directives_produce_typed_nodes() {
    let input = "@comment{This is an unstructured freeform comment without key}\n\
                 @string{aij = \"Artificial Intelligence\"}\n\
                 @STRING(tcs = {Theoretical Computer Science})\n\
                 @article{k1, title = \"Title 1\"}\n\
                 @comment(Another comment enclosed in parentheses)\n\
                 @preamble{\"LaTeX preamble\"}\n\
                 @PREAMBLE(Parens preamble)\n\
                 @COMMENT{Uppercase comment}\n\
                 @book{k2, title = \"Title 2\"}\n";
    expect_that!(
        parse_document(input),
        eq(&vec![
            comment("@comment{This is an unstructured freeform comment without key}"),
            BibTeXNode::String(BibTeXString::new(BibTeXField::new(
                "aij",
                "\"Artificial Intelligence\""
            ))),
            BibTeXNode::String(BibTeXString::new(BibTeXField::new(
                "tcs",
                "{Theoretical Computer Science}"
            ))),
            BibTeXNode::Entry(BibTeXEntry::new(
                "article",
                "k1",
                vec![BibTeXField::new("title", "\"Title 1\"")]
            )),
            comment("@comment(Another comment enclosed in parentheses)"),
            BibTeXNode::Preamble(BibTeXPreamble::new("\"LaTeX preamble\"")),
            BibTeXNode::Preamble(BibTeXPreamble::new("Parens preamble")),
            comment("@COMMENT{Uppercase comment}"),
            BibTeXNode::Entry(BibTeXEntry::new(
                "book",
                "k2",
                vec![BibTeXField::new("title", "\"Title 2\"")]
            )),
        ])
    );
}

#[gtest]
fn empty_and_whitespace_only_input_yields_empty_list() {
    expect_that!(parse_document(""), is_empty());
    expect_that!(parse_document("   \n\t  \r\n  "), is_empty());
}

#[gtest]
fn comment_only_input_yields_comment_nodes() {
    expect_that!(
        parse_document("% only comments\n% another line\n"),
        eq(&vec![comment("% only comments"), comment("% another line")])
    );
    expect_that!(
        parse_document("@comment{just a comment}"),
        eq(&vec![comment("@comment{just a comment}")])
    );
    expect_that!(
        parse_document("@comment(parenthesized)"),
        eq(&vec![comment("@comment(parenthesized)")])
    );
}

#[gtest]
fn entries_with_trailing_commas_in_fields() {
    let entry = single_entry(
        "@article{trailing1,\n\
         \x20 author = \"Someone\",\n\
         \x20 title = \"Something\",\n\
         \x20 year = 2024,\n\
         }\n",
    );
    expect_that!(entry.key, eq("trailing1"));
    expect_that!(entry.fields.len(), eq(3));
    expect_that!(entry.get("year"), some(eq("2024")));
    expect_that!(
        entry.get_field("year").map(BibTeXField::value),
        some(eq("2024"))
    );
}

#[gtest]
fn entries_with_no_fields() {
    let e1 = single_entry("@misc{empty1,}");
    let e2 = single_entry("@misc{empty2}");
    expect_that!(e1.key, eq("empty1"));
    expect_that!(e2.key, eq("empty2"));
    expect_that!(e1.fields, is_empty());
    expect_that!(e2.fields, is_empty());
}

#[gtest]
fn arbitrary_preamble_text_outside_entries_becomes_comment() {
    let input = "This is some arbitrary preamble text written at the top of the file.\n\
                 BibTeX ignores all text outside entries.\n\
                 \n\
                 @misc{k1, title = \"First\"}\n\
                 \n\
                 And here is some text between entries explaining things.\n\
                 \n\
                 @misc{k2, title = \"Second\"}\n\
                 \n\
                 End of bibliography notes.\n";
    let nodes = parse_document(input);
    assert_that!(nodes.len(), eq(6));
    expect_true!(matches!(nodes[0], BibTeXNode::Comment(_)));
    expect_true!(matches!(nodes[1], BibTeXNode::Comment(_)));
    expect_true!(matches!(&nodes[2], BibTeXNode::Entry(e) if e.key == "k1"));
    expect_true!(matches!(nodes[3], BibTeXNode::Comment(_)));
    expect_true!(matches!(&nodes[4], BibTeXNode::Entry(e) if e.key == "k2"));
    expect_true!(matches!(nodes[5], BibTeXNode::Comment(_)));
}

// failures

fn all_fail(inputs: &[&str]) {
    for input in inputs {
        expect_true!(document_fails(input), "{input:?}");
    }
}

#[gtest]
fn failure_incomplete_entry() {
    all_fail(&["@", "@article", "@article{", "@article{foo,"]);
}

#[gtest]
fn failure_missing_closing_brace() {
    all_fail(&["@article{foo, bar = \"baz\""]);
}

#[gtest]
fn failure_invalid_type_or_key() {
    all_fail(&["@123{foo,}", "@article{, bar = \"baz\"}"]);
}

#[gtest]
fn failure_unterminated_string() {
    all_fail(&["@article{foo, bar = \"baz}", "@article{foo, bar = {baz}"]);
}

#[gtest]
fn failure_invalid_or_incomplete_directives() {
    all_fail(&["@string{bad}", "@preamble{unclosed", "@comment{unclosed"]);
}
