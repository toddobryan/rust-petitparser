//! Dart's `test/bibtex/parser_test.dart`, except for the streaming tests (`parseStream`,
//! `parseStreamChunks`, `parseWith` and recovery with `onError`), since we don't port streaming,
//! and the test that reads `web/bibtex/bibtex.html`, which isn't part of this port. Where Dart
//! uses `parseIterable` on a whole file, these tests parse the whole document, which gives the
//! same nodes for a file without errors. `scg_bib_size_and_round_trip` is ours: Dart's earlier
//! test suite fetched `scg.bib`, and v7.3.0 replaced it with the fixtures below.

use googletest::prelude::*;

use super::helpers::{parse_document, parse_node};
use super::node::*;

/// Dart's `syntheticBibTeX`: entries of every type, directives, escapes and nested braces.
const SYNTHETIC_BIBTEX: &str = r#"@article{Knuth1984,
	author = {Donald E. Knuth},
	title = {Literate Programming},
	journal = {The Computer Journal},
	volume = {27},
	number = {2},
	pages = {97--111},
	year = 1984,
	month = may,
	url = {https://doi.org/10.1093/comjnl/27.2.97}
}

@book{Abelson1996,
	author = "Harold Abelson and Gerald Jay Sussman",
	title = "Structure and Interpretation of Computer Programs",
	publisher = "MIT Press",
	year = "1996",
	address = "Cambridge, MA",
	isbn = "0-262-01153-0"
}

@inproceedings{Reng10c,
	title = "Practical Dynamic Grammars for Dynamic Languages",
	author = {Lukas Renggli and St\'ephane Ducasse and Tudor G\^irba and Oscar Nierstrasz},
	booktitle = "Proceedings of the 9th International Conference on Dynamic Languages",
	series = {ICDL '10},
	pages = {1---10},
	year = 2010,
	publisher = {ACM}
}

@misc{Renggli2024,
	author = {Lukas Renggli},
	title = {PetitParser: Dynamic Grammars for Dart},
	howpublished = {https://github.com/petitparser/dart-petitparser},
	year = 2024,
	note = {well-known}
}

@techreport{Steele1980,
	author = {Guy L. {Steele} Jr.},
	title = {The Definition and Implementation of a Computer Programming Language Based on Constraints},
	institution = {MIT AI Lab},
	number = {AI-TR-595},
	year = 1980
}

@phdthesis{Fielding2000,
	author = {Roy Thomas Fielding},
	title = {Architectural Styles and the Design of Network-based Software Architectures},
	school = {University of California, Irvine},
	year = 2000
}

@mastersthesis{Shannon1938,
	author = {Claude E. Shannon},
	title = {A Symbolic Analysis of Relay and Switching Circuits},
	school = {Massachusetts Institute of Technology},
	year = 1938
}

@proceedings{PLDI1990,
	title = {Proceedings of the ACM SIGPLAN Conference on Programming Language Design and Implementation},
	editor = {John Backus},
	year = 1990,
	publisher = {ACM}
}

@manual{DartSpec2023,
	title = {Dart Programming Language Specification},
	organization = {Google Inc.},
	edition = {7th},
	year = 2023
}

@comment{Synthetic comment for hermetic test verification}

@string{StrACM = {Association for Computing Machinery}}

@preamble{"Maintained hermetically for PetitParserExamples test suite"}
"#;

/// Dart's `realWorldFixture`, in the style of `literatur.bib`.
const REAL_WORLD_FIXTURE: &str = r#"%%%%% Actual bibliography entries.
% See README.md before adding entries.
@Misc{abadi-et-al-misc2015,
  author =       "Mart{\'i}n Abadi and Ashish Agarwal and Jeffrey Dean",
  title =        "{TensorFlow}: Large-Scale Machine Learning on Heterogeneous Systems",
  howpublished = "\url{https://tensorflow.org/}",
  year =         "2015"
}

@InProceedings{abbe-et-al-neurips2024,
  author =       "Emmanuel Abbe and Samy Bengio",
  title =        "How Far Can Transformers Reason?",
  crossref =     "neurips2024",
  pages =        "27850--27895"
}

@Article{aljazzar-leue-aij2011,
  author =       "Husain Aljazzar and Stefan Leue",
  title =        "K*: A Heuristic Search Algorithm for Finding the K Shortest Paths",
  journal =      aij,
  year =         "2011",
  volume =       "175",
  number =       "18",
  pages =        "2129--2154",
}
"#;

fn entries_of(nodes: &[BibTeXNode]) -> Vec<&BibTeXEntry> {
    nodes.iter().filter_map(BibTeXNode::as_entry).collect()
}

fn entry_with_key<'a>(entries: &[&'a BibTeXEntry], key: &str) -> &'a BibTeXEntry {
    entries
        .iter()
        .find(|entry| entry.key == key)
        .unwrap_or_else(|| panic!("no entry {key}"))
}

// bibtexNodeParser

#[gtest]
fn node_parser_parses_a_single_entry() {
    let BibTeXNode::Entry(entry) = parse_node("@article{k1, title = \"Hello\"}") else {
        panic!("expected an entry");
    };
    expect_that!(entry.key, eq("k1"));
    expect_that!(entry.get("title"), some(eq("Hello")));
}

// streaming and progressive iteration: only the `parseIterable` test, as a whole document

#[gtest]
fn all_node_types_in_order() {
    let input = "% Header\n\
                 @article{e1, title = \"First\"}\n\
                 % Middle\n\
                 @string{s1 = \"Macro\"}\n\
                 @book{e2, title = \"Second\"}\n\
                 @preamble{\"Preamble\"}\n\
                 % Tail\n\
                 @misc{e3, title = \"Third\"}\n";
    let nodes = parse_document(input);
    assert_that!(nodes.len(), eq(8));
    expect_true!(matches!(nodes[0], BibTeXNode::Comment(_)));
    expect_true!(matches!(&nodes[1], BibTeXNode::Entry(e) if e.key == "e1"));
    expect_true!(matches!(nodes[2], BibTeXNode::Comment(_)));
    expect_true!(matches!(nodes[3], BibTeXNode::String(_)));
    expect_true!(matches!(&nodes[4], BibTeXNode::Entry(e) if e.key == "e2"));
    expect_true!(matches!(nodes[5], BibTeXNode::Preamble(_)));
    expect_true!(matches!(nodes[6], BibTeXNode::Comment(_)));
    expect_true!(matches!(&nodes[7], BibTeXNode::Entry(e) if e.key == "e3"));
    let keys: Vec<&str> = entries_of(&nodes).iter().map(|e| e.key.as_str()).collect();
    expect_that!(keys, elements_are![eq(&"e1"), eq(&"e2"), eq(&"e3")]);
}

// hermetic synthetic bibtex

#[gtest]
fn synthetic_parses_all_node_and_entry_types() {
    let nodes = parse_document(SYNTHETIC_BIBTEX);
    let entries = entries_of(&nodes);
    expect_that!(nodes.len(), eq(12));
    expect_that!(entries.len(), eq(9));
    let count = |f: fn(&BibTeXNode) -> bool| nodes.iter().filter(|n| f(n)).count();
    expect_that!(count(|n| matches!(n, BibTeXNode::Comment(_))), eq(1));
    expect_that!(count(|n| matches!(n, BibTeXNode::String(_))), eq(1));
    expect_that!(count(|n| matches!(n, BibTeXNode::Preamble(_))), eq(1));
    for r#type in [
        "article",
        "book",
        "inproceedings",
        "misc",
        "techreport",
        "phdthesis",
        "mastersthesis",
        "proceedings",
        "manual",
    ] {
        expect_true!(entries.iter().any(|e| e.r#type == r#type), "{type}");
    }
}

#[gtest]
fn synthetic_author_filtering_matches_expected_count() {
    let nodes = parse_document(SYNTHETIC_BIBTEX);
    let renggli = entries_of(&nodes)
        .into_iter()
        .filter(|e| e.get_raw("author").is_some_and(|a| a.contains("Renggli")))
        .count();
    expect_that!(renggli, eq(2));
}

#[gtest]
fn synthetic_field_normalization_across_entries() {
    let nodes = parse_document(SYNTHETIC_BIBTEX);
    let entries = entries_of(&nodes);
    let reng10c = entry_with_key(&entries, "Reng10c");
    expect_that!(
        reng10c.get("author"),
        some(eq(
            "Lukas Renggli and Stéphane Ducasse and Tudor Gîrba and Oscar Nierstrasz"
        ))
    );
    expect_that!(reng10c.get("pages"), some(eq("1\u{2014}10")));
    let knuth = entry_with_key(&entries, "Knuth1984");
    expect_that!(knuth.get("pages"), some(eq("97\u{2013}111")));
    expect_that!(knuth.get("author"), some(eq("Donald E. Knuth")));
    let misc = entry_with_key(&entries, "Renggli2024");
    expect_that!(misc.get("note"), some(eq("well-known")));
}

#[gtest]
fn synthetic_round_trip_via_raw_to_string() {
    for node in parse_document(SYNTHETIC_BIBTEX) {
        expect_that!(parse_document(&node.to_string()), eq(&vec![node.clone()]));
    }
}

// real-world literatur.bib pattern

#[gtest]
fn real_world_parses_full_fixture_with_comments_and_trailing_commas() {
    let nodes = parse_document(REAL_WORLD_FIXTURE);
    let entries = entries_of(&nodes);
    assert_that!(entries.len(), eq(3));
    expect_that!(entries[0].key, eq("abadi-et-al-misc2015"));
    let author = "Martín Abadi and Ashish Agarwal and Jeffrey Dean";
    expect_that!(entries[0].get("author"), some(eq(author)));
    expect_that!(
        entries[0].get_field("author").map(BibTeXField::value),
        some(eq(author))
    );
    let title = "TensorFlow: Large-Scale Machine Learning on Heterogeneous Systems";
    expect_that!(entries[0].get("title"), some(eq(title)));
    expect_that!(
        entries[0].get_field("title").map(BibTeXField::value),
        some(eq(title))
    );

    expect_that!(entries[1].key, eq("abbe-et-al-neurips2024"));
    expect_that!(entries[1].get("pages"), some(eq("27850\u{2013}27895")));
    expect_that!(
        entries[1].get_field("pages").map(BibTeXField::value),
        some(eq("27850\u{2013}27895"))
    );

    expect_that!(entries[2].key, eq("aljazzar-leue-aij2011"));
    expect_that!(
        entries[2].get_field("pages").map(BibTeXField::value),
        some(eq("2129\u{2013}2154"))
    );
    expect_that!(
        entries[2]
            .get_field("journal")
            .map(|f| f.raw_value.as_str()),
        some(eq("aij"))
    );
    expect_that!(entries[2].get("pages"), some(eq("2129\u{2013}2154")));
    expect_that!(entries[2].get_raw("journal"), some(eq("aij")));
}

// Ours: makes a real network call on every run, by choice (CLAUDE.md, "Testing").
#[gtest]
fn scg_bib_size_and_round_trip() {
    let body: String = ureq::get("https://raw.githubusercontent.com/scgbern/scgbib/main/scg.bib")
        .call()
        .expect("failed to fetch scg.bib")
        .body_mut()
        .read_to_string()
        .expect("failed to read scg.bib body");

    let nodes = parse_document(&body);
    let entries = entries_of(&nodes);
    assert_that!(entries.len(), gt(9600));

    let renggli = entries
        .iter()
        .filter(|e| e.get_raw("author").is_some_and(|a| a.contains("Renggli")))
        .count();
    assert_that!(renggli, gt(35));

    for node in &nodes {
        assert_that!(parse_document(&node.to_string()), eq(&vec![node.clone()]));
    }
}
