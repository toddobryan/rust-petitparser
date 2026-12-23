//! Dart's `test/bibtex/field_test.dart`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use googletest::prelude::*;

use super::node::BibTeXField;

pub(super) fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

// values

#[gtest]
fn raw_and_normalized_values() {
    let field = BibTeXField::new("author", r"{S\'{e}bastien}");
    expect_that!(field.raw_key, eq("author"));
    expect_that!(field.raw_value, eq(r"{S\'{e}bastien}"));
    expect_that!(field.key(), eq("author"));
    expect_that!(field.value(), eq("Sébastien"));
    expect_that!(field.to_string(), eq(r"author = {S\'{e}bastien}"));
}

#[gtest]
fn caching_of_normalized_key_and_value() {
    // Dart checks `identical`; here, that both calls return the same string, not a new one.
    let field = BibTeXField::new("booktitle", "{A---B}");
    expect_that!(field.key().as_ptr(), eq(field.key().as_ptr()));
    expect_that!(field.value().as_ptr(), eq(field.value().as_ptr()));
}

#[gtest]
fn empty_and_blank_values() {
    let empty = BibTeXField::new("", "");
    expect_that!(empty.raw_key, eq(""));
    expect_that!(empty.raw_value, eq(""));
    expect_that!(empty.key(), eq(""));
    expect_that!(empty.value(), eq(""));

    let braces = BibTeXField::new("note", "{}");
    expect_that!(braces.key(), eq("note"));
    expect_that!(braces.value(), eq(""));
}

// dashes normalization

#[gtest]
fn dashes_normalization_via_field_value() {
    let en = BibTeXField::new("pages", "{10--20}");
    expect_that!(en.key(), eq("pages"));
    expect_that!(en.value(), eq("10\u{2013}20"));

    let em = BibTeXField::new("title", "{A---B}");
    expect_that!(em.key(), eq("title"));
    expect_that!(em.value(), eq("A\u{2014}B"));

    let hyphen = BibTeXField::new("note", "{well-known}");
    expect_that!(hyphen.key(), eq("note"));
    expect_that!(hyphen.value(), eq("well-known"));
}

// equality

#[gtest]
fn equality_and_hash() {
    let f1 = BibTeXField::new("title", "{foo}");
    let f2 = BibTeXField::new("title", "{foo}");
    let f3 = BibTeXField::new("other", "{foo}");
    let f4 = BibTeXField::new("title", "{bar}");
    expect_that!(f1, eq(&f2));
    expect_that!(hash_of(&f1), eq(hash_of(&f2)));
    expect_that!(f1, not(eq(&f3)));
    expect_that!(f1, not(eq(&f4)));
}

// Ours: equality ignores the cached key and value, as Dart's does.
#[gtest]
fn equality_ignores_whether_the_value_was_worked_out() {
    let f1 = BibTeXField::new("title", "{foo}");
    let f2 = BibTeXField::new("title", "{foo}");
    f1.value();
    expect_that!(f1, eq(&f2));
    expect_that!(hash_of(&f1), eq(hash_of(&f2)));
}
