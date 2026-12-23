//! Dart's `html_renderer.dart`.

use super::ast::*;
use super::parser::parse_markdown;

/// Parses `input` and renders it as HTML: dart's `markdownToHtml`.
pub fn markdown_to_html(input: &str) -> String {
    parse_markdown(input).accept(&mut MarkdownHtmlRenderer)
}

/// Renders a tree as HTML.
pub struct MarkdownHtmlRenderer;

impl MarkdownHtmlRenderer {
    /// Escapes `&`, `<`, `>` and `"`.
    pub fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    /// The text of `node` without its formatting, as for an image's `alt`.
    pub fn plain_text(node: &InlineNode) -> String {
        match node {
            InlineNode::Text(node) => node.text.clone(),
            InlineNode::CodeSpan(node) => node.code.clone(),
            InlineNode::Emphasis(node) => Self::plain_text(&node.child),
            InlineNode::Strong(node) => Self::plain_text(&node.child),
            InlineNode::Strikethrough(node) => Self::plain_text(&node.child),
            InlineNode::Link(node) => Self::plain_text(&node.text),
            InlineNode::Image(node) => Self::plain_text(&node.alt),
            InlineNode::Autolink(node) => node.url.clone(),
            InlineNode::LineBreak(_) => " ".to_string(),
            InlineNode::CompositeInline(node) => {
                node.children.iter().map(Self::plain_text).collect()
            }
            InlineNode::RawHtmlInline(_) => String::new(),
        }
    }

    /// Each block rendered, leaving out the empty ones, one per line.
    fn blocks(&mut self, blocks: &[BlockNode]) -> String {
        let rendered: Vec<String> = blocks
            .iter()
            .map(|block| block.accept(self))
            .filter(|html| !html.is_empty())
            .collect();
        rendered.join("\n")
    }

    fn list_item(&mut self, item: &ListItemNode, is_tight: bool) -> String {
        let prefix = match (item.is_task, item.is_checked) {
            (Some(true), Some(true)) => r#"<input type="checkbox" checked="" disabled="" /> "#,
            (Some(true), _) => r#"<input type="checkbox" disabled="" /> "#,
            _ => "",
        };
        if item.children.is_empty() {
            return format!("<li>{prefix}</li>");
        }
        if is_tight {
            // A tight list's paragraphs have no <p>.
            let mut html = format!("<li>{prefix}");
            for child in &item.children {
                match child {
                    BlockNode::Paragraph(paragraph) => {
                        html.push_str(&paragraph.content.accept(self))
                    }
                    child => html.push_str(&child.accept(self)),
                }
            }
            html.push_str("</li>");
            return html;
        }
        let inner: Vec<String> = item
            .children
            .iter()
            .map(|child| child.accept(self))
            .collect();
        format!("<li>{prefix}{}</li>", inner.join("\n"))
    }

    fn list_items(&mut self, items: &[ListItemNode], is_tight: bool) -> String {
        let items: Vec<String> = items
            .iter()
            .map(|item| self.list_item(item, is_tight))
            .collect();
        items.join("\n")
    }

    fn align_attribute(alignment: TableAlignment) -> &'static str {
        match alignment {
            TableAlignment::Left => r#" align="left""#,
            TableAlignment::Center => r#" align="center""#,
            TableAlignment::Right => r#" align="right""#,
            TableAlignment::None => "",
        }
    }

    fn title_attribute(title: &Option<String>) -> String {
        match title {
            Some(title) => format!(r#" title="{}""#, Self::escape(title)),
            None => String::new(),
        }
    }
}

impl MarkdownVisitor<String> for MarkdownHtmlRenderer {
    fn visit_document(&mut self, node: &DocumentNode) -> String {
        self.blocks(&node.blocks)
    }

    fn visit_heading(&mut self, node: &HeadingNode) -> String {
        let body = node.content.accept(self);
        format!("<h{0}>{body}</h{0}>", node.level)
    }

    fn visit_paragraph(&mut self, node: &ParagraphNode) -> String {
        format!("<p>{}</p>", node.content.accept(self))
    }

    fn visit_blockquote(&mut self, node: &BlockquoteNode) -> String {
        format!(
            "<blockquote>\n{}\n</blockquote>",
            self.blocks(&node.children)
        )
    }

    fn visit_fenced_code_block(&mut self, node: &FencedCodeBlockNode) -> String {
        let code = Self::escape(&node.code);
        // The language is the info string's first word.
        match node
            .info
            .as_deref()
            .and_then(|info| info.split_whitespace().next())
        {
            Some(language) => format!(
                r#"<pre><code class="language-{}">{code}</code></pre>"#,
                Self::escape(language)
            ),
            None => format!("<pre><code>{code}</code></pre>"),
        }
    }

    fn visit_indented_code_block(&mut self, node: &IndentedCodeBlockNode) -> String {
        format!("<pre><code>{}</code></pre>", Self::escape(&node.code))
    }

    fn visit_thematic_break(&mut self, _: &ThematicBreakNode) -> String {
        "<hr />".to_string()
    }

    fn visit_bullet_list(&mut self, node: &BulletListNode) -> String {
        format!(
            "<ul>\n{}\n</ul>",
            self.list_items(&node.items, node.is_tight)
        )
    }

    fn visit_ordered_list(&mut self, node: &OrderedListNode) -> String {
        let start = if node.start_number != 1 {
            format!(r#" start="{}""#, node.start_number)
        } else {
            String::new()
        };
        let items = self.list_items(&node.items, node.is_tight);
        format!("<ol{start}>\n{items}\n</ol>")
    }

    fn visit_list_item(&mut self, node: &ListItemNode) -> String {
        self.list_item(node, true)
    }

    fn visit_table(&mut self, node: &TableNode) -> String {
        let Some((header, body)) = node.rows.split_first() else {
            return "<table></table>".to_string();
        };
        let alignment = |column: usize| {
            Self::align_attribute(
                node.alignments
                    .get(column)
                    .copied()
                    .unwrap_or(TableAlignment::None),
            )
        };
        let mut html = String::from("<table>\n<thead>\n<tr>\n");
        for (column, cell) in header.cells.iter().enumerate() {
            let content = cell.content.accept(self);
            html.push_str(&format!("  <th{}>{content}</th>\n", alignment(column)));
        }
        html.push_str("</tr>\n</thead>\n");
        if !body.is_empty() {
            html.push_str("<tbody>\n");
            for row in body {
                html.push_str("<tr>\n");
                for (column, cell) in row.cells.iter().enumerate() {
                    let content = cell.content.accept(self);
                    html.push_str(&format!("  <td{}>{content}</td>\n", alignment(column)));
                }
                html.push_str("</tr>\n");
            }
            html.push_str("</tbody>\n");
        }
        html.push_str("</table>");
        html
    }

    fn visit_table_row(&mut self, node: &TableRowNode) -> String {
        let tag = if node.is_header { "th" } else { "td" };
        let cells: String = node
            .cells
            .iter()
            .map(|cell| format!("<{tag}>{}</{tag}>", cell.content.accept(self)))
            .collect();
        format!("<tr>{cells}</tr>")
    }

    fn visit_table_cell(&mut self, node: &TableCellNode) -> String {
        node.content.accept(self)
    }

    fn visit_html_block(&mut self, node: &HtmlBlockNode) -> String {
        node.raw_html.clone()
    }

    fn visit_link_reference_definition(&mut self, _: &LinkReferenceDefinitionNode) -> String {
        String::new()
    }

    fn visit_text(&mut self, node: &TextNode) -> String {
        Self::escape(&node.text)
    }

    fn visit_emphasis(&mut self, node: &EmphasisNode) -> String {
        format!("<em>{}</em>", node.child.accept(self))
    }

    fn visit_strong(&mut self, node: &StrongNode) -> String {
        format!("<strong>{}</strong>", node.child.accept(self))
    }

    fn visit_strikethrough(&mut self, node: &StrikethroughNode) -> String {
        format!("<del>{}</del>", node.child.accept(self))
    }

    fn visit_code_span(&mut self, node: &CodeSpanNode) -> String {
        format!("<code>{}</code>", Self::escape(&node.code))
    }

    fn visit_link(&mut self, node: &LinkNode) -> String {
        let text = node.text.accept(self);
        let href = Self::escape(&node.url);
        let title = Self::title_attribute(&node.title);
        format!(r#"<a href="{href}"{title}>{text}</a>"#)
    }

    fn visit_image(&mut self, node: &ImageNode) -> String {
        let alt = Self::escape(&Self::plain_text(&node.alt));
        let src = Self::escape(&node.url);
        let title = Self::title_attribute(&node.title);
        format!(r#"<img src="{src}" alt="{alt}"{title} />"#)
    }

    fn visit_autolink(&mut self, node: &AutolinkNode) -> String {
        let url = Self::escape(&node.url);
        let href = if node.is_email {
            format!("mailto:{url}")
        } else {
            url.clone()
        };
        format!(r#"<a href="{href}">{url}</a>"#)
    }

    fn visit_line_break(&mut self, node: &LineBreakNode) -> String {
        if node.is_hard { "<br />\n" } else { "\n" }.to_string()
    }

    fn visit_composite_inline(&mut self, node: &CompositeInlineNode) -> String {
        node.children
            .iter()
            .map(|child| child.accept(self))
            .collect()
    }

    fn visit_raw_html_inline(&mut self, node: &RawHtmlInlineNode) -> String {
        node.raw_html.clone()
    }
}
