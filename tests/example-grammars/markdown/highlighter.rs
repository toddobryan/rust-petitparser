//! Dart's `highlighter.dart`: wraps parts of the Markdown source in `<span>`s, found from the spans
//! the parser recorded on the nodes.

use super::ast::*;
use super::parser::parse_markdown;

/// Highlights `input`: dart's `highlightMarkdown`.
pub fn highlight_markdown(input: &str) -> String {
    MarkdownHighlighter.highlight(input)
}

/// A highlighted range of the source, in chars, with its CSS class.
#[derive(Clone, Copy, Debug)]
struct HighlightSpan {
    start: usize,
    stop: usize,
    css_class: &'static str,
}

pub struct MarkdownHighlighter;

impl MarkdownHighlighter {
    /// `source` as HTML, with its parts in `<span class="hl-...">`s.
    pub fn highlight(&self, source: &str) -> String {
        if source.is_empty() {
            return String::new();
        }
        self.highlight_ast(&parse_markdown(source), source)
    }

    /// Highlights `source` with the spans recorded in `node`, which was parsed from it.
    ///
    /// A blockquote's blocks are parsed from its text without the `>`s, so their spans count from
    /// the start of that text, not of `source`. Dart's highlighter has the same mistake.
    pub fn highlight_ast(&self, node: &impl MarkdownNode, source: &str) -> String {
        if source.is_empty() {
            return String::new();
        }
        let mut collector = SpanCollector {
            source: source.chars().collect(),
            spans: vec![],
        };
        node.accept(&mut collector);
        render_spans(&collector.source, collector.spans)
    }
}

fn escape(chars: &[char]) -> String {
    let text: String = chars.iter().collect();
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn span_html(class: &str, chars: &[char]) -> String {
    format!(r#"<span class="{class}">{}</span>"#, escape(chars))
}

/// Dart's `_renderSpans`. Spans are sorted by start, then stop. A span that starts inside an
/// earlier one is drawn inside it if it ends there too, and clamped to start after it otherwise;
/// only one level of nesting is drawn.
fn render_spans(source: &[char], raw_spans: Vec<HighlightSpan>) -> String {
    if raw_spans.is_empty() {
        return escape(source);
    }
    let mut spans: Vec<HighlightSpan> = raw_spans
        .into_iter()
        .filter(|span| span.stop <= source.len() && span.start < span.stop)
        .collect();
    spans.sort_by_key(|span| (span.start, span.stop));

    let mut html = String::new();
    let mut current = 0;
    let mut i = 0;
    while i < spans.len() {
        let span = spans[i];
        i += 1;
        if span.start > current {
            html.push_str(&escape(&source[current..span.start]));
            current = span.start;
        }
        if span.start < current {
            if span.stop > current {
                html.push_str(&span_html(span.css_class, &source[current..span.stop]));
                current = span.stop;
            }
            continue;
        }
        let inner_count = spans[i..]
            .iter()
            .take_while(|inner| inner.stop <= span.stop)
            .count();
        let inner_spans = &spans[i..i + inner_count];
        if inner_spans.is_empty() {
            html.push_str(&span_html(span.css_class, &source[span.start..span.stop]));
        } else {
            html.push_str(&format!(r#"<span class="{}">"#, span.css_class));
            let mut inner_current = span.start;
            for inner in inner_spans {
                if inner.start > inner_current {
                    html.push_str(&escape(&source[inner_current..inner.start]));
                    inner_current = inner.start;
                }
                if inner.start >= inner_current {
                    html.push_str(&span_html(
                        inner.css_class,
                        &source[inner.start..inner.stop],
                    ));
                    inner_current = inner.stop;
                }
            }
            if inner_current < span.stop {
                html.push_str(&escape(&source[inner_current..span.stop]));
            }
            html.push_str("</span>");
            i += inner_count;
        }
        current = span.stop;
    }
    if current < source.len() {
        html.push_str(&escape(&source[current..]));
    }
    html
}

/// Where `needle` first appears in `source` at or after `from`: dart's `indexOf`.
fn index_of(source: &[char], needle: &str, from: usize) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    (from..=source.len().saturating_sub(needle.len())).find(|&i| source[i..].starts_with(&needle))
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Dart's `_SpanCollector`: walks the tree and records spans to highlight.
struct SpanCollector {
    source: Vec<char>,
    spans: Vec<HighlightSpan>,
}

impl SpanCollector {
    fn add(&mut self, start: usize, stop: usize, css_class: &'static str) {
        self.spans.push(HighlightSpan {
            start,
            stop,
            css_class,
        });
    }

    /// The node's span, if it has a non-empty one.
    fn range(node: &impl MarkdownNode) -> Option<(usize, usize)> {
        match node.span() {
            Span {
                start: Some(start),
                stop: Some(stop),
            } if start < stop => Some((start, stop)),
            _ => None,
        }
    }

    fn add_node(&mut self, node: &impl MarkdownNode, css_class: &'static str) {
        if let Some((start, stop)) = Self::range(node) {
            self.add(start, stop, css_class);
        }
    }

    /// Dart's `_visitLinkOrImage`: the brackets and parentheses as punctuation, the label as a
    /// link and the url as a url.
    fn link_or_image(
        &mut self,
        node: &impl MarkdownNode,
        label: &InlineNode,
        url: &str,
        prefix_length: usize,
    ) {
        if let Some((start, stop)) = Self::range(node) {
            let text_start = label.start().unwrap_or(start + prefix_length);
            let text_stop = label.stop().unwrap_or(text_start);
            if text_start > start {
                self.add(start, text_start, "hl-punct");
            }
            self.add(text_start, text_stop, "hl-link");
            if let Some(dest_start) = index_of(&self.source, url, text_stop)
                && dest_start < stop
            {
                let dest_stop = dest_start + url.chars().count();
                self.add(text_stop, dest_start, "hl-punct");
                self.add(dest_start, dest_stop, "hl-url");
                self.add(dest_stop, stop, "hl-punct");
            }
        }
        label.accept(self);
    }
}

impl MarkdownVisitor<()> for SpanCollector {
    fn visit_document(&mut self, node: &DocumentNode) {
        for block in &node.blocks {
            block.accept(self);
        }
    }

    fn visit_heading(&mut self, node: &HeadingNode) {
        if let Some((start, stop)) = Self::range(node) {
            let source = &self.source;
            let mut hash_end = start;
            while hash_end < stop && (source[hash_end] == '#' || is_blank(source[hash_end])) {
                hash_end += 1;
            }
            if hash_end > start {
                self.add(start, hash_end, "hl-punct");
            }
            let content_start = node.content.start().unwrap_or(hash_end);
            let mut content_stop = node.content.stop().unwrap_or(stop);
            while content_stop > content_start
                && matches!(
                    self.source[content_stop - 1],
                    '\n' | '\r' | ' ' | '\t' | '#'
                )
            {
                content_stop -= 1;
            }
            if content_start < content_stop {
                self.add(content_start, content_stop, "hl-heading");
            }
        }
        node.content.accept(self);
    }

    fn visit_paragraph(&mut self, node: &ParagraphNode) {
        node.content.accept(self);
    }

    fn visit_blockquote(&mut self, node: &BlockquoteNode) {
        if let Some((start, stop)) = Self::range(node) {
            // The `>` that starts each line, and a space after it.
            let mut line_start = start;
            while line_start < stop {
                let next_newline = match index_of(&self.source, "\n", line_start) {
                    Some(newline) if newline <= stop => newline,
                    _ => stop,
                };
                let mut marker = line_start;
                while marker < next_newline && is_blank(self.source[marker]) {
                    marker += 1;
                }
                if marker < next_newline && self.source[marker] == '>' {
                    let mut marker_end = marker + 1;
                    if marker_end < next_newline && self.source[marker_end] == ' ' {
                        marker_end += 1;
                    }
                    self.add(marker, marker_end, "hl-blockquote");
                }
                line_start = next_newline + 1;
            }
        }
        for child in &node.children {
            child.accept(self);
        }
    }

    fn visit_fenced_code_block(&mut self, node: &FencedCodeBlockNode) {
        let Some((start, stop)) = Self::range(node) else {
            return;
        };
        let is_fence = |c: char| c == '`' || c == '~';
        let mut fence_end = start;
        while fence_end < stop && is_fence(self.source[fence_end]) {
            fence_end += 1;
        }
        if fence_end > start {
            self.add(start, fence_end, "hl-punct");
        }
        if let Some(info) = node.info.as_deref().filter(|info| !info.is_empty())
            && let Some(info_start) = index_of(&self.source, info, fence_end)
            && info_start < stop
        {
            self.add(info_start, info_start + info.chars().count(), "hl-info");
        }
        if !node.code.is_empty()
            && let Some(code_start) = index_of(&self.source, &node.code, fence_end)
            && code_start < stop
        {
            self.add(
                code_start,
                code_start + node.code.chars().count(),
                "hl-code",
            );
        }
        // The closing fence, before any trailing whitespace.
        let mut close_end = stop - 1;
        while close_end > start && matches!(self.source[close_end], '\n' | '\r' | ' ' | '\t') {
            close_end -= 1;
        }
        let mut close_start = close_end + 1;
        while close_start > start && is_fence(self.source[close_start - 1]) {
            close_start -= 1;
        }
        if close_start <= close_end {
            self.add(close_start, close_end + 1, "hl-punct");
        }
    }

    fn visit_indented_code_block(&mut self, node: &IndentedCodeBlockNode) {
        self.add_node(node, "hl-code");
    }

    fn visit_thematic_break(&mut self, node: &ThematicBreakNode) {
        self.add_node(node, "hl-punct");
    }

    fn visit_bullet_list(&mut self, node: &BulletListNode) {
        for item in &node.items {
            item.accept(self);
        }
    }

    fn visit_ordered_list(&mut self, node: &OrderedListNode) {
        for item in &node.items {
            item.accept(self);
        }
    }

    fn visit_list_item(&mut self, node: &ListItemNode) {
        if let Some((start, stop)) = Self::range(node) {
            // The marker and the space after it.
            let mut marker_start = start;
            while marker_start < stop && is_blank(self.source[marker_start]) {
                marker_start += 1;
            }
            let mut marker_end = marker_start;
            while marker_end < stop
                && !is_blank(self.source[marker_end])
                && self.source[marker_end] != '\n'
            {
                marker_end += 1;
            }
            if marker_end < stop && is_blank(self.source[marker_end]) {
                marker_end += 1;
            }
            if marker_end > marker_start {
                self.add(marker_start, marker_end, "hl-list");
            }
            if node.is_task == Some(true) {
                let mut box_start = marker_end;
                while box_start < stop && is_blank(self.source[box_start]) {
                    box_start += 1;
                }
                if box_start + 3 <= stop && self.source[box_start] == '[' {
                    self.add(box_start, box_start + 3, "hl-task");
                }
            }
        }
        for child in &node.children {
            child.accept(self);
        }
    }

    fn visit_table(&mut self, node: &TableNode) {
        if let Some((start, stop)) = Self::range(node) {
            for i in start..stop {
                if self.source[i] == '|' {
                    self.add(i, i + 1, "hl-table");
                }
            }
        }
        for row in &node.rows {
            row.accept(self);
        }
    }

    fn visit_table_row(&mut self, node: &TableRowNode) {
        for cell in &node.cells {
            cell.accept(self);
        }
    }

    fn visit_table_cell(&mut self, node: &TableCellNode) {
        node.content.accept(self);
    }

    fn visit_html_block(&mut self, node: &HtmlBlockNode) {
        self.add_node(node, "hl-code");
    }

    fn visit_link_reference_definition(&mut self, node: &LinkReferenceDefinitionNode) {
        self.add_node(node, "hl-link");
    }

    fn visit_text(&mut self, _: &TextNode) {}

    fn visit_emphasis(&mut self, node: &EmphasisNode) {
        self.add_node(node, "hl-italic");
        node.child.accept(self);
    }

    fn visit_strong(&mut self, node: &StrongNode) {
        self.add_node(node, "hl-bold");
        node.child.accept(self);
    }

    fn visit_strikethrough(&mut self, node: &StrikethroughNode) {
        self.add_node(node, "hl-strike");
        node.child.accept(self);
    }

    fn visit_code_span(&mut self, node: &CodeSpanNode) {
        self.add_node(node, "hl-code");
    }

    fn visit_link(&mut self, node: &LinkNode) {
        self.link_or_image(node, &node.text, &node.url, 1);
    }

    fn visit_image(&mut self, node: &ImageNode) {
        self.link_or_image(node, &node.alt, &node.url, 2);
    }

    fn visit_autolink(&mut self, node: &AutolinkNode) {
        self.add_node(node, "hl-link");
    }

    fn visit_line_break(&mut self, _: &LineBreakNode) {}

    fn visit_composite_inline(&mut self, node: &CompositeInlineNode) {
        for child in &node.children {
            child.accept(self);
        }
    }

    fn visit_raw_html_inline(&mut self, node: &RawHtmlInlineNode) {
        self.add_node(node, "hl-code");
    }
}
