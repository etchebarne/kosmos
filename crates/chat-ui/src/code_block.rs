//! A fenced block in a reply: a card, with a button in its corner that copies it.

use std::rc::Rc;

use kosmos_design::Theme;
use kosmos_design::spacing::space;
use rune::{El, col, row};
use rune_kit::CodeFrame;

use crate::copy_action::copy_action;

/// Room around the code; the copy button sits centred on the first line inside it.
pub const CODE_PADDING: [f32; 2] = [space(4.0), space(3.0)];
const COPY_INSET: [f32; 2] = [space(2.5), space(2.75)];

/// Frames each of a message's code blocks; `copied` is the copy button just pressed, if any.
pub fn code_frame(message_key: String, copied: Option<String>, theme: Rc<Theme>) -> impl Fn(El, &CodeFrame<'_>) -> El + 'static {
    move |code, block| {
        let key = format!("{message_key}/code-{}", block.index);
        let just_copied = copied.as_deref() == Some(key.as_str());
        card(&key, code, copy_button(&key, block, just_copied, &theme), &theme)
    }
}

/// Out of the way until the block is pointed at, and kept in sight while it says it copied.
fn copy_button(key: &str, block: &CodeFrame<'_>, copied: bool, theme: &Theme) -> El {
    let source = block.source.to_owned();
    let button = copy_action(key, Rc::new(move |_| Some(source.clone())), "Copy code", copied, theme);
    let corner = row().pin(None, Some(COPY_INSET[1]), Some(COPY_INSET[0]), None).px(space(1.0)).py(space(1.0)).radius(theme.radius.md).fill(theme.card).child(button);
    if copied { corner } else { corner.group_opacity(0.0, 1.0) }
}

fn card(key: &str, code: El, copy: El, theme: &Theme) -> El {
    let radius = theme.radius.lg;
    col().key(format!("{key}/card")).w_full().radius(radius).clip_rounded(radius).border(1.0, theme.border).fill(theme.card).hover_group().child(code).child(copy)
}
