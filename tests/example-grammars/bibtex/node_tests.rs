//! Dart's `test/bibtex/node_test.dart`.

use googletest::prelude::*;

use super::field_tests::hash_of;
use super::helpers::{parse_document, parse_node};
use super::node::*;

/// The one node of `input`, parsed as a whole document.
fn reparsed(input: &str) -> BibTeXNode {
    let nodes = parse_document(input);
    assert_eq!(nodes.len(), 1, "{nodes:?}");
    nodes.into_iter().next().unwrap()
}

// BibTeXEntry

#[gtest]
fn entry_basic_properties() {
    let entry = BibTeXEntry::new(
        "article",
        "knuth1984",
        vec![BibTeXField::new("title", "{Literate Programming}")],
    );
    expect_that!(entry.r#type, eq("article"));
    expect_that!(entry.key, eq("knuth1984"));
    expect_that!(entry.fields.len(), eq(1));
    expect_that!(entry.fields[0].key(), eq("title"));
}

#[gtest]
fn entry_default_empty_fields() {
    let entry = BibTeXEntry {
        r#type: "misc".to_string(),
        key: "empty".to_string(),
        ..Default::default()
    };
    expect_that!(entry.r#type, eq("misc"));
    expect_that!(entry.key, eq("empty"));
    expect_that!(entry.fields, is_empty());
}

#[gtest]
fn entry_lookup_methods_on_parsed_entry() {
    let BibTeXNode::Entry(entry) = parse_node("@article{k, Title = {My Title}, author = \"Me\"}")
    else {
        panic!("expected an entry");
    };
    expect_that!(entry.get("Title"), some(eq("My Title")));
    expect_that!(entry.get("title"), some(eq("My Title")));
    expect_that!(entry.get("AUTHOR"), some(eq("Me")));
    let title = entry.get_field("title").unwrap();
    expect_that!(title.raw_key, eq("Title"));
    expect_that!(title.raw_value, eq("{My Title}"));
    expect_that!(title.key(), eq("title"));
    expect_that!(title.value(), eq("My Title"));
    expect_that!(
        entry.get_field("Author").map(BibTeXField::value),
        some(eq("Me"))
    );
    expect_that!(entry.get_field("unknown"), none());
    expect_that!(entry.get_raw("title"), some(eq("{My Title}")));
    expect_that!(entry.get_raw("unknown"), none());
    expect_true!(entry.contains_field("title"));
    expect_true!(entry.contains_field("author"));
    expect_false!(entry.contains_field("unknown"));
}

#[gtest]
fn entry_normalized_fields_from_parsed_entry() {
    let input = concat!(
        "@inproceedings{Reng10c,\n",
        "\tTitle = \"Practical Dynamic Grammars for Dynamic Languages\",\n",
        "\tAuthor = {Lukas Renggli and St\\'ephane Ducasse and Tudor G\\^irba and Oscar Nierstrasz},\n",
        "\tMonth = jun,\n",
        "\tYear = 2010,\n",
        "\tUrl = {http://scg.unibe.ch/archive/papers/Reng10cDynamicGrammars.pdf}}",
    );
    let BibTeXNode::Entry(entry) = parse_node(input) else {
        panic!("expected an entry");
    };
    expect_that!(
        entry.get("title"),
        some(eq("Practical Dynamic Grammars for Dynamic Languages"))
    );
    expect_that!(
        entry.get("author"),
        some(eq(
            "Lukas Renggli and Stéphane Ducasse and Tudor Gîrba and Oscar Nierstrasz"
        ))
    );
    expect_that!(entry.get("month"), some(eq("jun")));
    expect_that!(entry.get("year"), some(eq("2010")));
    expect_that!(
        entry.get("url"),
        some(eq(
            "http://scg.unibe.ch/archive/papers/Reng10cDynamicGrammars.pdf"
        ))
    );
    let title = entry.get_field("title").unwrap();
    expect_that!(
        title.value(),
        eq("Practical Dynamic Grammars for Dynamic Languages")
    );
    expect_that!(title.key(), eq("title"));
}

#[gtest]
fn entry_to_string_formatting() {
    let entry = BibTeXEntry::new(
        "misc",
        "k1",
        vec![
            BibTeXField::new("author", "John Doe"),
            BibTeXField::new("year", "2024"),
        ],
    );
    expect_that!(
        entry.to_string(),
        eq("@misc{k1,\n\tauthor = John Doe,\n\tyear = 2024}")
    );
}

#[gtest]
fn entry_equality_and_hash() {
    let entry = |r#type: &str, key: &str, title: &str| {
        BibTeXEntry::new(r#type, key, vec![BibTeXField::new("title", title)])
    };
    let e1 = entry("article", "k1", "T1");
    let e2 = entry("article", "k1", "T1");
    expect_that!(e1, eq(&e2));
    expect_that!(hash_of(&e1), eq(hash_of(&e2)));
    expect_that!(e1, not(eq(&entry("book", "k1", "T1"))));
    expect_that!(e1, not(eq(&entry("article", "k2", "T1"))));
    expect_that!(e1, not(eq(&entry("article", "k1", "T2"))));
}

// BibTeXString

#[gtest]
fn string_properties_to_string_equality_and_round_trip() {
    let s1 = BibTeXString::new(BibTeXField::new("aij", "\"Artificial Intelligence\""));
    let s2 = BibTeXString::new(BibTeXField::new("aij", "\"Artificial Intelligence\""));
    let s3 = BibTeXString::new(BibTeXField::new("other", "\"Artificial Intelligence\""));
    expect_that!(s1.field.key(), eq("aij"));
    expect_that!(s1.field.value(), eq("Artificial Intelligence"));
    expect_that!(
        s1.to_string(),
        eq("@string{aij = \"Artificial Intelligence\"}")
    );
    expect_that!(s1, eq(&s2));
    expect_that!(hash_of(&s1), eq(hash_of(&s2)));
    expect_that!(s1, not(eq(&s3)));
    expect_that!(
        reparsed(&s1.to_string()),
        eq(&BibTeXNode::String(s1.clone()))
    );
}

// BibTeXPreamble

#[gtest]
fn preamble_properties_to_string_equality_and_round_trip() {
    let p1 = BibTeXPreamble::new("\"Maintained hermetically\"");
    let p2 = BibTeXPreamble::new("\"Maintained hermetically\"");
    let p3 = BibTeXPreamble::new("\"Other\"");
    expect_that!(p1.value, eq("\"Maintained hermetically\""));
    expect_that!(p1.to_string(), eq("@preamble{\"Maintained hermetically\"}"));
    expect_that!(p1, eq(&p2));
    expect_that!(hash_of(&p1), eq(hash_of(&p2)));
    expect_that!(p1, not(eq(&p3)));
    expect_that!(
        reparsed(&p1.to_string()),
        eq(&BibTeXNode::Preamble(p1.clone()))
    );
}

// BibTeXComment

#[gtest]
fn comment_properties_to_string_equality_and_round_trip() {
    let c1 = BibTeXComment::new("% Hello");
    let c2 = BibTeXComment::new("% Hello");
    let c3 = BibTeXComment::new("@comment{Other}");
    expect_that!(c1.text, eq("% Hello"));
    expect_that!(c1.to_string(), eq("% Hello"));
    expect_that!(c1, eq(&c2));
    expect_that!(hash_of(&c1), eq(hash_of(&c2)));
    expect_that!(c1, not(eq(&c3)));
    expect_that!(
        reparsed(&c1.to_string()),
        eq(&BibTeXNode::Comment(c1.clone()))
    );
    expect_that!(
        reparsed(&c3.to_string()),
        eq(&BibTeXNode::Comment(c3.clone()))
    );
}
