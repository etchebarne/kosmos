//! An agent's markdown, rendered as it streams, in the conversation's type.

use kosmos_design::Design;
use kosmos_design::spacing::space;
use rune::{Color, El};
use rune_kit::{Markdown, MarkdownStyle};

use crate::chat_layout::{code_text, relaxed};

/// The conversation's look for markdown, its body text in `ink`.
pub fn markdown_style(design: &Design, ink: Color) -> MarkdownStyle {
    let theme = &design.theme;
    MarkdownStyle::from_kit(&design.kit)
        .text(ink)
        .muted(theme.muted_foreground)
        .link(theme.primary)
        .body_font(relaxed(theme.text.sm))
        .inline_code_bg(theme.muted)
        .code_block(theme.lighting.recess, theme.lighting.edge)
        .code_block_font(code_text(theme))
        .code_block_radius(theme.radius.md)
        .code_block_padding(space(3.0), space(2.5))
        .paragraph_margin(0.0, space(4.0))
        .code_margin(0.0, space(4.0))
        .rule(theme.border)
        .diff(theme.diff_added, theme.diff_removed)
}

/// `streaming` says the text is still being written: unfinished markdown is closed off instead of shown raw.
pub fn markdown(key: String, source: &str, streaming: bool, style: MarkdownStyle, design: &Design) -> El {
    Markdown::new(source).streaming(streaming).selectable(true).style(style).build(&design.kit).key(key).w_full()
}
