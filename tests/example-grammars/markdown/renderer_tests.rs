//! Dart's `test/markdown/html_renderer_test.dart` and `commonmark_spec_test.dart`.

use googletest::prelude::*;

use super::ast::*;
use super::renderer::{MarkdownHtmlRenderer, markdown_to_html};

fn render(node: &impl MarkdownNode) -> String {
    node.accept(&mut MarkdownHtmlRenderer)
}

fn text(text: &str) -> InlineNode {
    TextNode::new(text).into()
}

fn paragraph(text: &str) -> BlockNode {
    ParagraphNode::new(TextNode::new(text)).into()
}

fn plain_text(node: impl Into<InlineNode>) -> String {
    MarkdownHtmlRenderer::plain_text(&node.into())
}

#[gtest]
fn escape_escapes_html_characters() {
    expect_that!(
        MarkdownHtmlRenderer::escape(r#"foo & bar < baz > "qux""#),
        eq("foo &amp; bar &lt; baz &gt; &quot;qux&quot;")
    );
}

#[gtest]
fn escape_preserves_plain_strings() {
    expect_that!(
        MarkdownHtmlRenderer::escape("hello world 123"),
        eq("hello world 123")
    );
}

#[gtest]
fn plain_text_of_every_inline_node() {
    expect_that!(plain_text(TextNode::new("simple text")), eq("simple text"));
    expect_that!(plain_text(CodeSpanNode::new("code span")), eq("code span"));
    expect_that!(
        plain_text(EmphasisNode::new(TextNode::new("emphasis"))),
        eq("emphasis")
    );
    expect_that!(
        plain_text(StrongNode::new(TextNode::new("strong"))),
        eq("strong")
    );
    expect_that!(
        plain_text(StrikethroughNode::new(TextNode::new("strike"))),
        eq("strike")
    );
    expect_that!(
        plain_text(LinkNode::new(TextNode::new("link text"), "url")),
        eq("link text")
    );
    expect_that!(
        plain_text(ImageNode::new(TextNode::new("image alt"), "img.png")),
        eq("image alt")
    );
    expect_that!(
        plain_text(AutolinkNode::new("https://dart.dev")),
        eq("https://dart.dev")
    );
    expect_that!(plain_text(LineBreakNode::new()), eq(" "));
    expect_that!(plain_text(LineBreakNode::new().hard(true)), eq(" "));
    expect_that!(
        plain_text(CompositeInlineNode::new(vec![
            text("hello "),
            CodeSpanNode::new("world").into(),
        ])),
        eq("hello world")
    );
    expect_that!(
        plain_text(RawHtmlInlineNode::new("<span>html</span>")),
        eq("")
    );
}

#[gtest]
fn plain_text_unwraps_nested_formatting() {
    expect_that!(
        plain_text(StrongNode::new(EmphasisNode::new(TextNode::new(
            "deep text"
        )))),
        eq("deep text")
    );
}

#[gtest]
fn headings_for_levels_1_to_6() {
    for level in 1..=6 {
        let node = HeadingNode::new(level, TextNode::new(&format!("Heading {level}")));
        expect_that!(
            render(&node),
            eq(&format!("<h{level}>Heading {level}</h{level}>"))
        );
    }
}

#[gtest]
fn paragraph_with_formatted_inlines() {
    let node = ParagraphNode::new(CompositeInlineNode::new(vec![
        text("Normal "),
        EmphasisNode::new(TextNode::new("italic")).into(),
        text(" and "),
        StrongNode::new(TextNode::new("bold")).into(),
        text(" and "),
        StrikethroughNode::new(TextNode::new("deleted")).into(),
        text("."),
    ]));
    expect_that!(
        render(&node),
        eq("<p>Normal <em>italic</em> and <strong>bold</strong> and <del>deleted</del>.</p>")
    );
}

#[gtest]
fn fenced_code_block_with_language() {
    let node = FencedCodeBlockNode::new(r#"void main() => print("<hi>");"#).info("dart");
    expect_that!(
        render(&node),
        eq(
            r#"<pre><code class="language-dart">void main() =&gt; print(&quot;&lt;hi&gt;&quot;);</code></pre>"#
        )
    );
}

#[gtest]
fn fenced_code_block_without_info() {
    expect_that!(
        render(&FencedCodeBlockNode::new("simple code")),
        eq("<pre><code>simple code</code></pre>")
    );
}

#[gtest]
fn fenced_code_block_with_extra_info() {
    let node = FencedCodeBlockNode::new("x = 1").info("python {class=runnable}");
    expect_that!(
        render(&node),
        eq(r#"<pre><code class="language-python">x = 1</code></pre>"#)
    );
}

#[gtest]
fn indented_code_block_is_escaped() {
    expect_that!(
        render(&IndentedCodeBlockNode::new("  code & text <tag>")),
        eq("<pre><code>  code &amp; text &lt;tag&gt;</code></pre>")
    );
}

#[gtest]
fn thematic_break() {
    expect_that!(render(&ThematicBreakNode::new()), eq("<hr />"));
}

#[gtest]
fn blockquote_with_several_children() {
    let node = BlockquoteNode::new(vec![
        HeadingNode::new(2, TextNode::new("Quote Header")).into(),
        paragraph("Quote Body"),
    ]);
    expect_that!(
        render(&node),
        eq("<blockquote>\n<h2>Quote Header</h2>\n<p>Quote Body</p>\n</blockquote>")
    );
}

#[gtest]
fn tight_and_loose_bullet_lists() {
    let tight = BulletListNode::new(vec![
        ListItemNode::new(vec![paragraph("Item A")]),
        ListItemNode::new(vec![paragraph("Item B")]),
    ])
    .tight(true);
    expect_that!(
        render(&tight),
        eq("<ul>\n<li>Item A</li>\n<li>Item B</li>\n</ul>")
    );

    let loose =
        BulletListNode::new(vec![ListItemNode::new(vec![paragraph("Item 1")])]).tight(false);
    expect_that!(render(&loose), eq("<ul>\n<li><p>Item 1</p></li>\n</ul>"));
}

#[gtest]
fn task_list_items() {
    let node = BulletListNode::new(vec![
        ListItemNode::new(vec![paragraph("Todo")])
            .task(true)
            .checked(false),
        ListItemNode::new(vec![paragraph("Done")])
            .task(true)
            .checked(true),
    ]);
    expect_that!(
        render(&node),
        eq(concat!(
            "<ul>\n",
            r#"<li><input type="checkbox" disabled="" /> Todo</li>"#,
            "\n",
            r#"<li><input type="checkbox" checked="" disabled="" /> Done</li>"#,
            "\n</ul>"
        ))
    );
}

#[gtest]
fn empty_list_item_and_visit_list_item() {
    expect_that!(
        MarkdownHtmlRenderer.visit_list_item(&ListItemNode::new(vec![])),
        eq("<li></li>")
    );
}

#[gtest]
fn ordered_list_start_numbers() {
    let list = |start| {
        OrderedListNode::new(vec![ListItemNode::new(vec![paragraph("First")])]).start_number(start)
    };
    expect_that!(render(&list(1)), eq("<ol>\n<li>First</li>\n</ol>"));
    expect_that!(
        render(&list(5)),
        eq("<ol start=\"5\">\n<li>First</li>\n</ol>")
    );
}

/// Not in dart's tests.
#[gtest]
fn loose_ordered_list() {
    let list = OrderedListNode::new(vec![ListItemNode::new(vec![paragraph("First")])]).tight(false);
    expect_that!(render(&list), eq("<ol>\n<li><p>First</p></li>\n</ol>"));
}

#[gtest]
fn empty_table() {
    expect_that!(
        render(&TableNode::new(vec![], vec![])),
        eq("<table></table>")
    );
}

#[gtest]
fn table_with_header_body_and_alignments() {
    let row = |cells: [&str; 5]| {
        TableRowNode::new(
            cells
                .into_iter()
                .map(|cell| TableCellNode::new(TextNode::new(cell)))
                .collect(),
        )
    };
    let table = TableNode::new(
        vec![
            row(["Left", "Center", "Right", "Default", "Overflow"]).header(true),
            row(["L1", "C1", "R1", "D1", "O1"]),
        ],
        vec![
            TableAlignment::Left,
            TableAlignment::Center,
            TableAlignment::Right,
            TableAlignment::None,
        ],
    );
    expect_that!(
        render(&table),
        eq(concat!(
            "<table>\n",
            "<thead>\n",
            "<tr>\n",
            "  <th align=\"left\">Left</th>\n",
            "  <th align=\"center\">Center</th>\n",
            "  <th align=\"right\">Right</th>\n",
            "  <th>Default</th>\n",
            "  <th>Overflow</th>\n",
            "</tr>\n",
            "</thead>\n",
            "<tbody>\n",
            "<tr>\n",
            "  <td align=\"left\">L1</td>\n",
            "  <td align=\"center\">C1</td>\n",
            "  <td align=\"right\">R1</td>\n",
            "  <td>D1</td>\n",
            "  <td>O1</td>\n",
            "</tr>\n",
            "</tbody>\n",
            "</table>",
        ))
    );
}

#[gtest]
fn visit_table_row_and_cell() {
    let row = |is_header, cells: [&str; 2]| {
        TableRowNode::new(
            cells
                .into_iter()
                .map(|cell| TableCellNode::new(TextNode::new(cell)))
                .collect(),
        )
        .header(is_header)
    };
    let mut renderer = MarkdownHtmlRenderer;
    expect_that!(
        renderer.visit_table_row(&row(true, ["H1", "H2"])),
        eq("<tr><th>H1</th><th>H2</th></tr>")
    );
    expect_that!(
        renderer.visit_table_row(&row(false, ["D1", "D2"])),
        eq("<tr><td>D1</td><td>D2</td></tr>")
    );
    expect_that!(
        renderer.visit_table_cell(&TableCellNode::new(TextNode::new("cell content"))),
        eq("cell content")
    );
}

#[gtest]
fn html_block_verbatim() {
    let html = r#"<div class="note"><p>raw</p></div>"#;
    expect_that!(render(&HtmlBlockNode::new(html)), eq(html));
}

#[gtest]
fn raw_html_inline_verbatim() {
    expect_that!(
        render(&RawHtmlInlineNode::new("<span>badge</span>")),
        eq("<span>badge</span>")
    );
}

#[gtest]
fn link_reference_definition_renders_nothing() {
    let node = LinkReferenceDefinitionNode::new("ref", "https://example.com").title("Title");
    expect_that!(render(&node), eq(""));
}

#[gtest]
fn link_with_and_without_title() {
    expect_that!(
        render(&LinkNode::new(TextNode::new("Dart"), "https://dart.dev")),
        eq(r#"<a href="https://dart.dev">Dart</a>"#)
    );
    let node = LinkNode::new(TextNode::new("Dart & Flutter"), "https://dart.dev?a=1&b=2")
        .title(r#"The "Official" Site"#);
    expect_that!(
        render(&node),
        eq(
            r#"<a href="https://dart.dev?a=1&amp;b=2" title="The &quot;Official&quot; Site">Dart &amp; Flutter</a>"#
        )
    );
}

#[gtest]
fn image_with_and_without_title() {
    expect_that!(
        render(&ImageNode::new(TextNode::new("A logo"), "logo.png")),
        eq(r#"<img src="logo.png" alt="A logo" />"#)
    );
    let node = ImageNode::new(
        CompositeInlineNode::new(vec![text("Image "), CodeSpanNode::new("tag").into()]),
        "pic.png",
    )
    .title(r#"Hover "Text""#);
    expect_that!(
        render(&node),
        eq(r#"<img src="pic.png" alt="Image tag" title="Hover &quot;Text&quot;" />"#)
    );
}

#[gtest]
fn autolink_for_url_and_email() {
    expect_that!(
        render(&AutolinkNode::new("https://dart.dev")),
        eq(r#"<a href="https://dart.dev">https://dart.dev</a>"#)
    );
    expect_that!(
        render(&AutolinkNode::new("support@example.com").email(true)),
        eq(r#"<a href="mailto:support@example.com">support@example.com</a>"#)
    );
}

#[gtest]
fn soft_and_hard_line_breaks() {
    expect_that!(render(&LineBreakNode::new()), eq("\n"));
    expect_that!(render(&LineBreakNode::new().hard(true)), eq("<br />\n"));
}

#[gtest]
fn document_joins_non_empty_blocks() {
    let document = DocumentNode::new(vec![
        HeadingNode::new(1, TextNode::new("Title")).into(),
        LinkReferenceDefinitionNode::new("ref", "https://example.com").into(),
        paragraph("Hello world."),
        ThematicBreakNode::new().into(),
    ]);
    expect_that!(
        render(&document),
        eq("<h1>Title</h1>\n<p>Hello world.</p>\n<hr />")
    );
}

#[gtest]
fn tight_list_item_with_non_paragraph_child() {
    let node = BulletListNode::new(vec![ListItemNode::new(vec![
        paragraph("Item"),
        IndentedCodeBlockNode::new("code\n").into(),
    ])]);
    expect_that!(
        render(&node),
        eq("<ul>\n<li>Item<pre><code>code\n</code></pre></li>\n</ul>")
    );
}

// commonmark_spec_test.dart

#[gtest]
fn spec_atx_headings() {
    expect_that!(markdown_to_html("# foo"), eq("<h1>foo</h1>"));
    expect_that!(markdown_to_html("## foo"), eq("<h2>foo</h2>"));
    expect_that!(markdown_to_html("### foo"), eq("<h3>foo</h3>"));
    expect_that!(markdown_to_html("#### foo"), eq("<h4>foo</h4>"));
    expect_that!(markdown_to_html("##### foo"), eq("<h5>foo</h5>"));
    expect_that!(markdown_to_html("###### foo"), eq("<h6>foo</h6>"));
    expect_that!(markdown_to_html("# foo #######"), eq("<h1>foo</h1>"));
}

#[gtest]
fn spec_thematic_breaks() {
    for input in ["***", "---", "___", "   ***"] {
        expect_that!(markdown_to_html(input), eq("<hr />"));
    }
}

#[gtest]
fn spec_fenced_code_blocks() {
    expect_that!(
        markdown_to_html("```\n<\n >\n```"),
        eq("<pre><code>&lt;\n &gt;\n</code></pre>")
    );
    expect_that!(
        markdown_to_html("```dart\nprint(\"hi\");\n```"),
        eq("<pre><code class=\"language-dart\">print(&quot;hi&quot;);\n</code></pre>")
    );
}

#[gtest]
fn spec_blockquotes() {
    expect_that!(
        markdown_to_html("> # Foo\n> bar\n"),
        eq("<blockquote>\n<h1>Foo</h1>\n<p>bar</p>\n</blockquote>")
    );
}

#[gtest]
fn spec_lists() {
    expect_that!(
        markdown_to_html("- foo\n- bar\n"),
        eq("<ul>\n<li>foo</li>\n<li>bar</li>\n</ul>")
    );
    expect_that!(
        markdown_to_html("1. foo\n2. bar\n"),
        eq("<ol>\n<li>foo</li>\n<li>bar</li>\n</ol>")
    );
    expect_that!(
        markdown_to_html("3. foo\n4. bar\n"),
        eq("<ol start=\"3\">\n<li>foo</li>\n<li>bar</li>\n</ol>")
    );
}

#[gtest]
fn spec_code_spans() {
    expect_that!(markdown_to_html("`foo`"), eq("<p><code>foo</code></p>"));
    expect_that!(
        markdown_to_html("`` `foo` ``"),
        eq("<p><code>`foo`</code></p>")
    );
}

#[gtest]
fn spec_emphasis_and_strong() {
    expect_that!(markdown_to_html("*foo bar*"), eq("<p><em>foo bar</em></p>"));
    expect_that!(markdown_to_html("_foo bar_"), eq("<p><em>foo bar</em></p>"));
    expect_that!(
        markdown_to_html("**foo bar**"),
        eq("<p><strong>foo bar</strong></p>")
    );
    expect_that!(
        markdown_to_html("__foo bar__"),
        eq("<p><strong>foo bar</strong></p>")
    );
    expect_that!(
        markdown_to_html("**foo *bar* baz**"),
        eq("<p><strong>foo <em>bar</em> baz</strong></p>")
    );
}

#[gtest]
fn spec_links_and_images() {
    expect_that!(
        markdown_to_html("[link](/uri \"title\")"),
        eq("<p><a href=\"/uri\" title=\"title\">link</a></p>")
    );
    expect_that!(
        markdown_to_html("[link](https://example.com/foo_bar_baz)"),
        eq("<p><a href=\"https://example.com/foo_bar_baz\">link</a></p>")
    );
    expect_that!(
        markdown_to_html("![foo](/url \"title\")"),
        eq("<p><img src=\"/url\" alt=\"foo\" title=\"title\" /></p>")
    );
    expect_that!(
        markdown_to_html("<https://example.com>"),
        eq("<p><a href=\"https://example.com\">https://example.com</a></p>")
    );
    expect_that!(
        markdown_to_html("<https://example.com/foo_bar_baz>"),
        eq(
            "<p><a href=\"https://example.com/foo_bar_baz\">https://example.com/foo_bar_baz</a></p>"
        )
    );
    expect_that!(
        markdown_to_html("<foo@example.com>"),
        eq("<p><a href=\"mailto:foo@example.com\">foo@example.com</a></p>")
    );
    let badge = "[![Pub Package](https://img.shields.io/pub/v/petitparser_examples.svg)](https://pub.dev/packages/petitparser_examples)";
    let badge_html = "<a href=\"https://pub.dev/packages/petitparser_examples\"><img src=\"https://img.shields.io/pub/v/petitparser_examples.svg\" alt=\"Pub Package\" /></a>";
    expect_that!(
        markdown_to_html(&format!("{badge}\n{badge}")),
        eq(&format!("<p>{badge_html}\n{badge_html}</p>"))
    );
}

#[gtest]
fn spec_gfm_tables() {
    let html = markdown_to_html("| foo | bar |\n| --- | --- |\n| baz | bim |");
    expect_that!(html, contains_substring("<table>"));
    expect_that!(html, contains_substring("<th>foo</th>"));
    expect_that!(html, contains_substring("<td>baz</td>"));
}

#[gtest]
fn spec_gfm_strikethrough() {
    expect_that!(
        markdown_to_html("~~deleted~~"),
        eq("<p><del>deleted</del></p>")
    );
}

#[gtest]
fn spec_gfm_task_lists() {
    let html = markdown_to_html("- [ ] unchecked\n- [x] checked");
    expect_that!(
        html,
        contains_substring(r#"<input type="checkbox" disabled="" /> unchecked"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<input type="checkbox" checked="" disabled="" /> checked"#)
    );
}
