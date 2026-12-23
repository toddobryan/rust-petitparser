//! Dart's `normalize.dart`: turns a raw field value into the text it stands for.
//!
//! Dart's `LatexDecoderDefinition` is a grammar with a `convertDashes` setting. A `#[grammar]`
//! rule can't take an argument, so the decoder is built by `latex_decoder`, with a
//! `SettableParser` for the one recursive rule, `safe_element`.

use std::rc::Rc;

use rust_petitparser::prelude::*;

thread_local! {
    static NORMAL_DECODER: Rc<dyn Parser<String>> = Rc::new(latex_decoder(true));
    static URL_DECODER: Rc<dyn Parser<String>> = Rc::new(latex_decoder(false));
}

/// Normalizes a raw field value to the text it shows:
/// - outer braces `{...}` or quotes `"..."` are removed;
/// - LaTeX formatting commands (`\emph{...}`, `\url{...}`, ...) and font switches are unwrapped;
/// - accents, braced (`\"{o}`, `\'{e}`) or not (`\"o`, `\'e`, `\c s`), are expanded;
/// - escaped specials (`\&`, `\%`, `\_`, ...) are unescaped;
/// - HTML entities (`&#38;`, `&mdash;`, ...) are decoded;
/// - unless `key` is `url` or `doi`, `---` becomes an em dash and `--` an en dash;
/// - braces that are left over are removed.
pub fn normalize_field_value(value: &str, key: Option<&str>) -> String {
    let mut text = value.trim();
    while is_enclosed(text, '{', '}') || is_enclosed(text, '"', '"') {
        // Both delimiters are one byte.
        text = text[1..text.len() - 1].trim();
    }
    if text.is_empty() {
        return String::new();
    }
    let is_url_or_doi =
        key.is_some_and(|key| key.eq_ignore_ascii_case("url") || key.eq_ignore_ascii_case("doi"));
    if !text.contains(['\\', '&', '{', '}']) && (is_url_or_doi || !text.contains("--")) {
        return text.to_string();
    }
    let decoder = if is_url_or_doi {
        &URL_DECODER
    } else {
        &NORMAL_DECODER
    };
    decoder.with(|decoder| {
        decoder
            .parse(text)
            .map_or_else(|_| text.to_string(), |success| success.value)
    })
}

/// Whether the whole of `text` is one group between `open` and `close`, ignoring escaped
/// delimiters. Quotes can't nest; braces can.
fn is_enclosed(text: &str, open: char, close: char) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 || chars[0] != open || chars[chars.len() - 1] != close {
        return false;
    }
    let escaped = |i: usize| i > 0 && chars[i - 1] == '\\';
    if open == '"' {
        return (1..chars.len() - 1).all(|i| chars[i] != '"' || escaped(i));
    }
    let mut depth = 0;
    for i in 0..chars.len() {
        if chars[i] == open && !escaped(i) {
            depth += 1;
        } else if chars[i] == close && !escaped(i) {
            depth -= 1;
            if depth == 0 && i < chars.len() - 1 {
                return false;
            }
        }
    }
    depth == 0
}

fn joined(parser: impl Parser<String>) -> impl Parser<String> {
    parser.star().map(|parts| parts.concat())
}

fn text(value: &str) -> String {
    value.to_string()
}

/// The decoder: Dart's `LatexDecoderDefinition(convertDashes: ..).build()`.
pub fn latex_decoder(convert_dashes: bool) -> impl Parser<String> {
    let mut safe_element = SettableParser::<String>::undefined();

    // A decoded element inside braces, where `}` closes the group.
    let mut safe_alternatives: Vec<Rc<dyn Parser<String>>> = Vec::new();
    if convert_dashes {
        safe_alternatives.push(Rc::new(dashes()));
    }
    safe_alternatives.push(Rc::new(html_entity()));
    safe_alternatives.push(Rc::new(backslash_command(&safe_element)));
    safe_alternatives.push(Rc::new(braced_group(&safe_element)));
    safe_alternatives.push(Rc::new(plain_chunk(convert_dashes)));
    safe_alternatives.push(Rc::new(plain_char()));
    safe_element.set(ChoiceParser::new(safe_alternatives));

    // A decoded element at the top, where a brace can be left unmatched.
    let element = choice!(safe_element, unmatched_brace());
    joined(element).end()
}

fn dashes() -> impl Parser<String> {
    choice!(
        string("---").constant(text("\u{2014}")),
        string("--").constant(text("\u{2013}")),
    )
}

/// `&#38;`, `&#x26;`, `&mdash;`, `&ouml;` and `\&#38;`.
fn html_entity() -> impl Parser<String> {
    let hex = pattern("0-9a-fA-F")
        .with_message("hex digits")
        .plus_string()
        .skip_left(any_of("xX"))
        .map(|hex| decode_code(u32::from_str_radix(&hex, 16).ok(), format!("&#x{hex};")));
    let decimal = digit()
        .with_message("decimal digits")
        .plus_string()
        .map(|dec| decode_code(dec.parse().ok(), format!("&#{dec};")));
    let named = letter()
        .with_message("entity name")
        .plus_string()
        .map(|name| {
            lookup(HTML_NAMED_ENTITIES, &name)
                .map(str::to_string)
                .unwrap_or_else(|| format!("&{name};"))
        });
    seq4(
        char('\\').opt(),
        char('&'),
        choice!(choice!(hex, decimal).skip_left(char('#')), named),
        char(';'),
    )
    .map4(|_, _, decoded, _| decoded)
}

/// The character `code` stands for, or `fallback`, the entity as written, if none: Dart's
/// `String.fromCharCode` would throw for a code past U+10FFFF, and a surrogate isn't a `char`.
fn decode_code(code: Option<u32>, fallback: String) -> String {
    code.and_then(char::from_u32)
        .map_or(fallback, |c| c.to_string())
}

/// Every command and escape that starts with a backslash.
fn backslash_command(safe_element: &SettableParser<String>) -> impl Parser<String> {
    choice!(
        escaped_symbol(),
        single_punctuation(),
        troff_font(),
        latex_font_switch(),
        formatting_command(safe_element),
        macro_command(),
        accent(),
    )
    .skip_left(char('\\'))
}

/// `\{`, `\}`, `\&`, `\%`, `\$`, `\#` and `\_`.
fn escaped_symbol() -> impl Parser<String> {
    any_of("{}&%$#_").map(String::from)
}

/// `\\` (with the spaces after it), `\:`, `\–`, `\-` and `\/`.
fn single_punctuation() -> impl Parser<String> {
    choice!(
        char('\\')
            .skip_right(whitespace().star())
            .constant(text(" ")),
        char(':').constant(text(":")),
        char('–').constant(text("\u{2013}")),
        any_of("/-").constant(String::new()),
    )
}

/// Troff font switches such as `\fI` and `\fR`.
fn troff_font() -> impl Parser<String> {
    seq2(char('f'), any_of("IRPB")).constant(String::new())
}

/// LaTeX font switches such as `\em`, `\it` and `\bf`.
fn latex_font_switch() -> impl Parser<String> {
    seq2(
        choice!(
            string("em"),
            string("it"),
            string("bf"),
            string("rm"),
            string("sf"),
            string("tt"),
        ),
        choice_unit!(string("{}"), seq2(letter().not(), whitespace().star())),
    )
    .constant(String::new())
}

/// Commands whose argument is kept: `\emph{...}`, `\textbf{...}`, `\url{...}`, ...
fn formatting_command(safe_element: &SettableParser<String>) -> impl Parser<String> {
    seq4(
        choice!(
            string("textbf"),
            string("textit"),
            string("texttt"),
            string("textsf"),
            string("textsc"),
            string("emph"),
            string("url"),
            string("path"),
            string("cite"),
        ),
        char('{'),
        joined(safe_element.borrow()),
        char('}'),
    )
    .map4(|_, _, content, _| content)
}

/// The letter an accent goes on, perhaps braced: a letter, or a dotless `\i` or `\j`.
fn accent_target() -> impl Parser<char> {
    let target = || choice!(any_of("ij").skip_left(char('\\')), letter());
    choice!(target().trim().skip(char('{'), char('}')), target())
}

/// Accents such as `\"{o}`, `\"o`, `\c{s}`, `\cs`, `\'{\i}` and `\'\i`.
fn accent() -> impl Parser<String> {
    seq2(
        any_of("`'\"~^=c,vu.Hrkdb"),
        accent_target().skip_left(whitespace().star()),
    )
    .map2(|command, letter| accented(command, letter).unwrap_or(letter).to_string())
}

/// Word macros such as `\ss`, `\ae`, `\alpha` and `\ldots`, longest first.
fn macro_command() -> impl Parser<String> {
    let mut names: Vec<&str> = LATEX_MACROS.iter().map(|(name, _)| *name).collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let names: Vec<Rc<dyn Parser<String>>> = names
        .into_iter()
        .map(|name| Rc::new(string(name)) as Rc<dyn Parser<String>>)
        .collect();
    seq2(
        ChoiceParser::new(names),
        choice_unit!(string("{}"), letter().not()),
    )
    .map2(|name, _| lookup(LATEX_MACROS, &name).map_or(name, str::to_string))
}

/// `{...}`, unwrapped.
fn braced_group(safe_element: &SettableParser<String>) -> impl Parser<String> {
    seq3(char('{'), joined(safe_element.borrow()), char('}')).map3(|_, content, _| content)
}

/// A brace without its partner, removed.
fn unmatched_brace() -> impl Parser<String> {
    any_of("{}").constant(String::new())
}

/// A run of characters that can't start anything above.
fn plain_chunk(convert_dashes: bool) -> impl Parser<String> {
    pattern(if convert_dashes { "^\\&{}-" } else { "^\\&{}" }).plus_string()
}

fn plain_char() -> impl Parser<String> {
    pattern("^{}").map(String::from)
}

fn lookup(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
}

/// `letter` with the accent `command` on it, if there's one. Each row pairs the plain letters
/// with the accented ones, in the same order: Dart's `_accents`.
fn accented(command: char, letter: char) -> Option<char> {
    let (_, plain, marked) = ACCENTS.iter().find(|(c, _, _)| *c == command)?;
    let index = plain.chars().position(|c| c == letter)?;
    marked.chars().nth(index)
}

const ACCENTS: &[(char, &str, &str)] = &[
    ('`', "aAeEiIoOuU", "àÀèÈìÌòÒùÙ"),
    ('\'', "aAeEiIoOuUcCyYnNlLrRsSzZ", "áÁéÉíÍóÓúÚćĆýÝńŃĺĹŕŔśŚźŹ"),
    ('^', "aAeEiIoOuUcCgGhHjJsSwWyY", "âÂêÊîÎôÔûÛĉĈĝĜĥĤĵĴŝŜŵŴŷŶ"),
    ('"', "aAeEiIoOuUyYs", "äÄëËïÏöÖüÜÿŸß"),
    ('~', "aAnNoOiIuU", "ãÃñÑõÕĩĨũŨ"),
    ('c', "cCsStT", "çÇșȘțȚ"),
    (',', "cCsStT", "çÇșȘțȚ"),
    (
        'v',
        "cCsSzZrRdDtTnNeElLaAiIoOuU",
        "čČšŠžŽřŘďĎťŤňŇěĚľĽǎǍǐǏǒǑǔǓ",
    ),
    ('u', "aAgGuUeEiIoO", "ăĂğĞŭŬĕĔĭĬŏŎ"),
    ('=', "aAeEiIoOuU", "āĀēĒīĪōŌūŪ"),
    ('.', "zZcCeEgGiI", "żŻċĊėĖġĠiİ"),
    ('H', "oOuU", "őŐűŰ"),
    ('r', "aAuU", "åÅůŮ"),
    ('k', "aAeEiIuU", "ąĄęĘįĮųŲ"),
    ('d', "aAeEiIoOuU", "ạẠẹẸịỊọỌụỤ"),
    ('b', "aA", "ḇḆ"),
];

const LATEX_MACROS: &[(&str, &str)] = &[
    ("ss", "ß"),
    ("aa", "å"),
    ("AA", "Å"),
    ("o", "ø"),
    ("O", "Ø"),
    ("ae", "æ"),
    ("AE", "Æ"),
    ("oe", "œ"),
    ("OE", "Œ"),
    ("l", "ł"),
    ("L", "Ł"),
    ("i", "ı"),
    ("j", "ȷ"),
    ("LaTeX", "LaTeX"),
    ("TeX", "TeX"),
    ("BibTeX", "BibTeX"),
    ("textquoteleft", "‘"),
    ("textquoteright", "’"),
    ("textquotedblleft", "“"),
    ("textquotedblright", "”"),
    ("textemdash", "—"),
    ("textendash", "–"),
    ("slash", "/"),
    ("ldots", "…"),
    ("dots", "…"),
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("lambda", "λ"),
    ("omega", "ω"),
    ("Theta", "Θ"),
    ("times", "×"),
    ("wedge", "∧"),
    ("sim", "~"),
    ("neq", "≠"),
    ("tau", "τ"),
    ("pi", "π"),
    ("nu", "ν"),
    ("pm", "±"),
    ("le", "≤"),
    ("ge", "≥"),
    ("ie", "i.e."),
    ("eg", "e.g."),
];

const HTML_NAMED_ENTITIES: &[(&str, &str)] = &[
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("rsquo", "’"),
    ("lsquo", "‘"),
    ("rdquo", "”"),
    ("ldquo", "“"),
    ("mdash", "—"),
    ("ndash", "–"),
    ("hellip", "…"),
    ("nbsp", " "), // a plain space, as in Dart
    ("ouml", "ö"),
    ("Ouml", "Ö"),
    ("auml", "ä"),
    ("Auml", "Ä"),
    ("uuml", "ü"),
    ("Uuml", "Ü"),
    ("eacute", "é"),
    ("Eacute", "É"),
];

#[cfg(test)]
mod tests {
    use super::ACCENTS;

    #[test]
    fn each_accent_row_pairs_every_letter() {
        for (command, plain, marked) in ACCENTS {
            assert_eq!(
                plain.chars().count(),
                marked.chars().count(),
                "accent {command:?}"
            );
        }
    }
}
