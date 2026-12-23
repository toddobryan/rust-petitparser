//! Dart's `grammar.dart` and its three mixins, `lexical.dart`, `inlines.dart` and `blocks.dart`,
//! as one `#[grammar]`. Rules are in dart's order, mixin by mixin.

use rust_petitparser::prelude::*;

use super::ast::*;

thread_local! {
    /// Dart's `MarkdownGrammarDefinition.defaultParser`. A blockquote parses its lines again with
    /// it, as dart's does.
    static DEFAULT_PARSER: MarkdownGrammar = MarkdownGrammar::new();
}

/// Parses `input` into a document: dart's `parseMarkdown`. Every input parses.
pub fn parse_markdown(input: &str) -> DocumentNode {
    DEFAULT_PARSER.with(|parser| {
        parser
            .parse(input)
            .unwrap_or_else(|failure| panic!("markdown always parses, but got {failure}"))
            .value
    })
}

/// A line's end, or the input's: dart's `[ref0(newlineSequence), endOfInput()].toChoiceParser()`.
fn line_end(newline: impl Parser<String>) -> impl Parser<()> {
    choice_unit!(newline, eof())
}

/// Dart's `_fencedCodeBlock(fence, excludedInfoChar)`. A rule can't take arguments, so the two
/// fence rules call this with the rules it uses.
fn fenced_code_block_with<N, S, L>(
    fence: &str,
    excluded_info_char: char,
    non_indent_space: N,
    sp: S,
    newline: L,
) -> impl Parser<BlockNode>
where
    N: Parser<String> + Clone,
    S: Parser<String> + Clone,
    L: Parser<String> + Clone,
{
    let closing = || {
        seq3(
            non_indent_space.clone(),
            string(fence),
            seq2(sp.clone(), line_end(newline.clone())),
        )
    };
    seq!(
        position(),
        non_indent_space.clone(),
        string(fence),
        none_of(&format!("{excluded_info_char}\r\n")).star_string(),
        newline.clone(),
        any().star_lazy(closing()).input(),
        seq2(closing(), position())
        => |start, _, _, info, _, code, (_, stop)| {
            let info = info.trim();
            let node = FencedCodeBlockNode::new(&code).at(start, stop);
            let node = if info.is_empty() { node } else { node.info(info) };
            BlockNode::from(node)
        }
    )
}

/// A text node over the chars from `start` to `stop`.
fn text_at(start: usize, text: String, stop: usize) -> InlineNode {
    TextNode::new(&text).at(start, stop).into()
}

/// The inline grammar's `_combineInlines`: drops empty text, merges adjacent text, and returns a
/// single node alone. It keeps the merged nodes' spans.
fn combine_inlines(items: Vec<InlineNode>) -> InlineNode {
    let mut merged: Vec<InlineNode> = vec![];
    for item in items {
        match (item, merged.last_mut()) {
            (InlineNode::Text(text), _) if text.text.is_empty() => {}
            (InlineNode::Text(text), Some(InlineNode::Text(last))) => {
                last.text.push_str(&text.text);
                last.span = Span {
                    start: last.span.start.or(text.span.start),
                    stop: text.span.stop.or(last.span.stop),
                };
            }
            (item, _) => merged.push(item),
        }
    }
    match merged.len() {
        0 => TextNode::new("").into(),
        1 => merged.pop().unwrap(),
        _ => {
            let span = Span {
                start: merged[0].start(),
                stop: merged[merged.len() - 1].stop(),
            };
            CompositeInlineNode {
                children: merged,
                span,
            }
            .into()
        }
    }
}

/// The block grammar's own `_combineInlines`, which dart writes again without spans: merged
/// text and the composite have none.
fn combine_block_inlines(items: Vec<InlineNode>) -> InlineNode {
    let mut merged: Vec<InlineNode> = vec![];
    for item in items {
        match (item, merged.last_mut()) {
            (InlineNode::Text(text), _) if text.text.is_empty() => {}
            (InlineNode::Text(text), Some(InlineNode::Text(last))) => {
                *last = TextNode::new(&format!("{}{}", last.text, text.text));
            }
            (item, _) => merged.push(item),
        }
    }
    match merged.len() {
        0 => TextNode::new("").into(),
        1 => merged.pop().unwrap(),
        _ => CompositeInlineNode::new(merged).into(),
    }
}

/// Dart's `_trimTrailing`, for a heading's content: trims the end of trailing text.
fn trim_trailing(node: InlineNode) -> InlineNode {
    match node {
        InlineNode::Text(text) => TextNode::new(text.text.trim_end()).into(),
        InlineNode::CompositeInline(mut composite) => {
            let Some(InlineNode::Text(last)) = composite.children.last() else {
                return composite.into();
            };
            let trimmed = TextNode::new(last.text.trim_end());
            composite.children.pop();
            if !trimmed.text.is_empty() {
                composite.children.push(trimmed.into());
            }
            if composite.children.len() == 1 {
                composite.children.pop().unwrap()
            } else {
                CompositeInlineNode::new(composite.children).into()
            }
        }
        node => node,
    }
}

/// Dart's `_cleanCells`: drops a last cell of only whitespace, left by a closing `|`.
fn clean_cells(mut cells: Vec<InlineNode>) -> Vec<TableCellNode> {
    if let Some(InlineNode::Text(last)) = cells.last()
        && last.text.trim().is_empty()
    {
        cells.pop();
    }
    cells.into_iter().map(TableCellNode::new).collect()
}

/// A list item with its marker's span, from the item `listItemContent` parsed.
fn list_item(item: ListItemNode, start: usize, stop: usize) -> ListItemNode {
    ListItemNode {
        span: Span::new(start, stop),
        ..item
    }
}

#[grammar]
pub mod markdown_grammar {
    pub fn start() -> impl Parser<DocumentNode> {
        document().end()
    }

    // lexical.dart

    /// `\r\n`, `\n` or `\r`.
    pub fn newline_sequence() -> impl Parser<String> {
        choice!(
            string("\r\n"),
            char('\n').map(String::from),
            char('\r').map(String::from),
        )
    }

    /// Up to three spaces.
    pub fn non_indent_space() -> impl Parser<String> {
        char(' ').rep_string(0, Some(3))
    }

    /// Four spaces or a tab.
    pub fn indent() -> impl Parser<String> {
        choice!(string("    "), char('\t').map(String::from))
    }

    pub fn sp() -> impl Parser<String> {
        one_of(" \t").star_string()
    }

    pub fn sp_plus() -> impl Parser<String> {
        one_of(" \t").plus_string()
    }

    /// A line of nothing but spaces and tabs.
    pub fn blank_line() -> impl Parser<String> {
        seq2(sp(), newline_sequence()).input_with_message("blank line expected".to_string())
    }

    /// A backslash and an ASCII punctuation char, giving the char.
    pub fn escaped_char() -> impl Parser<String> {
        seq!(char('\\'), pattern(r##"!"#$%&'()*+,-./:;<=>?@[\]^_`{|}~"##) => |_, c| c.to_string())
    }

    /// `&amp;`, `&#160;` or `&#xA0;`, as written.
    pub fn html_entity() -> impl Parser<String> {
        seq3(
            char('&'),
            choice_unit!(
                seq2(
                    char('#'),
                    choice_unit!(
                        seq2(one_of("xX"), pattern("0-9a-fA-F").plus()),
                        digit().plus(),
                    ),
                ),
                pattern("a-zA-Z0-9").plus(),
            ),
            char(';'),
        )
        .input_with_message("HTML entity expected".to_string())
    }

    // inlines.dart

    /// Inline nodes, with adjacent text merged.
    pub fn inlines() -> impl Parser<InlineNode> {
        inline_item().plus().map(combine_inlines)
    }

    fn inline_item() -> impl Parser<InlineNode> {
        choice!(
            code_span(),
            direct_image(),
            direct_link(),
            autolink(),
            strong(),
            strikethrough(),
            emphasis(),
            raw_html_inline(),
            escaped_char_node(),
            hard_line_break(),
            soft_line_break(),
            plain_text_run(),
            single_special_char(),
        )
    }

    /// Code between one, two or three backticks.
    pub fn code_span() -> impl Parser<InlineNode> {
        choice!(
            seq!(
                position(),
                string("```"),
                any().star_lazy(string("```")).input(),
                string("```"),
                position()
                => code_span_node
            ),
            seq!(
                position(),
                string("``"),
                any().star_lazy(string("``")).input(),
                string("``"),
                position()
                => code_span_node
            ),
            seq!(
                position(),
                string("`"),
                none_of("`\r\n").plus_string(),
                string("`"),
                position()
                => code_span_node
            ),
        )
    }

    pub fn autolink() -> impl Parser<InlineNode> {
        choice!(uri_autolink(), email_autolink())
    }

    /// `<scheme:...>`.
    fn uri_autolink() -> impl Parser<InlineNode> {
        seq!(
            position(),
            char('<'),
            seq3(
                letter(),
                pattern("a-zA-Z0-9+.-").rep_string(1, Some(31)),
                seq2(char(':'), pattern("^<> \r\n\t").plus_string()).input(),
            )
            .input(),
            char('>'),
            position()
            => |start, _, uri, _, stop| AutolinkNode::new(&uri).at(start, stop).into()
        )
    }

    /// `<name@domain>`.
    fn email_autolink() -> impl Parser<InlineNode> {
        seq!(
            position(),
            char('<'),
            seq3(
                pattern("a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-").plus_string(),
                char('@'),
                pattern("a-zA-Z0-9.-").plus_string(),
            )
            .input(),
            char('>'),
            position()
            => |start, _, email, _, stop| {
                AutolinkNode::new(&email).email(true).at(start, stop).into()
            }
        )
    }

    /// `[text](url "title")`.
    pub fn direct_link() -> impl Parser<InlineNode> {
        seq!(
            position(),
            char('['),
            link_text(),
            char(']'),
            char('('),
            link_destination_and_title(),
            char(')'),
            position()
            => |start, _, text, _, _, (url, title), _, stop| {
                LinkNode { title, ..LinkNode::new(text, &url).at(start, stop) }.into()
            }
        )
    }

    /// `![alt](url "title")`.
    pub fn direct_image() -> impl Parser<InlineNode> {
        seq!(
            position(),
            string("!["),
            link_text(),
            char(']'),
            char('('),
            link_destination_and_title(),
            char(')'),
            position()
            => |start, _, alt, _, _, (url, title), _, stop| {
                ImageNode { title, ..ImageNode::new(alt, &url).at(start, stop) }.into()
            }
        )
    }

    fn link_text() -> impl Parser<InlineNode> {
        link_text_item().star().map(combine_inlines)
    }

    /// An item inside a link's brackets, never an unescaped `]`.
    fn link_text_item() -> impl Parser<InlineNode> {
        seq!(
            char(']').not(),
            choice!(
                direct_image(),
                code_span(),
                strong(),
                strikethrough(),
                emphasis(),
                escaped_char_node(),
                bracket_plain_text_run(),
                single_special_char(),
            )
            => |_, node| node
        )
    }

    /// The url and optional title in a link's parentheses.
    fn link_destination_and_title() -> impl Parser<(String, Option<String>)> {
        seq!(
            sp(),
            link_url(),
            seq!(sp_plus(), link_title() => |_, title| title).opt()
            => |_, url, title| (url, title)
        )
    }

    fn link_url() -> impl Parser<String> {
        choice!(
            seq!(char('<'), any().star_lazy(char('>')).input(), char('>') => |_, url, _| url),
            pattern("^ \t\r\n()").plus_string(),
        )
    }

    fn link_title() -> impl Parser<String> {
        choice!(
            seq!(char('"'), any().star_lazy(char('"')).input(), char('"') => |_, t, _| t),
            seq!(char('\''), any().star_lazy(char('\'')).input(), char('\'') => |_, t, _| t),
            seq!(char('('), any().star_lazy(char(')')).input(), char(')') => |_, t, _| t),
        )
    }

    /// `**bold**` or `__bold__`.
    pub fn strong() -> impl Parser<InlineNode> {
        choice!(
            seq!(
                position(),
                string("**"),
                strong_asterisk_content(),
                string("**"),
                position()
                => |start, _, content, _, stop| StrongNode::new(content).at(start, stop).into()
            ),
            seq!(
                position(),
                string("__"),
                strong_underscore_content(),
                string("__"),
                position()
                => |start, _, content, _, stop| StrongNode::new(content).at(start, stop).into()
            ),
        )
    }

    fn strong_asterisk_content() -> impl Parser<InlineNode> {
        strong_asterisk_item().plus().map(combine_inlines)
    }

    fn strong_asterisk_item() -> impl Parser<InlineNode> {
        seq!(
            string("**").not(),
            choice!(
                code_span(),
                strikethrough(),
                emphasis(),
                escaped_char_node(),
                strong_asterisk_text_run(),
                single_special_char(),
            )
            => |_, node| node
        )
    }

    fn strong_underscore_content() -> impl Parser<InlineNode> {
        strong_underscore_item().plus().map(combine_inlines)
    }

    fn strong_underscore_item() -> impl Parser<InlineNode> {
        seq!(
            string("__").not(),
            choice!(
                code_span(),
                strikethrough(),
                emphasis(),
                escaped_char_node(),
                strong_underscore_text_run(),
                single_special_char(),
            )
            => |_, node| node
        )
    }

    /// `*italic*` or `_italic_`.
    pub fn emphasis() -> impl Parser<InlineNode> {
        choice!(
            seq!(
                position(),
                char('*'),
                emphasis_asterisk_content(),
                char('*'),
                position()
                => |start, _, content, _, stop| EmphasisNode::new(content).at(start, stop).into()
            ),
            seq!(
                position(),
                char('_'),
                emphasis_underscore_content(),
                char('_'),
                position()
                => |start, _, content, _, stop| EmphasisNode::new(content).at(start, stop).into()
            ),
        )
    }

    fn emphasis_asterisk_content() -> impl Parser<InlineNode> {
        emphasis_asterisk_item().plus().map(combine_inlines)
    }

    fn emphasis_asterisk_item() -> impl Parser<InlineNode> {
        seq!(
            char('*').not(),
            choice!(
                code_span(),
                strikethrough(),
                escaped_char_node(),
                emphasis_asterisk_text_run(),
                single_special_char(),
            )
            => |_, node| node
        )
    }

    fn emphasis_underscore_content() -> impl Parser<InlineNode> {
        emphasis_underscore_item().plus().map(combine_inlines)
    }

    fn emphasis_underscore_item() -> impl Parser<InlineNode> {
        seq!(
            char('_').not(),
            choice!(
                code_span(),
                strikethrough(),
                escaped_char_node(),
                emphasis_underscore_text_run(),
                single_special_char(),
            )
            => |_, node| node
        )
    }

    /// GFM's `~~deleted~~`.
    pub fn strikethrough() -> impl Parser<InlineNode> {
        seq!(
            position(),
            string("~~"),
            strikethrough_content(),
            string("~~"),
            position()
            => |start, _, content, _, stop| StrikethroughNode::new(content).at(start, stop).into()
        )
    }

    fn strikethrough_content() -> impl Parser<InlineNode> {
        strikethrough_item().plus().map(combine_inlines)
    }

    fn strikethrough_item() -> impl Parser<InlineNode> {
        seq!(
            string("~~").not(),
            choice!(
                code_span(),
                strong(),
                emphasis(),
                escaped_char_node(),
                strikethrough_text_run(),
                single_special_char(),
            )
            => |_, node| node
        )
    }

    fn escaped_char_node() -> impl Parser<InlineNode> {
        seq!(position(), escaped_char(), position() => text_at)
    }

    /// Two or more trailing spaces, or a backslash, before a newline.
    pub fn hard_line_break() -> impl Parser<InlineNode> {
        choice!(
            seq!(
                position(),
                seq2(string("  ").plus(), newline_sequence()),
                position()
                => |start, _, stop| LineBreakNode::new().hard(true).at(start, stop).into()
            ),
            seq!(
                position(),
                seq2(char('\\'), newline_sequence()),
                position()
                => |start, _, stop| LineBreakNode::new().hard(true).at(start, stop).into()
            ),
        )
    }

    fn soft_line_break() -> impl Parser<InlineNode> {
        seq!(
            position(),
            newline_sequence(),
            position()
            => |start, _, stop| LineBreakNode::new().at(start, stop).into()
        )
    }

    /// An HTML tag, such as `<span>` or `</span>`.
    pub fn raw_html_inline() -> impl Parser<InlineNode> {
        seq!(
            position(),
            seq4(
                char('<'),
                char('/').opt(),
                pattern("a-zA-Z").plus(),
                any().star_lazy(char('>')),
            )
            .input()
            .then(char('>'))
            .map2(|html, _| format!("{html}>")),
            position()
            => |start, html, stop| RawHtmlInlineNode::new(&html).at(start, stop).into()
        )
    }

    fn plain_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("*_~`[]!<\\\r\n").plus_string(), position() => text_at)
    }

    fn bracket_plain_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("\\]*_~`").plus_string(), position() => text_at)
    }

    fn strong_asterisk_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("*~`\\").plus_string(), position() => text_at)
    }

    fn strong_underscore_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("_~`\\").plus_string(), position() => text_at)
    }

    fn emphasis_asterisk_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("*~`\\").plus_string(), position() => text_at)
    }

    fn emphasis_underscore_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("_~`\\").plus_string(), position() => text_at)
    }

    fn strikethrough_text_run() -> impl Parser<InlineNode> {
        seq!(position(), none_of("~*`\\").plus_string(), position() => text_at)
    }

    /// Any one char, such as a `*` or `[` that starts nothing.
    fn single_special_char() -> impl Parser<InlineNode> {
        seq!(position(), any(), position() => |start, c: char, stop| {
            text_at(start, c.to_string(), stop)
        })
    }

    // blocks.dart

    /// Blocks, then any blank lines at the end.
    fn document() -> impl Parser<DocumentNode> {
        seq!(
            position(),
            block_item().star(),
            blank_line().star(),
            position()
            => |start, blocks, _, stop| DocumentNode::new(blocks).at(start, stop)
        )
    }

    /// A block after any blank lines.
    fn block_item() -> impl Parser<BlockNode> {
        seq!(blank_line().star(), block() => |_, block| block)
    }

    fn block() -> impl Parser<BlockNode> {
        choice!(
            atx_heading(),
            thematic_break(),
            fenced_code_block(),
            indented_code_block(),
            table(),
            blockquote(),
            bullet_list(),
            ordered_list(),
            link_reference_definition(),
            paragraph(),
        )
    }

    /// `# Heading` to `###### Heading`.
    pub fn atx_heading() -> impl Parser<BlockNode> {
        seq!(
            position(),
            non_indent_space(),
            char('#').rep_string(1, Some(6)),
            sp_plus(),
            atx_heading_inlines(),
            seq4(sp(), char('#').star(), sp(), line_end(newline_sequence())),
            position()
            => |start, _, hashes: String, _, content, _, stop| {
                HeadingNode::new(hashes.len(), trim_trailing(content)).at(start, stop).into()
            }
        )
    }

    /// A heading's text, up to any closing `#`s and the line's end.
    fn atx_heading_inlines() -> impl Parser<InlineNode> {
        atx_heading_item().star().map(combine_block_inlines)
    }

    fn atx_heading_item() -> impl Parser<InlineNode> {
        seq!(
            choice_unit!(
                newline_sequence(),
                seq3(sp(), char('#').plus(), seq2(sp(), line_end(newline_sequence()))),
            )
            .not(),
            choice!(
                code_span(),
                direct_image(),
                direct_link(),
                autolink(),
                strong(),
                strikethrough(),
                emphasis(),
                escaped_char_node(),
                none_of("#\r\n*_~`[]!<\\").plus_string().map(|t| TextNode::new(&t).into()),
                any().map(|c| TextNode::new(&c.to_string()).into()),
            )
            => |_, node| node
        )
    }

    /// `---`, `***` or `___`, with optional spaces between.
    pub fn thematic_break() -> impl Parser<BlockNode> {
        seq!(
            position(),
            non_indent_space(),
            choice_unit!(
                seq3(char('*'), sp(), char('*')).then(seq2(sp(), char('*')).rep(1, Some(100))),
                seq3(char('-'), sp(), char('-')).then(seq2(sp(), char('-')).rep(1, Some(100))),
                seq3(char('_'), sp(), char('_')).then(seq2(sp(), char('_')).rep(1, Some(100))),
            ),
            sp(),
            line_end(newline_sequence()),
            position()
            => |start, _, _, _, _, stop| ThematicBreakNode::new().at(start, stop).into()
        )
    }

    /// Code between ```` ``` ```` or `~~~` fences.
    pub fn fenced_code_block() -> impl Parser<BlockNode> {
        choice!(fenced_code_block_backtick(), fenced_code_block_tilde())
    }

    fn fenced_code_block_backtick() -> impl Parser<BlockNode> {
        fenced_code_block_with("```", '`', non_indent_space(), sp(), newline_sequence())
    }

    fn fenced_code_block_tilde() -> impl Parser<BlockNode> {
        fenced_code_block_with("~~~", '~', non_indent_space(), sp(), newline_sequence())
    }

    /// Lines indented by four spaces or a tab.
    pub fn indented_code_block() -> impl Parser<BlockNode> {
        seq!(
            position(),
            indented_code_line().plus(),
            position()
            => |start, lines: Vec<String>, stop| {
                IndentedCodeBlockNode::new(&lines.concat()).at(start, stop).into()
            }
        )
    }

    fn indented_code_line() -> impl Parser<String> {
        seq!(
            indent(),
            none_of("\r\n").star_string().then(line_end(newline_sequence()).input())
            => |_, (line, end)| format!("{line}{end}")
        )
    }

    /// Lines starting with `>`. Their text, without the `>`s, is parsed again as a document.
    pub fn blockquote() -> impl Parser<BlockNode> {
        seq!(
            position(),
            blockquote_line().plus(),
            position()
            => |start, lines: Vec<String>, stop| {
                BlockquoteNode::new(parse_markdown(&lines.concat()).blocks).at(start, stop).into()
            }
        )
    }

    fn blockquote_line() -> impl Parser<String> {
        seq!(
            non_indent_space(),
            char('>'),
            char(' ').opt(),
            none_of("\r\n").star_string(),
            line_end(newline_sequence()).input()
            => |_, _, _, line, end| format!("{line}{end}")
        )
    }

    /// A GFM table: a header row, a delimiter row and any data rows.
    pub fn table() -> impl Parser<BlockNode> {
        seq!(
            position(),
            table_header_row(),
            table_delimiter_row(),
            table_data_row().star(),
            position()
            => |start, header, alignments, data_rows: Vec<TableRowNode>, stop| {
                let mut rows = vec![header];
                rows.extend(data_rows);
                TableNode::new(rows, alignments).at(start, stop).into()
            }
        )
    }

    fn table_header_row() -> impl Parser<TableRowNode> {
        seq!(
            position(),
            sp(),
            table_row_cells(),
            seq2(sp(), newline_sequence()),
            position()
            => |start, _, cells, _, stop| TableRowNode::new(cells).header(true).at(start, stop)
        )
    }

    /// `| a | b |`, or at least two cells without the leading `|`.
    fn table_row_cells() -> impl Parser<Vec<TableCellNode>> {
        choice!(
            seq!(
                char('|'),
                table_cell_content().plus_sep(char('|'), Trailing::Disallowed),
                char('|').opt()
                => |_, cells, _| clean_cells(cells)
            ),
            seq!(
                table_cell_content(),
                seq2(char('|'), table_cell_content()).plus()
                => |first, rest: Vec<(char, InlineNode)>| {
                    let mut cells = vec![first];
                    cells.extend(rest.into_iter().map(|(_, cell)| cell));
                    cells.into_iter().map(TableCellNode::new).collect()
                }
            ),
        )
    }

    fn table_delimiter_row() -> impl Parser<Vec<TableAlignment>> {
        seq!(
            sp(),
            choice!(
                seq!(
                    char('|'),
                    table_delimiter_cell().plus_sep(char('|'), Trailing::Disallowed),
                    char('|').opt()
                    => |_, cells, _| cells
                ),
                seq!(
                    table_delimiter_cell(),
                    seq2(char('|'), table_delimiter_cell()).plus()
                    => |first, rest: Vec<(char, TableAlignment)>| {
                        let mut cells = vec![first];
                        cells.extend(rest.into_iter().map(|(_, cell)| cell));
                        cells
                    }
                ),
            ),
            seq2(sp(), line_end(newline_sequence()))
            => |_, alignments, _| alignments
        )
    }

    /// `---`, with a `:` on the side it aligns to.
    fn table_delimiter_cell() -> impl Parser<TableAlignment> {
        seq!(
            sp(),
            char(':').opt(),
            char('-').plus(),
            seq2(char(':').opt(), sp())
            => |_, left: Option<char>, _, (right, _): (Option<char>, String)| {
                match (left.is_some(), right.is_some()) {
                    (true, true) => TableAlignment::Center,
                    (true, false) => TableAlignment::Left,
                    (false, true) => TableAlignment::Right,
                    (false, false) => TableAlignment::None,
                }
            }
        )
    }

    fn table_data_row() -> impl Parser<TableRowNode> {
        seq!(
            position(),
            sp(),
            table_row_cells(),
            seq2(sp(), line_end(newline_sequence())),
            position()
            => |start, _, cells, _, stop| TableRowNode::new(cells).at(start, stop)
        )
    }

    /// A cell's inlines, with text trimmed.
    fn table_cell_content() -> impl Parser<InlineNode> {
        seq!(
            sp(),
            table_cell_item().star(),
            sp()
            => |_, items, _| match combine_block_inlines(items) {
                InlineNode::Text(text) => TextNode { text: text.text.trim().to_string(), ..text }.into(),
                combined => combined,
            }
        )
    }

    fn table_cell_item() -> impl Parser<InlineNode> {
        seq!(
            choice_unit!(char('|'), newline_sequence()).not(),
            choice!(
                code_span(),
                direct_image(),
                direct_link(),
                autolink(),
                strong(),
                strikethrough(),
                emphasis(),
                escaped_char_node(),
                none_of("|\r\n*_~`[]!<\\").plus_string().map(|t| TextNode::new(&t).into()),
                any().map(|c| TextNode::new(&c.to_string()).into()),
            )
            => |_, node| node
        )
    }

    /// Items with `-`, `*` or `+` markers.
    pub fn bullet_list() -> impl Parser<BlockNode> {
        seq!(
            position(),
            bullet_list_item().plus(),
            position()
            => |start, items, stop| BulletListNode::new(items).at(start, stop).into()
        )
    }

    fn bullet_list_item() -> impl Parser<ListItemNode> {
        seq!(
            position(),
            non_indent_space(),
            one_of("-*+"),
            sp_plus(),
            list_item_content(),
            position()
            => |start, _, _, _, item, stop| list_item(item, start, stop)
        )
    }

    /// Items with `1.` markers, numbered from the first one's number.
    pub fn ordered_list() -> impl Parser<BlockNode> {
        seq!(
            position(),
            ordered_list_item().plus(),
            position()
            => |start, items: Vec<(usize, ListItemNode)>, stop| {
                let start_number = items[0].0;
                let items = items.into_iter().map(|(_, item)| item).collect();
                OrderedListNode::new(items).start_number(start_number).at(start, stop).into()
            }
        )
    }

    fn ordered_list_item() -> impl Parser<(usize, ListItemNode)> {
        seq!(
            position(),
            non_indent_space(),
            // Dart's `int.parse` fails past 2^63; this saturates.
            digit().plus_string().map(|digits| digits.parse().unwrap_or(usize::MAX)),
            char('.').then(sp_plus()),
            list_item_content(),
            position()
            => |start, _, number, _, item, stop| (number, list_item(item, start, stop))
        )
    }

    /// One line of a list item, with an optional GFM task box, `[ ]` or `[x]`.
    fn list_item_content() -> impl Parser<ListItemNode> {
        seq!(
            position(),
            task_checkbox().opt(),
            list_item_inlines(),
            seq2(sp(), line_end(newline_sequence())),
            position()
            => |start, task: Option<bool>, content, _, stop| {
                let span = content.span();
                let paragraph = ParagraphNode { span, ..ParagraphNode::new(content) };
                ListItemNode {
                    is_task: Some(task.is_some()),
                    is_checked: task,
                    ..ListItemNode::new(vec![paragraph.into()]).at(start, stop)
                }
            }
        )
    }

    fn task_checkbox() -> impl Parser<bool> {
        seq!(
            string("["),
            one_of(" xX"),
            string("] ").then(sp())
            => |_, check: char, _| check.eq_ignore_ascii_case(&'x')
        )
    }

    /// A list item's inlines, up to the line's end.
    fn list_item_inlines() -> impl Parser<InlineNode> {
        list_item_inline_item().plus().map(combine_block_inlines)
    }

    fn list_item_inline_item() -> impl Parser<InlineNode> {
        seq!(
            newline_sequence().not(),
            choice!(
                code_span(),
                direct_image(),
                direct_link(),
                autolink(),
                strong(),
                strikethrough(),
                emphasis(),
                raw_html_inline(),
                escaped_char_node(),
                none_of("*_~`[]!<\\\r\n").plus_string().map(|t| TextNode::new(&t).into()),
                any().map(|c| TextNode::new(&c.to_string()).into()),
            )
            => |_, node| node
        )
    }

    /// `[label]: url "title"`.
    pub fn link_reference_definition() -> impl Parser<BlockNode> {
        seq!(
            position(),
            non_indent_space(),
            char('['),
            none_of("]\r\n").plus_string(),
            string("]:").then(sp()),
            link_destination_and_title(),
            seq2(sp(), line_end(newline_sequence())),
            position()
            => |start, _, _, label: String, _, (url, title), _, stop| {
                LinkReferenceDefinitionNode {
                    title,
                    ..LinkReferenceDefinitionNode::new(&label.to_lowercase(), &url).at(start, stop)
                }
                .into()
            }
        )
    }

    pub fn paragraph() -> impl Parser<BlockNode> {
        seq!(
            position(),
            paragraph_inlines(),
            seq2(sp(), line_end(newline_sequence())),
            position()
            => |start, content, _, stop| ParagraphNode::new(content).at(start, stop).into()
        )
    }

    /// A paragraph's lines, up to a blank line or a block that interrupts it.
    fn paragraph_inlines() -> impl Parser<InlineNode> {
        paragraph_inline_line()
            .plus_with_sep(paragraph_line_break(), Trailing::Disallowed)
            .map(|lines| {
                let mut items = vec![];
                let mut breaks = lines.separators.into_iter();
                for line in lines.elements {
                    items.extend(line);
                    items.extend(breaks.next());
                }
                combine_block_inlines(items)
            })
    }

    fn paragraph_inline_line() -> impl Parser<Vec<InlineNode>> {
        paragraph_inline_item().plus()
    }

    /// A line break in a paragraph, when the next line neither is blank nor starts a block.
    fn paragraph_line_break() -> impl Parser<InlineNode> {
        seq!(
            sp(),
            line_break_node(),
            blank_line().not(),
            paragraph_interrupt_block().not()
            => |_, line_break, _, _| line_break
        )
    }

    fn line_break_node() -> impl Parser<InlineNode> {
        choice!(hard_line_break(), soft_line_break())
    }

    /// Blocks that end a paragraph without a blank line.
    fn paragraph_interrupt_block() -> impl Parser<()> {
        choice_unit!(
            atx_heading(),
            thematic_break(),
            fenced_code_block(),
            table_header_row(),
            blockquote_line(),
            bullet_list_item(),
            ordered_list_item(),
        )
    }

    fn paragraph_inline_item() -> impl Parser<InlineNode> {
        choice!(
            code_span(),
            direct_image(),
            direct_link(),
            autolink(),
            strong(),
            strikethrough(),
            emphasis(),
            raw_html_inline(),
            escaped_char_node(),
            none_of("*_~`[]!<\\\r\n")
                .plus_string()
                .map(|t| TextNode::new(&t).into()),
            none_of("\r\n").map(|c| TextNode::new(&c.to_string()).into()),
        )
    }
}

/// A code span with its edges cleaned, from `start` to `stop`.
fn code_span_node(start: usize, _: String, code: String, _: String, stop: usize) -> InlineNode {
    CodeSpanNode::new(&clean_code_span(&code))
        .at(start, stop)
        .into()
}

/// Dart's `_cleanCodeSpan`: line endings become spaces, and one space is stripped from each end
/// of code that isn't all spaces.
fn clean_code_span(code: &str) -> String {
    let code = code.replace("\r\n", " ").replace('\n', " ");
    if code.chars().count() >= 2
        && code.starts_with(' ')
        && code.ends_with(' ')
        && !code.trim().is_empty()
    {
        code[1..code.len() - 1].to_string()
    } else {
        code
    }
}
