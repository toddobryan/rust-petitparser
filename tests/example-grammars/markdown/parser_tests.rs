//! Dart's `test/markdown/grammar/{lexical,blocks,inlines}_test.dart` and `linter_test.dart`.

use std::fmt::Debug;
use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::ast::*;
use super::parser::{MarkdownGrammar, parse_markdown};

/// The value of parsing all of `input`, as dart's `isSuccess` checks.
fn value<T: Debug + 'static>(parser: &impl Parser<T>, input: &str) -> T {
    parser
        .parse(input)
        .unwrap_or_else(|e| panic!("expected success for {input:?}, got {e}"))
        .value
}

fn fails<T: Debug + 'static>(parser: &impl Parser<T>, input: &str) -> bool {
    parser.parse(input).is_err()
}

fn inline(node: impl Into<InlineNode>) -> InlineNode {
    node.into()
}

fn block(node: impl Into<BlockNode>) -> BlockNode {
    node.into()
}

fn text(text: &str) -> InlineNode {
    TextNode::new(text).into()
}

fn paragraph(text: &str) -> BlockNode {
    ParagraphNode::new(TextNode::new(text)).into()
}

#[gtest]
fn linter_reports_nothing() {
    // Dart's linter leaves out its info rules, such as "Duplicate parser".
    let issues: Vec<String> = linter(Rc::new(MarkdownGrammar::new()), ALL_LINTER_RULES)
        .into_iter()
        .filter(|issue| issue.severity != LinterType::Info)
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}

#[gtest]
fn newline_sequence() {
    let g = MarkdownGrammar::new();
    let p = g.newline_sequence().end();
    expect_that!(value(&p, "\n"), eq("\n"));
    expect_that!(value(&p, "\r\n"), eq("\r\n"));
    expect_that!(value(&p, "\r"), eq("\r"));
    expect_true!(fails(&p, " "));
}

#[gtest]
fn non_indent_space() {
    let g = MarkdownGrammar::new();
    let p = g.non_indent_space().end();
    expect_that!(value(&p, ""), eq(""));
    expect_that!(value(&p, " "), eq(" "));
    expect_that!(value(&p, "  "), eq("  "));
    expect_that!(value(&p, "   "), eq("   "));
    expect_true!(fails(&p, "    "));
}

#[gtest]
fn indent() {
    let g = MarkdownGrammar::new();
    let p = g.indent().end();
    expect_that!(value(&p, "    "), eq("    "));
    expect_that!(value(&p, "\t"), eq("\t"));
    expect_true!(fails(&p, "   "));
}

#[gtest]
fn escaped_char() {
    let g = MarkdownGrammar::new();
    let p = g.escaped_char().end();
    expect_that!(value(&p, r"\*"), eq("*"));
    expect_that!(value(&p, r"\_"), eq("_"));
    expect_that!(value(&p, r"\["), eq("["));
    expect_that!(value(&p, r"\]"), eq("]"));
    expect_that!(value(&p, r"\`"), eq("`"));
    expect_that!(value(&p, r"\\"), eq(r"\"));
    expect_true!(fails(&p, r"\a"));
}

#[gtest]
fn blank_line() {
    let g = MarkdownGrammar::new();
    let p = g.blank_line().end();
    value(&p, "\n");
    value(&p, "   \n");
    value(&p, "\t\r\n");
    expect_true!(fails(&p, "foo\n"));
}

#[gtest]
fn html_entity() {
    let g = MarkdownGrammar::new();
    let p = g.html_entity().end();
    for entity in ["&amp;", "&lt;", "&gt;", "&#160;", "&#xA0;"] {
        expect_that!(value(&p, entity), eq(entity));
    }
    expect_true!(fails(&p, "&amp"));
}

#[gtest]
fn atx_heading() {
    let g = MarkdownGrammar::new();
    let p = g.atx_heading().end();
    expect_that!(
        value(&p, "# Heading 1"),
        eq(&block(HeadingNode::new(1, TextNode::new("Heading 1"))))
    );
    expect_that!(
        value(&p, "### Level 3 Heading"),
        eq(&block(HeadingNode::new(
            3,
            TextNode::new("Level 3 Heading")
        )))
    );
    expect_that!(
        value(&p, "## Heading with **bold** ##"),
        eq(&block(HeadingNode::new(
            2,
            CompositeInlineNode::new(vec![
                text("Heading with "),
                inline(StrongNode::new(TextNode::new("bold"))),
            ])
        )))
    );
    expect_that!(
        value(&p, "## **bold**   "),
        eq(&block(HeadingNode::new(
            2,
            StrongNode::new(TextNode::new("bold"))
        )))
    );
    expect_that!(
        value(&p, "## Heading **bold**   "),
        eq(&block(HeadingNode::new(
            2,
            CompositeInlineNode::new(vec![
                text("Heading "),
                inline(StrongNode::new(TextNode::new("bold"))),
            ])
        )))
    );
}

#[gtest]
fn thematic_break() {
    let g = MarkdownGrammar::new();
    let p = g.thematic_break().end();
    for input in ["---", "***", "___", "- - -", "* * * *"] {
        expect_that!(value(&p, input), eq(&block(ThematicBreakNode::new())));
    }
    expect_true!(fails(&p, "--"));
}

#[gtest]
fn fenced_code_block() {
    let g = MarkdownGrammar::new();
    let p = g.fenced_code_block().end();
    expect_that!(
        value(&p, "```dart\nvoid main() {}\n```"),
        eq(&block(
            FencedCodeBlockNode::new("void main() {}\n").info("dart")
        ))
    );
    expect_that!(
        value(&p, "~~~\nraw text\n~~~"),
        eq(&block(FencedCodeBlockNode::new("raw text\n")))
    );
}

#[gtest]
fn indented_code_block() {
    let g = MarkdownGrammar::new();
    let p = g.indented_code_block().end();
    expect_that!(
        value(&p, "    line 1\n    line 2\n"),
        eq(&block(IndentedCodeBlockNode::new("line 1\nline 2\n")))
    );
}

#[gtest]
fn blockquote() {
    let g = MarkdownGrammar::new();
    let p = g.blockquote().end();
    expect_that!(
        value(&p, "> Hello quote\n"),
        eq(&block(BlockquoteNode::new(vec![paragraph("Hello quote")])))
    );
}

fn item(text: &str) -> ListItemNode {
    ListItemNode::new(vec![paragraph(text)]).task(false)
}

#[gtest]
fn bullet_list() {
    let g = MarkdownGrammar::new();
    let p = g.bullet_list().end();
    expect_that!(
        value(&p, "- Item 1\n- Item 2\n"),
        eq(&block(BulletListNode::new(vec![
            item("Item 1"),
            item("Item 2")
        ])))
    );
    expect_that!(
        value(&p, "- [ ] Task 1\n- [x] Task 2\n"),
        eq(&block(BulletListNode::new(vec![
            ListItemNode::new(vec![paragraph("Task 1")])
                .task(true)
                .checked(false),
            ListItemNode::new(vec![paragraph("Task 2")])
                .task(true)
                .checked(true),
        ])))
    );
}

#[gtest]
fn ordered_list() {
    let g = MarkdownGrammar::new();
    let p = g.ordered_list().end();
    expect_that!(
        value(&p, "1. First\n2. Second\n"),
        eq(&block(
            OrderedListNode::new(vec![item("First"), item("Second")]).start_number(1)
        ))
    );
}

#[gtest]
fn table() {
    let g = MarkdownGrammar::new();
    let p = g.table().end();
    let rows = || {
        vec![
            TableRowNode::new(vec![
                TableCellNode::new(TextNode::new("A")),
                TableCellNode::new(TextNode::new("B")),
            ])
            .header(true),
            TableRowNode::new(vec![
                TableCellNode::new(TextNode::new("1")),
                TableCellNode::new(TextNode::new("2")),
            ]),
        ]
    };
    expect_that!(
        value(&p, "| A | B |\n| :--- | ---: |\n| 1 | 2 |"),
        eq(&block(TableNode::new(
            rows(),
            vec![TableAlignment::Left, TableAlignment::Right]
        )))
    );
    expect_that!(
        value(&p, "A | B\n--- | ---\n1 | 2"),
        eq(&block(TableNode::new(
            rows(),
            vec![TableAlignment::None, TableAlignment::None]
        )))
    );
}

#[gtest]
fn link_reference_definition() {
    let g = MarkdownGrammar::new();
    let p = g.link_reference_definition().end();
    expect_that!(
        value(&p, "[id]: https://example.com \"title\""),
        eq(&block(
            LinkReferenceDefinitionNode::new("id", "https://example.com").title("title")
        ))
    );
}

#[gtest]
fn paragraph_rule() {
    let g = MarkdownGrammar::new();
    let p = g.paragraph().end();
    expect_that!(
        value(&p, "Simple paragraph text."),
        eq(&paragraph("Simple paragraph text."))
    );
    expect_that!(
        value(&p, "Line 1\nLine 2\nLine 3"),
        eq(&block(ParagraphNode::new(CompositeInlineNode::new(vec![
            text("Line 1"),
            inline(LineBreakNode::new()),
            text("Line 2"),
            inline(LineBreakNode::new()),
            text("Line 3"),
        ]))))
    );
}

#[gtest]
fn code_span() {
    let g = MarkdownGrammar::new();
    let p = g.code_span().end();
    expect_that!(value(&p, "`foo`"), eq(&inline(CodeSpanNode::new("foo"))));
    expect_that!(
        value(&p, "``foo ` bar``"),
        eq(&inline(CodeSpanNode::new("foo ` bar")))
    );
    expect_that!(value(&p, "` foo `"), eq(&inline(CodeSpanNode::new("foo"))));
    expect_that!(
        value(&p, "```foo `` bar```"),
        eq(&inline(CodeSpanNode::new("foo `` bar")))
    );
    expect_true!(fails(&p, "`foo"));
}

#[gtest]
fn autolink() {
    let g = MarkdownGrammar::new();
    let p = g.autolink().end();
    expect_that!(
        value(&p, "<https://example.com/test>"),
        eq(&inline(AutolinkNode::new("https://example.com/test")))
    );
    expect_that!(
        value(&p, "<user@example.com>"),
        eq(&inline(AutolinkNode::new("user@example.com").email(true)))
    );
    expect_true!(fails(&p, "<not a link>"));
}

#[gtest]
fn direct_link() {
    let g = MarkdownGrammar::new();
    let p = g.direct_link().end();
    expect_that!(
        value(&p, "[example](https://example.com)"),
        eq(&inline(LinkNode::new(
            TextNode::new("example"),
            "https://example.com"
        )))
    );
    expect_that!(
        value(&p, "[example](https://example.com \"My Title\")"),
        eq(&inline(
            LinkNode::new(TextNode::new("example"), "https://example.com").title("My Title")
        ))
    );
    expect_that!(
        value(&p, "[**bold**](https://example.com)"),
        eq(&inline(LinkNode::new(
            StrongNode::new(TextNode::new("bold")),
            "https://example.com"
        )))
    );
    expect_that!(
        value(
            &p,
            "[![Pub Package](https://img.shields.io/pub/v/petitparser_examples.svg)](https://pub.dev/packages/petitparser_examples)"
        ),
        eq(&inline(LinkNode::new(
            ImageNode::new(
                TextNode::new("Pub Package"),
                "https://img.shields.io/pub/v/petitparser_examples.svg"
            ),
            "https://pub.dev/packages/petitparser_examples"
        )))
    );
}

#[gtest]
fn direct_image() {
    let g = MarkdownGrammar::new();
    let p = g.direct_image().end();
    expect_that!(
        value(&p, "![alt text](/img.png)"),
        eq(&inline(ImageNode::new(
            TextNode::new("alt text"),
            "/img.png"
        )))
    );
    expect_that!(
        value(&p, "![alt text](/img.png \"Image Title\")"),
        eq(&inline(
            ImageNode::new(TextNode::new("alt text"), "/img.png").title("Image Title")
        ))
    );
}

#[gtest]
fn strong() {
    let g = MarkdownGrammar::new();
    let p = g.strong().end();
    let bold_text = inline(StrongNode::new(TextNode::new("bold text")));
    expect_that!(value(&p, "**bold text**"), eq(&bold_text));
    expect_that!(value(&p, "__bold text__"), eq(&bold_text));
    expect_that!(
        value(&p, "**bold *and italic***"),
        eq(&inline(StrongNode::new(CompositeInlineNode::new(vec![
            text("bold "),
            inline(EmphasisNode::new(TextNode::new("and italic"))),
        ]))))
    );
}

#[gtest]
fn emphasis() {
    let g = MarkdownGrammar::new();
    let p = g.emphasis().end();
    let italic = inline(EmphasisNode::new(TextNode::new("italic")));
    expect_that!(value(&p, "*italic*"), eq(&italic));
    expect_that!(value(&p, "_italic_"), eq(&italic));
}

#[gtest]
fn strikethrough() {
    let g = MarkdownGrammar::new();
    let p = g.strikethrough().end();
    expect_that!(
        value(&p, "~~deleted~~"),
        eq(&inline(StrikethroughNode::new(TextNode::new("deleted"))))
    );
}

#[gtest]
fn hard_line_break_and_raw_html_inline() {
    let g = MarkdownGrammar::new();
    let hard = inline(LineBreakNode::new().hard(true));
    let p = g.hard_line_break().end();
    expect_that!(value(&p, "  \n"), eq(&hard));
    expect_that!(value(&p, "\\\n"), eq(&hard));

    let html = g.raw_html_inline().end();
    expect_that!(
        value(&html, "<span>"),
        eq(&inline(RawHtmlInlineNode::new("<span>")))
    );
}

#[gtest]
fn inlines_composite_sequence() {
    let g = MarkdownGrammar::new();
    let p = g.inlines().end();
    expect_that!(
        value(&p, "Hello **world**!"),
        eq(&inline(CompositeInlineNode::new(vec![
            text("Hello "),
            inline(StrongNode::new(TextNode::new("world"))),
            text("!"),
        ])))
    );
    expect_that!(
        value(&p, "See `code` and *italic*"),
        eq(&inline(CompositeInlineNode::new(vec![
            text("See "),
            inline(CodeSpanNode::new("code")),
            text(" and "),
            inline(EmphasisNode::new(TextNode::new("italic"))),
        ])))
    );
    expect_that!(value(&p, "a*b"), eq(&text("a*b")));
}

/// Not in dart's tests: spans count chars, so text after an emoji starts one place later than in
/// dart, which counts UTF-16 code units.
#[gtest]
fn spans_count_chars() {
    let document = parse_markdown("😀 **bold**");
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected a paragraph, got {}", document.blocks[0]);
    };
    let InlineNode::CompositeInline(content) = &paragraph.content else {
        panic!("expected a composite, got {}", paragraph.content);
    };
    expect_that!(content.children[1].start(), some(eq(2)));
    expect_that!(content.children[1].stop(), some(eq(10)));
}
