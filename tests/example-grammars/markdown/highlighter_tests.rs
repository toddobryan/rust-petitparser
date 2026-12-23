//! Dart's `test/markdown/highlighter_test.dart`.

use googletest::prelude::*;

use super::ast::HtmlBlockNode;
use super::highlighter::{MarkdownHighlighter, highlight_markdown};

fn highlight(source: &str) -> String {
    MarkdownHighlighter.highlight(source)
}

#[gtest]
fn atx_headings() {
    let html = highlight("# Heading 1\n## Heading 2");
    expect_that!(
        html,
        contains_substring(
            r#"<span class="hl-punct"># </span><span class="hl-heading">Heading 1</span>"#
        )
    );
    expect_that!(
        html,
        contains_substring(
            r#"<span class="hl-punct">## </span><span class="hl-heading">Heading 2</span>"#
        )
    );
}

#[gtest]
fn fenced_code_blocks() {
    let html = highlight("```dart\nfinal x = 42;\n```");
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-punct">```</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-info">dart</span>"#)
    );
    expect_that!(
        html,
        contains_substring("<span class=\"hl-code\">final x = 42;\n</span>")
    );
}

#[gtest]
fn inline_code_spans() {
    expect_that!(
        highlight("Use `code` here."),
        contains_substring(r#"<span class="hl-code">`code`</span>"#)
    );
}

#[gtest]
fn bold_italic_and_strikethrough() {
    let html = highlight("**bold** *italic* ~~deleted~~");
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-bold">**bold**</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-italic">*italic*</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-strike">~~deleted~~</span>"#)
    );
}

#[gtest]
fn links_and_images() {
    let html = highlight("Visit [Google](https://google.com) and ![logo](logo.png)");
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-link">Google</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-url">https://google.com</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-link">logo</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-url">logo.png</span>"#)
    );
}

#[gtest]
fn linked_badge_images_with_underscores_are_not_emphasis() {
    let badge = "[![Pub Package](https://img.shields.io/pub/v/petitparser_examples.svg)](https://pub.dev/packages/petitparser_examples)";
    let html = highlight(&format!("{badge}\n{badge}"));
    expect_that!(html, not(contains_substring("hl-italic")));
    expect_that!(
        html,
        contains_substring("https://img.shields.io/pub/v/petitparser_examples.svg")
    );
    expect_that!(
        html,
        contains_substring("https://pub.dev/packages/petitparser_examples")
    );
}

#[gtest]
fn autolinks() {
    expect_that!(
        highlight("Check <https://dart.dev>"),
        contains_substring(r#"<span class="hl-link">&lt;https://dart.dev&gt;</span>"#)
    );
}

#[gtest]
fn blockquotes() {
    expect_that!(
        highlight("> quoted text"),
        contains_substring(r#"<span class="hl-blockquote">&gt; </span>quoted text"#)
    );
}

#[gtest]
fn bullet_lists_and_task_checkboxes() {
    let html = highlight("- [x] completed task\n- [ ] pending task");
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-list">- </span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-task">[x]</span>"#)
    );
    expect_that!(
        html,
        contains_substring(r#"<span class="hl-task">[ ]</span>"#)
    );
}

#[gtest]
fn tables() {
    expect_that!(
        highlight("| A | B |\n|---|---|"),
        contains_substring(r#"<span class="hl-table">|</span>"#)
    );
}

#[gtest]
fn escapes_html_characters() {
    expect_that!(
        highlight("1 < 2 & 3 > 0"),
        contains_substring("1 &lt; 2 &amp; 3 &gt; 0")
    );
}

#[gtest]
fn highlight_markdown_helper() {
    expect_that!(highlight_markdown(""), eq(""));
    expect_that!(highlight_markdown("# Hi"), contains_substring("hl-heading"));
}

#[gtest]
fn nested_spans_inside_headings() {
    expect_that!(
        highlight("# Title with **bold** end"),
        contains_substring(
            r#"<span class="hl-heading">Title with <span class="hl-bold">**bold**</span> end</span>"#
        )
    );
}

#[gtest]
fn indented_code_thematic_breaks_ordered_lists_and_html() {
    expect_that!(
        highlight("    final x = 1;\n"),
        contains_substring("<span class=\"hl-code\">    final x = 1;\n</span>")
    );
    expect_that!(
        highlight("---"),
        contains_substring(r#"<span class="hl-punct">---</span>"#)
    );
    expect_that!(
        highlight("1. first\n2. second\n"),
        contains_substring(r#"<span class="hl-list">1. </span>"#)
    );
    expect_that!(
        highlight("<div>\nhi\n</div>"),
        contains_substring("<span class=\"hl-code\">&lt;div&gt;</span>\nhi\n")
    );
    expect_that!(
        highlight("[ref]: https://example.com"),
        contains_substring(r#"<span class="hl-link">[ref]: https://example.com</span>"#)
    );
    expect_that!(
        highlight("Hello <span>hi</span>"),
        contains_substring(r#"<span class="hl-code">&lt;span&gt;</span>"#)
    );
    let source = "<div>\nhi\n</div>";
    expect_that!(
        MarkdownHighlighter.highlight_ast(&HtmlBlockNode::new(source).at(0, 15), source),
        eq("<span class=\"hl-code\">&lt;div&gt;\nhi\n&lt;/div&gt;</span>")
    );
}

#[gtest]
fn indented_markers_and_trailing_fence_spaces() {
    expect_that!(
        highlight("  > quoted"),
        contains_substring(r#"<span class="hl-blockquote">&gt; </span>quoted"#)
    );
    expect_that!(
        highlight("```\ncode\n```  "),
        contains_substring(r#"<span class="hl-punct">```</span>"#)
    );
    expect_that!(
        highlight("  -  [x] done"),
        contains_substring(r#"<span class="hl-list">- </span> <span class="hl-task">[x]</span>"#)
    );
}

/// Not in dart's tests: spans count chars, so the highlighting stays in place after an emoji.
#[gtest]
fn highlights_after_an_emoji() {
    expect_that!(
        highlight("😀 **bold**"),
        eq(r#"😀 <span class="hl-bold">**bold**</span>"#)
    );
}
