//! Dart's `ast.dart`: one struct per node, as dart has one class per node, with `BlockNode` and
//! `InlineNode` enums standing in for dart's sealed base classes.

use std::fmt::{self, Display, Formatter};
use std::hash::{Hash, Hasher};

/// Where a node is in the source, if the parser recorded it: dart's `start` and `stop`, counted
/// in chars, where dart counts UTF-16 code units. It takes no part in equality or hashing, as in
/// dart, so a parsed tree equals one built by hand.
#[derive(Clone, Copy, Debug, Default)]
pub struct Span {
    pub start: Option<usize>,
    pub stop: Option<usize>,
}

impl Span {
    pub fn new(start: usize, stop: usize) -> Span {
        Span {
            start: Some(start),
            stop: Some(stop),
        }
    }
}

impl PartialEq for Span {
    fn eq(&self, _: &Span) -> bool {
        true
    }
}

impl Eq for Span {}

impl Hash for Span {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// What every node has: dart's `MarkdownNode`.
pub trait MarkdownNode {
    fn span(&self) -> Span;

    /// Calls the `visitor` method for this node's type.
    fn accept<R>(&self, visitor: &mut dyn MarkdownVisitor<R>) -> R;

    fn start(&self) -> Option<usize> {
        self.span().start
    }

    fn stop(&self) -> Option<usize> {
        self.span().stop
    }
}

/// Dart's `MarkdownVisitor`. Its methods take `&mut self`, so a visitor can collect as it goes, as
/// the highlighter does.
pub trait MarkdownVisitor<R> {
    fn visit_document(&mut self, node: &DocumentNode) -> R;
    fn visit_heading(&mut self, node: &HeadingNode) -> R;
    fn visit_paragraph(&mut self, node: &ParagraphNode) -> R;
    fn visit_blockquote(&mut self, node: &BlockquoteNode) -> R;
    fn visit_fenced_code_block(&mut self, node: &FencedCodeBlockNode) -> R;
    fn visit_indented_code_block(&mut self, node: &IndentedCodeBlockNode) -> R;
    fn visit_thematic_break(&mut self, node: &ThematicBreakNode) -> R;
    fn visit_bullet_list(&mut self, node: &BulletListNode) -> R;
    fn visit_ordered_list(&mut self, node: &OrderedListNode) -> R;
    fn visit_list_item(&mut self, node: &ListItemNode) -> R;
    fn visit_table(&mut self, node: &TableNode) -> R;
    fn visit_table_row(&mut self, node: &TableRowNode) -> R;
    fn visit_table_cell(&mut self, node: &TableCellNode) -> R;
    fn visit_html_block(&mut self, node: &HtmlBlockNode) -> R;
    fn visit_link_reference_definition(&mut self, node: &LinkReferenceDefinitionNode) -> R;
    fn visit_text(&mut self, node: &TextNode) -> R;
    fn visit_emphasis(&mut self, node: &EmphasisNode) -> R;
    fn visit_strong(&mut self, node: &StrongNode) -> R;
    fn visit_strikethrough(&mut self, node: &StrikethroughNode) -> R;
    fn visit_code_span(&mut self, node: &CodeSpanNode) -> R;
    fn visit_link(&mut self, node: &LinkNode) -> R;
    fn visit_image(&mut self, node: &ImageNode) -> R;
    fn visit_autolink(&mut self, node: &AutolinkNode) -> R;
    fn visit_line_break(&mut self, node: &LineBreakNode) -> R;
    fn visit_composite_inline(&mut self, node: &CompositeInlineNode) -> R;
    fn visit_raw_html_inline(&mut self, node: &RawHtmlInlineNode) -> R;
}

/// Implements `MarkdownNode` for each struct, and `at` to set its span.
macro_rules! nodes {
    ($($node:ident => $visit:ident),* $(,)?) => {
        $(
            impl MarkdownNode for $node {
                fn span(&self) -> Span {
                    self.span
                }

                fn accept<R>(&self, visitor: &mut dyn MarkdownVisitor<R>) -> R {
                    visitor.$visit(self)
                }
            }

            impl $node {
                /// This node, recorded as running from `start` to `stop` in the source.
                #[allow(dead_code, reason = "dart's nodes all take a start and stop")]
                pub fn at(mut self, start: usize, stop: usize) -> Self {
                    self.span = Span::new(start, stop);
                    self
                }
            }
        )*
    };
}

nodes!(
    DocumentNode => visit_document,
    HeadingNode => visit_heading,
    ParagraphNode => visit_paragraph,
    BlockquoteNode => visit_blockquote,
    FencedCodeBlockNode => visit_fenced_code_block,
    IndentedCodeBlockNode => visit_indented_code_block,
    ThematicBreakNode => visit_thematic_break,
    BulletListNode => visit_bullet_list,
    OrderedListNode => visit_ordered_list,
    ListItemNode => visit_list_item,
    TableNode => visit_table,
    TableRowNode => visit_table_row,
    TableCellNode => visit_table_cell,
    HtmlBlockNode => visit_html_block,
    LinkReferenceDefinitionNode => visit_link_reference_definition,
    TextNode => visit_text,
    EmphasisNode => visit_emphasis,
    StrongNode => visit_strong,
    StrikethroughNode => visit_strikethrough,
    CodeSpanNode => visit_code_span,
    LinkNode => visit_link,
    ImageNode => visit_image,
    AutolinkNode => visit_autolink,
    LineBreakNode => visit_line_break,
    CompositeInlineNode => visit_composite_inline,
    RawHtmlInlineNode => visit_raw_html_inline,
);

/// Declares an enum over some of the node structs, with `From` for each and `MarkdownNode`
/// passed through to the variant.
macro_rules! node_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident($node:ident)),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant($node)),*
        }

        $(
            impl From<$node> for $name {
                fn from(node: $node) -> $name {
                    $name::$variant(node)
                }
            }
        )*

        impl MarkdownNode for $name {
            fn span(&self) -> Span {
                match self {
                    $($name::$variant(node) => node.span()),*
                }
            }

            fn accept<R>(&self, visitor: &mut dyn MarkdownVisitor<R>) -> R {
                match self {
                    $($name::$variant(node) => node.accept(visitor)),*
                }
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                match self {
                    $($name::$variant(node) => Display::fmt(node, f)),*
                }
            }
        }
    };
}

node_enum!(
    /// Dart's `BlockNode`.
    BlockNode {
        Heading(HeadingNode),
        Paragraph(ParagraphNode),
        Blockquote(BlockquoteNode),
        FencedCodeBlock(FencedCodeBlockNode),
        IndentedCodeBlock(IndentedCodeBlockNode),
        ThematicBreak(ThematicBreakNode),
        BulletList(BulletListNode),
        OrderedList(OrderedListNode),
        ListItem(ListItemNode),
        Table(TableNode),
        TableRow(TableRowNode),
        TableCell(TableCellNode),
        HtmlBlock(HtmlBlockNode),
        LinkReferenceDefinition(LinkReferenceDefinitionNode),
    }
);

node_enum!(
    /// Dart's `InlineNode`.
    InlineNode {
        Text(TextNode),
        Emphasis(EmphasisNode),
        Strong(StrongNode),
        Strikethrough(StrikethroughNode),
        CodeSpan(CodeSpanNode),
        Link(LinkNode),
        Image(ImageNode),
        Autolink(AutolinkNode),
        LineBreak(LineBreakNode),
        CompositeInline(CompositeInlineNode),
        RawHtmlInline(RawHtmlInlineNode),
    }
);

/// Dart's `toString` of a list: `[a, b]`.
fn list<T: Display>(items: &[T]) -> String {
    let items: Vec<String> = items.iter().map(ToString::to_string).collect();
    format!("[{}]", items.join(", "))
}

/// Dart's string interpolation of a nullable value: `null` when absent.
fn nullable<T: Display>(value: &Option<T>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "null".to_string(),
    }
}

/// The root node, with the document's top-level `blocks`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DocumentNode {
    pub blocks: Vec<BlockNode>,
    pub span: Span,
}

impl DocumentNode {
    pub fn new(blocks: Vec<BlockNode>) -> DocumentNode {
        DocumentNode {
            blocks,
            span: Span::default(),
        }
    }
}

impl Display for DocumentNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "DocumentNode({})", list(&self.blocks))
    }
}

/// An ATX heading with a `level` from 1 to 6.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HeadingNode {
    pub level: usize,
    pub content: InlineNode,
    pub span: Span,
}

impl HeadingNode {
    pub fn new(level: usize, content: impl Into<InlineNode>) -> HeadingNode {
        HeadingNode {
            level,
            content: content.into(),
            span: Span::default(),
        }
    }
}

impl Display for HeadingNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "HeadingNode(level: {}, content: {})",
            self.level, self.content
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ParagraphNode {
    pub content: InlineNode,
    pub span: Span,
}

impl ParagraphNode {
    pub fn new(content: impl Into<InlineNode>) -> ParagraphNode {
        ParagraphNode {
            content: content.into(),
            span: Span::default(),
        }
    }
}

impl Display for ParagraphNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "ParagraphNode({})", self.content)
    }
}

/// A blockquote (`>`), with the blocks inside it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockquoteNode {
    pub children: Vec<BlockNode>,
    pub span: Span,
}

impl BlockquoteNode {
    pub fn new(children: Vec<BlockNode>) -> BlockquoteNode {
        BlockquoteNode {
            children,
            span: Span::default(),
        }
    }
}

impl Display for BlockquoteNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "BlockquoteNode({})", list(&self.children))
    }
}

/// A code block between fences (```` ``` ```` or `~~~`), with an optional language `info`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FencedCodeBlockNode {
    pub code: String,
    pub info: Option<String>,
    pub span: Span,
}

impl FencedCodeBlockNode {
    pub fn new(code: &str) -> FencedCodeBlockNode {
        FencedCodeBlockNode {
            code: code.to_string(),
            info: None,
            span: Span::default(),
        }
    }

    pub fn info(self, info: &str) -> FencedCodeBlockNode {
        FencedCodeBlockNode {
            info: Some(info.to_string()),
            ..self
        }
    }
}

impl Display for FencedCodeBlockNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FencedCodeBlockNode(info: {}, code: {})",
            nullable(&self.info),
            self.code
        )
    }
}

/// A code block indented by 4 spaces or a tab.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IndentedCodeBlockNode {
    pub code: String,
    pub span: Span,
}

impl IndentedCodeBlockNode {
    pub fn new(code: &str) -> IndentedCodeBlockNode {
        IndentedCodeBlockNode {
            code: code.to_string(),
            span: Span::default(),
        }
    }
}

impl Display for IndentedCodeBlockNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "IndentedCodeBlockNode({})", self.code)
    }
}

/// A horizontal rule (`---`, `***`, `___`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ThematicBreakNode {
    pub span: Span,
}

impl ThematicBreakNode {
    pub fn new() -> ThematicBreakNode {
        ThematicBreakNode::default()
    }
}

impl Display for ThematicBreakNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "ThematicBreakNode()")
    }
}

/// A list with `-`, `*` or `+` markers. A tight list renders its paragraphs without `<p>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BulletListNode {
    pub items: Vec<ListItemNode>,
    pub is_tight: bool,
    pub span: Span,
}

impl BulletListNode {
    pub fn new(items: Vec<ListItemNode>) -> BulletListNode {
        BulletListNode {
            items,
            is_tight: true,
            span: Span::default(),
        }
    }

    pub fn tight(self, is_tight: bool) -> BulletListNode {
        BulletListNode { is_tight, ..self }
    }
}

impl Display for BulletListNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "BulletListNode(isTight: {}, items: {})",
            self.is_tight,
            list(&self.items)
        )
    }
}

/// A list with `1.` markers, numbered from `start_number`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OrderedListNode {
    pub items: Vec<ListItemNode>,
    pub start_number: usize,
    pub is_tight: bool,
    pub span: Span,
}

impl OrderedListNode {
    pub fn new(items: Vec<ListItemNode>) -> OrderedListNode {
        OrderedListNode {
            items,
            start_number: 1,
            is_tight: true,
            span: Span::default(),
        }
    }

    pub fn start_number(self, start_number: usize) -> OrderedListNode {
        OrderedListNode {
            start_number,
            ..self
        }
    }

    pub fn tight(self, is_tight: bool) -> OrderedListNode {
        OrderedListNode { is_tight, ..self }
    }
}

impl Display for OrderedListNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "OrderedListNode(start: {}, isTight: {}, items: {})",
            self.start_number,
            self.is_tight,
            list(&self.items)
        )
    }
}

/// An item of a list. `is_task` and `is_checked` are dart's nullable `bool?`s: the parser sets
/// `is_task` on every item, and `is_checked` only on a task.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListItemNode {
    pub children: Vec<BlockNode>,
    pub is_task: Option<bool>,
    pub is_checked: Option<bool>,
    pub span: Span,
}

impl ListItemNode {
    pub fn new(children: Vec<BlockNode>) -> ListItemNode {
        ListItemNode {
            children,
            is_task: None,
            is_checked: None,
            span: Span::default(),
        }
    }

    pub fn task(self, is_task: bool) -> ListItemNode {
        ListItemNode {
            is_task: Some(is_task),
            ..self
        }
    }

    pub fn checked(self, is_checked: bool) -> ListItemNode {
        ListItemNode {
            is_checked: Some(is_checked),
            ..self
        }
    }
}

impl Display for ListItemNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ListItemNode(task: {}, checked: {}, children: {})",
            nullable(&self.is_task),
            nullable(&self.is_checked),
            list(&self.children)
        )
    }
}

/// How a table column is aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableAlignment {
    None,
    Left,
    Center,
    Right,
}

impl Display for TableAlignment {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let name = match self {
            TableAlignment::None => "none",
            TableAlignment::Left => "left",
            TableAlignment::Center => "center",
            TableAlignment::Right => "right",
        };
        write!(f, "TableAlignment.{name}")
    }
}

/// A GFM table, whose first row is the header.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableNode {
    pub rows: Vec<TableRowNode>,
    pub alignments: Vec<TableAlignment>,
    pub span: Span,
}

impl TableNode {
    pub fn new(rows: Vec<TableRowNode>, alignments: Vec<TableAlignment>) -> TableNode {
        TableNode {
            rows,
            alignments,
            span: Span::default(),
        }
    }
}

impl Display for TableNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "TableNode(rows: {}, alignments: {})",
            list(&self.rows),
            list(&self.alignments)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableRowNode {
    pub cells: Vec<TableCellNode>,
    pub is_header: bool,
    pub span: Span,
}

impl TableRowNode {
    pub fn new(cells: Vec<TableCellNode>) -> TableRowNode {
        TableRowNode {
            cells,
            is_header: false,
            span: Span::default(),
        }
    }

    pub fn header(self, is_header: bool) -> TableRowNode {
        TableRowNode { is_header, ..self }
    }
}

impl Display for TableRowNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "TableRowNode(isHeader: {}, cells: {})",
            self.is_header,
            list(&self.cells)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableCellNode {
    pub content: InlineNode,
    pub span: Span,
}

impl TableCellNode {
    pub fn new(content: impl Into<InlineNode>) -> TableCellNode {
        TableCellNode {
            content: content.into(),
            span: Span::default(),
        }
    }
}

impl Display for TableCellNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "TableCellNode({})", self.content)
    }
}

/// Raw block-level HTML. The grammar never makes one; dart has it for hand-built trees.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HtmlBlockNode {
    pub raw_html: String,
    pub span: Span,
}

impl HtmlBlockNode {
    pub fn new(raw_html: &str) -> HtmlBlockNode {
        HtmlBlockNode {
            raw_html: raw_html.to_string(),
            span: Span::default(),
        }
    }
}

impl Display for HtmlBlockNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "HtmlBlockNode({})", self.raw_html)
    }
}

/// `[label]: url "title"`, with the label lowercased.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LinkReferenceDefinitionNode {
    pub label: String,
    pub url: String,
    pub title: Option<String>,
    pub span: Span,
}

impl LinkReferenceDefinitionNode {
    pub fn new(label: &str, url: &str) -> LinkReferenceDefinitionNode {
        LinkReferenceDefinitionNode {
            label: label.to_string(),
            url: url.to_string(),
            title: None,
            span: Span::default(),
        }
    }

    pub fn title(self, title: &str) -> LinkReferenceDefinitionNode {
        LinkReferenceDefinitionNode {
            title: Some(title.to_string()),
            ..self
        }
    }
}

impl Display for LinkReferenceDefinitionNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "LinkReferenceDefinitionNode(label: {}, url: {}, title: {})",
            self.label,
            self.url,
            nullable(&self.title)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextNode {
    pub text: String,
    pub span: Span,
}

impl TextNode {
    pub fn new(text: &str) -> TextNode {
        TextNode {
            text: text.to_string(),
            span: Span::default(),
        }
    }
}

impl Display for TextNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "TextNode(\"{}\")", self.text)
    }
}

/// Declares an inline node that wraps one child: emphasis, strong and strikethrough.
macro_rules! wrapper_node {
    ($(#[$meta:meta])* $node:ident) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $node {
            pub child: Box<InlineNode>,
            pub span: Span,
        }

        impl $node {
            pub fn new(child: impl Into<InlineNode>) -> $node {
                $node {
                    child: Box::new(child.into()),
                    span: Span::default(),
                }
            }
        }

        impl Display for $node {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($node), self.child)
            }
        }
    };
}

wrapper_node!(
    /// `*text*` or `_text_`.
    EmphasisNode
);
wrapper_node!(
    /// `**text**` or `__text__`.
    StrongNode
);
wrapper_node!(
    /// GFM's `~~text~~`.
    StrikethroughNode
);

/// `` `code` ``.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CodeSpanNode {
    pub code: String,
    pub span: Span,
}

impl CodeSpanNode {
    pub fn new(code: &str) -> CodeSpanNode {
        CodeSpanNode {
            code: code.to_string(),
            span: Span::default(),
        }
    }
}

impl Display for CodeSpanNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "CodeSpanNode(\"{}\")", self.code)
    }
}

/// `[text](url "title")`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LinkNode {
    pub text: Box<InlineNode>,
    pub url: String,
    pub title: Option<String>,
    pub span: Span,
}

impl LinkNode {
    pub fn new(text: impl Into<InlineNode>, url: &str) -> LinkNode {
        LinkNode {
            text: Box::new(text.into()),
            url: url.to_string(),
            title: None,
            span: Span::default(),
        }
    }

    pub fn title(self, title: &str) -> LinkNode {
        LinkNode {
            title: Some(title.to_string()),
            ..self
        }
    }
}

impl Display for LinkNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "LinkNode(text: {}, url: {}, title: {})",
            self.text,
            self.url,
            nullable(&self.title)
        )
    }
}

/// `![alt](url "title")`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageNode {
    pub alt: Box<InlineNode>,
    pub url: String,
    pub title: Option<String>,
    pub span: Span,
}

impl ImageNode {
    pub fn new(alt: impl Into<InlineNode>, url: &str) -> ImageNode {
        ImageNode {
            alt: Box::new(alt.into()),
            url: url.to_string(),
            title: None,
            span: Span::default(),
        }
    }

    pub fn title(self, title: &str) -> ImageNode {
        ImageNode {
            title: Some(title.to_string()),
            ..self
        }
    }
}

impl Display for ImageNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ImageNode(alt: {}, url: {}, title: {})",
            self.alt,
            self.url,
            nullable(&self.title)
        )
    }
}

/// `<https://example.com>` or `<user@example.com>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AutolinkNode {
    pub url: String,
    pub is_email: bool,
    pub span: Span,
}

impl AutolinkNode {
    pub fn new(url: &str) -> AutolinkNode {
        AutolinkNode {
            url: url.to_string(),
            is_email: false,
            span: Span::default(),
        }
    }

    pub fn email(self, is_email: bool) -> AutolinkNode {
        AutolinkNode { is_email, ..self }
    }
}

impl Display for AutolinkNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "AutolinkNode(url: {}, isEmail: {})",
            self.url, self.is_email
        )
    }
}

/// A hard break (two trailing spaces or a backslash, `<br />`) or a soft one (a newline).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct LineBreakNode {
    pub is_hard: bool,
    pub span: Span,
}

impl LineBreakNode {
    pub fn new() -> LineBreakNode {
        LineBreakNode::default()
    }

    pub fn hard(self, is_hard: bool) -> LineBreakNode {
        LineBreakNode { is_hard, ..self }
    }
}

impl Display for LineBreakNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "LineBreakNode(isHard: {})", self.is_hard)
    }
}

/// A run of inline nodes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompositeInlineNode {
    pub children: Vec<InlineNode>,
    pub span: Span,
}

impl CompositeInlineNode {
    pub fn new(children: Vec<InlineNode>) -> CompositeInlineNode {
        CompositeInlineNode {
            children,
            span: Span::default(),
        }
    }
}

impl Display for CompositeInlineNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "CompositeInlineNode({})", list(&self.children))
    }
}

/// An inline HTML tag, such as `<span>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RawHtmlInlineNode {
    pub raw_html: String,
    pub span: Span,
}

impl RawHtmlInlineNode {
    pub fn new(raw_html: &str) -> RawHtmlInlineNode {
        RawHtmlInlineNode {
            raw_html: raw_html.to_string(),
            span: Span::default(),
        }
    }
}

impl Display for RawHtmlInlineNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "RawHtmlInlineNode(\"{}\")", self.raw_html)
    }
}
