//! Dart's `test/bibtex/normalize_test.dart`.

use googletest::prelude::*;

use super::helpers::lint;
use super::normalize::{latex_decoder, normalize_field_value};

/// Checks each `(raw, normalized)` pair, with no key.
fn normalizes(cases: &[(&str, &str)]) {
    for (raw, normalized) in cases {
        expect_that!(normalize_field_value(raw, None), eq(*normalized), "{raw:?}");
    }
}

#[gtest]
fn latex_decoder_linter() {
    expect_that!(
        lint(latex_decoder(true), &["Duplicate parser", "Nested choice"]),
        is_empty()
    );
}

#[gtest]
fn handles_empty_and_blank_values() {
    normalizes(&[("", ""), ("{}", ""), ("\"\"", "")]);
}

#[gtest]
fn strips_outer_braces() {
    normalizes(&[("{hello}", "hello")]);
}

#[gtest]
fn strips_outer_quotes() {
    normalizes(&[("\"hello\"", "hello")]);
}

#[gtest]
fn replaces_three_dashes_with_em_dash() {
    normalizes(&[("{A---B}", "A\u{2014}B")]);
}

#[gtest]
fn replaces_two_dashes_with_en_dash() {
    normalizes(&[("{10--20}", "10\u{2013}20")]);
}

#[gtest]
fn does_not_affect_single_hyphens() {
    normalizes(&[("{well-known}", "well-known")]);
}

#[gtest]
fn strips_matching_outer_delimiters_without_corrupting_multiple_tokens() {
    normalizes(&[
        ("{Knuth} and {Steele}", "Knuth and Steele"),
        ("\"Knuth\" and \"Steele\"", "\"Knuth\" and \"Steele\""),
        ("{{Knuth and Steele}}", "Knuth and Steele"),
        ("\"{Knuth and Steele}\"", "Knuth and Steele"),
        (r"{\{foo\} and \{bar\}}", "{foo} and {bar}"),
    ]);
}

#[gtest]
fn expands_latex_accents() {
    normalizes(&[
        (r"{\'e}", "é"),
        (r"{\`e}", "è"),
        (r#"{D\"{o}derlein}"#, "Döderlein"),
        (r#"{D\"oderlein}"#, "Döderlein"),
        (r"{S\'{e}bastien}", "Sébastien"),
        (r"{S\'ebastien}", "Sébastien"),
        (r"{S{\'e}bastien}", "Sébastien"),
        (r"{Chi\c{s}}", "Chiș"),
        (r"{Chi\cs}", "Chiș"),
        (r"{Chi\c s}", "Chiș"),
        (r#"{B\"{u}hlmann}"#, "Bühlmann"),
        (r#"{B\"uhlmann}"#, "Bühlmann"),
        (r"{Ot\'{a}vio}", "Otávio"),
        (r"{Ot\'avio}", "Otávio"),
        (r"{Dvo\v{r}\'{a}k}", "Dvořák"),
        (r"{\v{C}ern\'{y}}", "Černý"),
    ]);
}

#[gtest]
fn handles_whitespace_around_accents_and_letters() {
    normalizes(&[
        (r"{\c{ s }}", "ș"),
        (r#"{\" {o} }"#, "ö"),
        (r#"{\"  o }"#, "ö"),
        (r#"{\" o}"#, "ö"),
        (r"\~ {n}", "ñ"),
        (r"\^ {a}", "â"),
    ]);
}

#[gtest]
fn expands_uppercase_accents() {
    normalizes(&[
        (r#"{\"A}"#, "Ä"),
        (r#"{\"O}"#, "Ö"),
        (r#"{\"U}"#, "Ü"),
        (r"{\'E}", "É"),
        (r"{\`A}", "À"),
        (r"{\^{I}}", "Î"),
        (r"{\v{S}}", "Š"),
        (r"{\c{S}}", "Ș"),
        (r"{\c{C}}", "Ç"),
    ]);
}

#[gtest]
fn expands_dotless_i_and_j_accents() {
    normalizes(&[
        (r"{\'{\i}}", "í"),
        (r"{\'\i}", "í"),
        (r"{\^{\i}}", "î"),
        (r"{\`{\i}}", "ì"),
        (r#"{\"{\i}}"#, "ï"),
        (r"{\~{\i}}", "ĩ"),
        (r"{\={\i}}", "ī"),
        (r"{\i}", "ı"),
        (r"{\j}", "ȷ"),
    ]);
}

#[gtest]
fn expands_all_accent_families() {
    normalizes(&[
        (r"\~{a}\~{n}\~{o}\~{A}\~{N}\~{O}", "ãñõÃÑÕ"),
        (r"\={a}\={e}\={i}\={o}\={u}", "āēīōū"),
        (r"\u{g}\u{G}\u{a}\u{e}", "ğĞăĕ"),
        (r"\.{z}\.{Z}\.{c}\.{g}\.{e}", "żŻċġė"),
        (r"\H{o}\H{O}\H{u}\H{U}", "őŐűŰ"),
        (r"\r{a}\r{A}\r{u}\r{U}", "åÅůŮ"),
        (r"\k{a}\k{A}\k{e}\k{E}", "ąĄęĘ"),
        (r"\d{a}\d{e}\d{i}\d{o}\d{u}", "ạẹịọụ"),
        (r"\b{a}\b{A}", "ḇḆ"),
    ]);
}

#[gtest]
fn expands_special_macros() {
    normalizes(&[
        (r"{\ss}", "ß"),
        (r"\ss{}", "ß"),
        (r"{\aa}", "å"),
        (r"{\AA}", "Å"),
        (r"{\o}", "ø"),
        (r"{\O}", "Ø"),
        (r"{\ae}", "æ"),
        (r"{\AE}", "Æ"),
        (r"{\oe}", "œ"),
        (r"{\OE}", "Œ"),
        (r"{\l}", "ł"),
        (r"{\L}", "Ł"),
        (r"{\i}", "ı"),
    ]);
}

#[gtest]
fn expands_math_symbols_greek_letters_and_branding_macros() {
    normalizes(&[
        (r"\alpha \beta \gamma \lambda \omega \Theta", "α β γ λ ω Θ"),
        (
            r"\times \wedge \sim \neq \tau \pi \nu \pm \le \ge",
            "× ∧ ~ ≠ τ π ν ± ≤ ≥",
        ),
        (r"\ie, \eg", "i.e., e.g."),
        (
            r"\LaTeX{} and \TeX{} and \BibTeX{}",
            "LaTeX and TeX and BibTeX",
        ),
    ]);
}

#[gtest]
fn unescapes_latex_symbols() {
    normalizes(&[
        (
            r"{Journal of Systems \& Software, 2021}",
            "Journal of Systems & Software, 2021",
        ),
        (r"{100\%}", "100%"),
        (r"{\$10}", "$10"),
        (r"{\#1}", "#1"),
        (r"{foo\_bar}", "foo_bar"),
        (r"\{foo\}", "{foo}"),
    ]);
}

#[gtest]
fn handles_punctuation_spacing_and_linebreaks() {
    normalizes(&[
        (r"{Zurich\\ Switzerland}", "Zurich Switzerland"),
        (r"{Ratio 1\:2}", "Ratio 1:2"),
        (r"{soft\-hyphen}", "softhyphen"),
        (r"{italic\/correction}", "italiccorrection"),
        (r"{input\slash{}output}", "input/output"),
        (r"{A\ldots B\dots C}", "A… B… C"),
        (
            r"\textquoteleft{}left\textquoteright{} and \textquotedblleft{}double\textquotedblright",
            "‘left’ and “double”",
        ),
        (r"\textemdash and \textendash and \–", "— and – and –"),
    ]);
}

#[gtest]
fn strips_formatting_markup_and_font_switches() {
    normalizes(&[
        (r"{{\em foo}}", "foo"),
        (r"{\emph{important}}", "important"),
        (r"{\textbf{bold}}", "bold"),
        (r"{\textit{italic}}", "italic"),
        (r"{\texttt{code}}", "code"),
        (r"{\textsc{smallcaps}}", "smallcaps"),
        (r"{\url{https://example.com}}", "https://example.com"),
        (r"{\path{/usr/bin}}", "/usr/bin"),
        (r"{\cite{knuth1984}}", "knuth1984"),
        (r"{\textbf{\emph{deep}}}", "deep"),
        (
            r"{\bf bold} and {\it italic} and {\rm roman} and {\sf sans} and {\tt mono}",
            "bold and italic and roman and sans and mono",
        ),
        (r"{\fIpersistent\fR}", "persistent"),
    ]);
}

#[gtest]
fn decodes_html_entities() {
    normalizes(&[
        (r"{Systems \&#38; Software}", "Systems & Software"),
        (r"{A &mdash; B}", "A — B"),
        (r"{it&rsquo;s}", "it’s"),
        (r"{G&ouml;del}", "Gödel"),
        (r"{&#60;tag&#62;}", "<tag>"),
        (r"{&#x26; and &#X3C;}", "& and <"),
        (r"{\&#x26; and \&amp;}", "& and &"),
    ]);
}

// Ours: Dart would throw on a code past U+10FFFF; a surrogate isn't a `char` either.
#[gtest]
fn keeps_html_entities_that_name_no_character() {
    normalizes(&[
        (r"{&#x110000;}", "&#x110000;"),
        (r"{&#xD800;}", "&#xD800;"),
        (r"{&unknown;}", "&unknown;"),
    ]);
}

#[gtest]
fn preserves_dashes_in_urls_and_dois() {
    for (raw, key, normalized) in [
        (
            "{https://example.com/foo--bar}",
            "url",
            "https://example.com/foo--bar",
        ),
        (
            r"{https://example.com/foo--bar\&baz}",
            "url",
            "https://example.com/foo--bar&baz",
        ),
        (
            "{10.1007/978-3-540-27836-8--53}",
            "doi",
            "10.1007/978-3-540-27836-8--53",
        ),
    ] {
        expect_that!(
            normalize_field_value(raw, Some(key)),
            eq(normalized),
            "{raw:?}"
        );
    }
}

#[gtest]
fn handles_unmatched_braces_and_raw_utf8_content() {
    normalizes(&[
        (r"{{\em foo}}", "foo"),
        ("foo{bar", "foobar"),
        ("foo}bar", "foobar"),
        ("{The {DNA} of {PETIT}}", "The DNA of PETIT"),
        ("{{A} and {B}}", "A and B"),
        ("{{", ""),
        ("}}", ""),
        (r"München and Z\~urich", "München and Zũrich"),
        (r"Dvořák and Jan\v{a}\v{c}ek", "Dvořák and Janǎček"),
    ]);
}
