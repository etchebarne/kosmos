//! An agent's markdown, rendered as it streams, in the conversation's type.

use std::cell::RefCell;
use std::rc::Rc;

use kosmos_design::Design;
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use rune::{Color, El, col};
use rune_kit::{ImageFrame, Markdown, MarkdownStyle, MissingImage};

use crate::chat_layout::{code_text, relaxed};
use crate::code_block::{CODE_PADDING, code_frame};
use crate::message_items::MessageLook;
use crate::picture_view::{asking, fitted};
use crate::picture_viewer::open_picture;

/// The conversation's look for markdown, its body text in `ink`.
pub fn markdown_style(design: &Design, ink: Color) -> MarkdownStyle {
    let theme = &design.theme;
    MarkdownStyle::from_kit(&design.kit)
        .text(ink)
        .muted(theme.muted_foreground)
        .link(theme.primary)
        .body_font(relaxed(theme.text.sm))
        .inline_code_bg(fade(theme.foreground, 0.07))
        .inline_code_text(ink)
        .inline_code_font(0.86, 400.0)
        .inline_code_pad(space(1.0))
        // The card around it is `code_block`'s: the block itself only lays out the code.
        .code_block(Color::TRANSPARENT, Color::TRANSPARENT)
        .code_block_font(code_text(theme))
        .code_block_radius(0.0)
        .code_block_padding(CODE_PADDING[0], CODE_PADDING[1])
        .wide_fade(space(4.0))
        .paragraph_margin(0.0, space(4.0))
        .code_margin(0.0, space(4.0))
        .rule(theme.border)
        .diff(theme.diff_added, theme.diff_removed)
}

/// Holds each picture to the size it fits in; a press opens it over the whole window.
fn picture_frame(thread_id: String) -> impl Fn(El, &ImageFrame<'_>) -> El + 'static {
    move |picture, frame| fitted(picture, frame.image).on_press(open_picture(thread_id.clone(), frame.src.to_owned()))
}

/// The document drawing the thread's pictures, and the sources it wanted that nobody has asked for.
fn with_pictures(document: Markdown, thread_id: &str, look: &MessageLook) -> (Markdown, Rc<RefCell<Vec<String>>>) {
    let unasked = Rc::new(RefCell::new(Vec::new()));
    let (pictures, noted) = (Rc::clone(&look.pictures), Rc::clone(&unasked));
    let picture = move |source: &str| {
        if pictures.get(source).is_none() {
            noted.borrow_mut().push(source.to_owned());
        }
        pictures.drawn(source).cloned()
    };
    (document.images(picture).image_frame(picture_frame(thread_id.to_owned())).missing_image(MissingImage::AltText), unasked)
}

/// `streaming` says the text is still being written: unfinished markdown is closed off instead of shown raw.
pub fn markdown(key: String, source: &str, streaming: bool, style: MarkdownStyle, look: &MessageLook) -> El {
    let theme = &look.design.theme;
    let copied = look.views.and_then(|views| views.copied.clone()).filter(|copied| copied.starts_with(&key));
    let frame_key = (copied.clone(), format!("{:?}", (theme.card, theme.border, theme.faint_foreground, theme.foreground, theme.ring)));
    let frame = code_frame(key.clone(), copied, Rc::new(theme.clone()));
    let document = Markdown::new(source).streaming(streaming).selectable(true).scroll_wide(true).code_frame(frame).code_frame_key(frame_key);
    let build = |document: Markdown| document.style(style).build(&look.design.kit).key(key.clone()).w_full();
    // Only a thread's own words can point at its pictures, and few do.
    let Some(thread_id) = look.thread_id.filter(|_| source.contains("![")) else { return build(document) };
    let (document, unasked) = with_pictures(document, thread_id, look);
    let built = build(document);
    col().w_full().child(built).children(asking(&key, thread_id, unasked.take()))
}
