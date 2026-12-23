//! Dart's `test/markdown/ast_test.dart`.

use std::collections::hash_map::DefaultHasher;
use std::fmt::{Debug, Display};
use std::hash::{Hash, Hasher};

use googletest::prelude::*;

use super::ast::*;
use super::renderer::MarkdownHtmlRenderer;

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Dart's three checks on a node: `a` equals `b` and hashes the same, and differs from `c`.
fn check_equality<T: PartialEq + Hash + Debug>(a: &T, b: &T, c: &T) {
    expect_that!(a, eq(b));
    expect_that!(hash(a), eq(hash(b)));
    expect_that!(a, not(eq(c)));
}

fn shown(node: &impl Display) -> String {
    node.to_string()
}

fn text(text: &str) -> InlineNode {
    TextNode::new(text).into()
}

fn paragraph(text: &str) -> BlockNode {
    ParagraphNode::new(TextNode::new(text)).into()
}

#[gtest]
fn ast_equality_and_hash() {
    check_equality(
        &HeadingNode::new(1, TextNode::new("Title")),
        &HeadingNode::new(1, TextNode::new("Title")),
        &HeadingNode::new(2, TextNode::new("Title")),
    );
}

#[gtest]
fn document_equality() {
    let document = || {
        DocumentNode::new(vec![
            HeadingNode::new(1, TextNode::new("Hello")).into(),
            paragraph("World"),
        ])
    };
    expect_that!(document(), eq(&document()));
    expect_that!(hash(&document()), eq(hash(&document())));
}

#[gtest]
fn renderer_renders_complete_document() {
    let document = DocumentNode::new(vec![
        HeadingNode::new(1, TextNode::new("My Heading")).into(),
        ParagraphNode::new(CompositeInlineNode::new(vec![
            text("This is "),
            StrongNode::new(TextNode::new("bold")).into(),
            text(" and "),
            EmphasisNode::new(TextNode::new("italic")).into(),
            text(" and "),
            CodeSpanNode::new("code").into(),
            text("."),
        ]))
        .into(),
        ThematicBreakNode::new().into(),
        BulletListNode::new(vec![
            ListItemNode::new(vec![paragraph("First")]).task(false),
            ListItemNode::new(vec![paragraph("Done")])
                .task(true)
                .checked(true),
        ])
        .into(),
    ]);
    expect_that!(
        document.accept(&mut MarkdownHtmlRenderer),
        eq("<h1>My Heading</h1>
<p>This is <strong>bold</strong> and <em>italic</em> and <code>code</code>.</p>
<hr />
<ul>
<li>First</li>
<li><input type=\"checkbox\" checked=\"\" disabled=\"\" /> Done</li>
</ul>")
    );
}

#[gtest]
fn renderer_escapes_html_characters() {
    let document = DocumentNode::new(vec![paragraph(r#"Tom & Jerry <cartoon> "fun""#)]);
    expect_that!(
        document.accept(&mut MarkdownHtmlRenderer),
        eq("<p>Tom &amp; Jerry &lt;cartoon&gt; &quot;fun&quot;</p>")
    );
}

#[gtest]
fn table_rendering_with_alignments() {
    let table = TableNode::new(
        vec![
            TableRowNode::new(vec![
                TableCellNode::new(TextNode::new("Left")),
                TableCellNode::new(TextNode::new("Center")),
            ])
            .header(true),
            TableRowNode::new(vec![
                TableCellNode::new(TextNode::new("1")),
                TableCellNode::new(TextNode::new("2")),
            ]),
        ],
        vec![TableAlignment::Left, TableAlignment::Center],
    );
    let html = table.accept(&mut MarkdownHtmlRenderer);
    expect_that!(html, contains_substring(r#"<th align="left">Left</th>"#));
    expect_that!(
        html,
        contains_substring(r#"<th align="center">Center</th>"#)
    );
    expect_that!(html, contains_substring(r#"<td align="left">1</td>"#));
    expect_that!(html, contains_substring(r#"<td align="center">2</td>"#));
}

#[gtest]
fn block_document() {
    let d1 = DocumentNode::new(vec![paragraph("text")]);
    check_equality(
        &d1,
        &DocumentNode::new(vec![paragraph("text")]),
        &DocumentNode::new(vec![]),
    );
    expect_that!(shown(&d1), contains_substring("DocumentNode"));
}

#[gtest]
fn block_heading() {
    let h1 = HeadingNode::new(1, TextNode::new("Title"));
    check_equality(
        &h1,
        &HeadingNode::new(1, TextNode::new("Title")),
        &HeadingNode::new(2, TextNode::new("Title")),
    );
    expect_that!(
        shown(&h1),
        eq(r#"HeadingNode(level: 1, content: TextNode("Title"))"#)
    );
}

#[gtest]
fn block_paragraph() {
    let p1 = ParagraphNode::new(TextNode::new("A"));
    check_equality(
        &p1,
        &ParagraphNode::new(TextNode::new("A")),
        &ParagraphNode::new(TextNode::new("B")),
    );
    expect_that!(shown(&p1), eq(r#"ParagraphNode(TextNode("A"))"#));
}

#[gtest]
fn block_blockquote() {
    let b1 = BlockquoteNode::new(vec![paragraph("quote")]);
    check_equality(
        &b1,
        &BlockquoteNode::new(vec![paragraph("quote")]),
        &BlockquoteNode::new(vec![paragraph("other")]),
    );
    expect_that!(shown(&b1), contains_substring("BlockquoteNode"));
}

#[gtest]
fn block_fenced_code_block() {
    let f1 = FencedCodeBlockNode::new("print(1)").info("dart");
    let f2 = FencedCodeBlockNode::new("print(1)").info("dart");
    check_equality(
        &f1,
        &f2,
        &FencedCodeBlockNode::new("print(1)").info("python"),
    );
    expect_that!(
        f1,
        not(eq(&FencedCodeBlockNode::new("print(2)").info("dart")))
    );
    expect_that!(
        shown(&f1),
        eq("FencedCodeBlockNode(info: dart, code: print(1))")
    );
}

#[gtest]
fn block_indented_code_block() {
    let c1 = IndentedCodeBlockNode::new("code1");
    check_equality(
        &c1,
        &IndentedCodeBlockNode::new("code1"),
        &IndentedCodeBlockNode::new("code2"),
    );
    expect_that!(shown(&c1), eq("IndentedCodeBlockNode(code1)"));
}

#[gtest]
fn block_thematic_break() {
    let t1 = ThematicBreakNode::new();
    expect_that!(t1, eq(&ThematicBreakNode::new()));
    expect_that!(hash(&t1), eq(hash(&ThematicBreakNode::new())));
    expect_that!(shown(&t1), eq("ThematicBreakNode()"));
}

#[gtest]
fn block_bullet_list_and_list_item() {
    let item1 = ListItemNode::new(vec![paragraph("1")]);
    check_equality(
        &item1,
        &ListItemNode::new(vec![paragraph("1")]),
        &ListItemNode::new(vec![paragraph("1")])
            .task(true)
            .checked(true),
    );
    expect_that!(shown(&item1), contains_substring("ListItemNode"));

    let list1 = BulletListNode::new(vec![item1.clone()]).tight(true);
    check_equality(
        &list1,
        &BulletListNode::new(vec![item1.clone()]).tight(true),
        &BulletListNode::new(vec![item1]).tight(false),
    );
    expect_that!(
        shown(&list1),
        contains_substring("BulletListNode(isTight: true")
    );
}

#[gtest]
fn block_ordered_list() {
    let list = |start| {
        OrderedListNode::new(vec![ListItemNode::new(vec![paragraph("1")])]).start_number(start)
    };
    let o1 = list(1);
    check_equality(&o1, &list(1), &list(2));
    expect_that!(
        shown(&o1),
        contains_substring("OrderedListNode(start: 1, isTight: true")
    );
}

#[gtest]
fn block_table_row_and_cell() {
    let cell1 = TableCellNode::new(TextNode::new("A"));
    check_equality(
        &cell1,
        &TableCellNode::new(TextNode::new("A")),
        &TableCellNode::new(TextNode::new("B")),
    );
    expect_that!(shown(&cell1), eq(r#"TableCellNode(TextNode("A"))"#));

    let row1 = TableRowNode::new(vec![cell1.clone()]).header(true);
    check_equality(
        &row1,
        &TableRowNode::new(vec![cell1.clone()]).header(true),
        &TableRowNode::new(vec![cell1]).header(false),
    );
    expect_that!(
        shown(&row1),
        contains_substring("TableRowNode(isHeader: true")
    );

    let table1 = TableNode::new(vec![row1.clone()], vec![TableAlignment::Center]);
    check_equality(
        &table1,
        &TableNode::new(vec![row1.clone()], vec![TableAlignment::Center]),
        &TableNode::new(vec![row1], vec![TableAlignment::Left]),
    );
    expect_that!(shown(&table1), contains_substring("TableNode"));
}

#[gtest]
fn block_html_block() {
    let h1 = HtmlBlockNode::new("<div>test</div>");
    check_equality(
        &h1,
        &HtmlBlockNode::new("<div>test</div>"),
        &HtmlBlockNode::new("<p>test</p>"),
    );
    expect_that!(shown(&h1), eq("HtmlBlockNode(<div>test</div>)"));
}

#[gtest]
fn block_link_reference_definition() {
    let definition =
        |label, title| LinkReferenceDefinitionNode::new(label, "https://example.com").title(title);
    let l1 = definition("ref", "Example");
    check_equality(
        &l1,
        &definition("ref", "Example"),
        &definition("ref", "Other"),
    );
    expect_that!(l1, not(eq(&definition("other", "Example"))));
    expect_that!(
        shown(&l1),
        eq("LinkReferenceDefinitionNode(label: ref, url: https://example.com, title: Example)")
    );
}

#[gtest]
fn inline_text_emphasis_strong() {
    let t1 = TextNode::new("hello");
    check_equality(&t1, &TextNode::new("hello"), &TextNode::new("world"));
    expect_that!(shown(&t1), eq(r#"TextNode("hello")"#));

    let e1 = EmphasisNode::new(t1.clone());
    check_equality(
        &e1,
        &EmphasisNode::new(TextNode::new("hello")),
        &EmphasisNode::new(TextNode::new("world")),
    );
    expect_that!(shown(&e1), eq(r#"EmphasisNode(TextNode("hello"))"#));

    let s1 = StrongNode::new(t1);
    check_equality(
        &s1,
        &StrongNode::new(TextNode::new("hello")),
        &StrongNode::new(TextNode::new("world")),
    );
    expect_that!(shown(&s1), eq(r#"StrongNode(TextNode("hello"))"#));
}

#[gtest]
fn inline_strikethrough() {
    let s1 = StrikethroughNode::new(TextNode::new("del"));
    check_equality(
        &s1,
        &StrikethroughNode::new(TextNode::new("del")),
        &StrikethroughNode::new(TextNode::new("other")),
    );
    expect_that!(shown(&s1), eq(r#"StrikethroughNode(TextNode("del"))"#));
}

#[gtest]
fn inline_code_span() {
    let c1 = CodeSpanNode::new("x = 1");
    check_equality(
        &c1,
        &CodeSpanNode::new("x = 1"),
        &CodeSpanNode::new("y = 2"),
    );
    expect_that!(shown(&c1), eq(r#"CodeSpanNode("x = 1")"#));
}

#[gtest]
fn inline_link_and_image() {
    let link = |url| LinkNode::new(TextNode::new("click"), url).title("Dart");
    let link1 = link("https://dart.dev");
    check_equality(&link1, &link("https://dart.dev"), &link("https://pub.dev"));
    expect_that!(
        shown(&link1),
        eq(r#"LinkNode(text: TextNode("click"), url: https://dart.dev, title: Dart)"#)
    );

    let image = |url| ImageNode::new(TextNode::new("logo"), url).title("Logo");
    let image1 = image("logo.png");
    check_equality(&image1, &image("logo.png"), &image("icon.png"));
    expect_that!(
        shown(&image1),
        eq(r#"ImageNode(alt: TextNode("logo"), url: logo.png, title: Logo)"#)
    );
}

#[gtest]
fn inline_autolink() {
    let a1 = AutolinkNode::new("https://dart.dev");
    check_equality(
        &a1,
        &AutolinkNode::new("https://dart.dev").email(false),
        &AutolinkNode::new("support@dart.dev").email(true),
    );
    expect_that!(
        shown(&a1),
        eq("AutolinkNode(url: https://dart.dev, isEmail: false)")
    );
}

#[gtest]
fn inline_line_break() {
    let lb1 = LineBreakNode::new().hard(true);
    check_equality(
        &lb1,
        &LineBreakNode::new().hard(true),
        &LineBreakNode::new().hard(false),
    );
    expect_that!(shown(&lb1), eq("LineBreakNode(isHard: true)"));
}

#[gtest]
fn inline_composite() {
    let ci1 = CompositeInlineNode::new(vec![text("a"), text("b")]);
    check_equality(
        &ci1,
        &CompositeInlineNode::new(vec![text("a"), text("b")]),
        &CompositeInlineNode::new(vec![text("c")]),
    );
    expect_that!(shown(&ci1), contains_substring("CompositeInlineNode"));
}

#[gtest]
fn inline_raw_html() {
    let r1 = RawHtmlInlineNode::new("<span>hello</span>");
    check_equality(
        &r1,
        &RawHtmlInlineNode::new("<span>hello</span>"),
        &RawHtmlInlineNode::new("<b>hello</b>"),
    );
    expect_that!(shown(&r1), eq(r#"RawHtmlInlineNode("<span>hello</span>")"#));
}

#[gtest]
fn node_offset_tracking() {
    let node = TextNode::new("hello").at(5, 10);
    expect_that!(node.start(), some(eq(5)));
    expect_that!(node.stop(), some(eq(10)));
    // Not in dart's test: spans take no part in equality.
    expect_that!(node, eq(&TextNode::new("hello")));
}

/// Dart's `FullTrackingVisitor`.
struct FullTrackingVisitor;

impl MarkdownVisitor<String> for FullTrackingVisitor {
    fn visit_document(&mut self, node: &DocumentNode) -> String {
        format!("document:{}", node.blocks.len())
    }
    fn visit_heading(&mut self, node: &HeadingNode) -> String {
        format!("heading:{}", node.level)
    }
    fn visit_paragraph(&mut self, _: &ParagraphNode) -> String {
        "paragraph".to_string()
    }
    fn visit_blockquote(&mut self, node: &BlockquoteNode) -> String {
        format!("blockquote:{}", node.children.len())
    }
    fn visit_fenced_code_block(&mut self, node: &FencedCodeBlockNode) -> String {
        format!(
            "fenced:{}:{}",
            node.info.as_deref().unwrap_or("null"),
            node.code
        )
    }
    fn visit_indented_code_block(&mut self, node: &IndentedCodeBlockNode) -> String {
        format!("indented:{}", node.code)
    }
    fn visit_thematic_break(&mut self, _: &ThematicBreakNode) -> String {
        "thematic_break".to_string()
    }
    fn visit_bullet_list(&mut self, node: &BulletListNode) -> String {
        format!("bullet_list:{}", node.items.len())
    }
    fn visit_ordered_list(&mut self, node: &OrderedListNode) -> String {
        format!("ordered_list:{}", node.start_number)
    }
    fn visit_list_item(&mut self, node: &ListItemNode) -> String {
        let shown = |value: Option<bool>| value.map_or("null".to_string(), |v| v.to_string());
        format!(
            "list_item:{}:{}",
            shown(node.is_task),
            shown(node.is_checked)
        )
    }
    fn visit_table(&mut self, node: &TableNode) -> String {
        format!("table:{}", node.rows.len())
    }
    fn visit_table_row(&mut self, node: &TableRowNode) -> String {
        format!("table_row:{}:{}", node.cells.len(), node.is_header)
    }
    fn visit_table_cell(&mut self, _: &TableCellNode) -> String {
        "table_cell".to_string()
    }
    fn visit_html_block(&mut self, node: &HtmlBlockNode) -> String {
        format!("html_block:{}", node.raw_html)
    }
    fn visit_link_reference_definition(&mut self, node: &LinkReferenceDefinitionNode) -> String {
        format!("link_ref:{}:{}", node.label, node.url)
    }
    fn visit_text(&mut self, node: &TextNode) -> String {
        format!("text:{}", node.text)
    }
    fn visit_emphasis(&mut self, _: &EmphasisNode) -> String {
        "emphasis".to_string()
    }
    fn visit_strong(&mut self, _: &StrongNode) -> String {
        "strong".to_string()
    }
    fn visit_strikethrough(&mut self, _: &StrikethroughNode) -> String {
        "strikethrough".to_string()
    }
    fn visit_code_span(&mut self, node: &CodeSpanNode) -> String {
        format!("code_span:{}", node.code)
    }
    fn visit_link(&mut self, node: &LinkNode) -> String {
        format!("link:{}", node.url)
    }
    fn visit_image(&mut self, node: &ImageNode) -> String {
        format!("image:{}", node.url)
    }
    fn visit_autolink(&mut self, node: &AutolinkNode) -> String {
        format!("autolink:{}:{}", node.url, node.is_email)
    }
    fn visit_line_break(&mut self, node: &LineBreakNode) -> String {
        format!("line_break:{}", node.is_hard)
    }
    fn visit_composite_inline(&mut self, node: &CompositeInlineNode) -> String {
        format!("composite_inline:{}", node.children.len())
    }
    fn visit_raw_html_inline(&mut self, node: &RawHtmlInlineNode) -> String {
        format!("raw_html:{}", node.raw_html)
    }
}

#[gtest]
fn visitor_dispatches_block_nodes() {
    let v = &mut FullTrackingVisitor;
    expect_that!(DocumentNode::new(vec![]).accept(v), eq("document:0"));
    expect_that!(
        HeadingNode::new(3, TextNode::new("H")).accept(v),
        eq("heading:3")
    );
    expect_that!(
        ParagraphNode::new(TextNode::new("P")).accept(v),
        eq("paragraph")
    );
    expect_that!(BlockquoteNode::new(vec![]).accept(v), eq("blockquote:0"));
    expect_that!(
        FencedCodeBlockNode::new("c").info("i").accept(v),
        eq("fenced:i:c")
    );
    expect_that!(IndentedCodeBlockNode::new("c").accept(v), eq("indented:c"));
    expect_that!(ThematicBreakNode::new().accept(v), eq("thematic_break"));
    expect_that!(BulletListNode::new(vec![]).accept(v), eq("bullet_list:0"));
    expect_that!(
        OrderedListNode::new(vec![]).start_number(5).accept(v),
        eq("ordered_list:5")
    );
    expect_that!(
        ListItemNode::new(vec![])
            .task(true)
            .checked(false)
            .accept(v),
        eq("list_item:true:false")
    );
    expect_that!(TableNode::new(vec![], vec![]).accept(v), eq("table:0"));
    expect_that!(
        TableRowNode::new(vec![]).header(true).accept(v),
        eq("table_row:0:true")
    );
    expect_that!(
        TableCellNode::new(TextNode::new("")).accept(v),
        eq("table_cell")
    );
    expect_that!(HtmlBlockNode::new("<hr>").accept(v), eq("html_block:<hr>"));
    expect_that!(
        LinkReferenceDefinitionNode::new("lbl", "url").accept(v),
        eq("link_ref:lbl:url")
    );
}

#[gtest]
fn visitor_dispatches_inline_nodes() {
    let v = &mut FullTrackingVisitor;
    expect_that!(TextNode::new("t").accept(v), eq("text:t"));
    expect_that!(
        EmphasisNode::new(TextNode::new("e")).accept(v),
        eq("emphasis")
    );
    expect_that!(StrongNode::new(TextNode::new("s")).accept(v), eq("strong"));
    expect_that!(
        StrikethroughNode::new(TextNode::new("d")).accept(v),
        eq("strikethrough")
    );
    expect_that!(CodeSpanNode::new("x").accept(v), eq("code_span:x"));
    expect_that!(
        LinkNode::new(TextNode::new("t"), "u").accept(v),
        eq("link:u")
    );
    expect_that!(
        ImageNode::new(TextNode::new("a"), "src").accept(v),
        eq("image:src")
    );
    expect_that!(
        AutolinkNode::new("u").email(true).accept(v),
        eq("autolink:u:true")
    );
    expect_that!(LineBreakNode::new().accept(v), eq("line_break:false"));
    expect_that!(
        CompositeInlineNode::new(vec![]).accept(v),
        eq("composite_inline:0")
    );
    expect_that!(RawHtmlInlineNode::new("<i>").accept(v), eq("raw_html:<i>"));
    // Not in dart's test: the enums pass the visitor on to their node.
    expect_that!(text("t").accept(v), eq("text:t"));
    expect_that!(paragraph("P").accept(v), eq("paragraph"));
}
