//! The copy buttons in a conversation, which turn to a check for a moment once pressed.

use std::rc::Rc;
use std::time::Duration;

use kosmos_app::{Kosmos, Timer};
use kosmos_design::icons;
use kosmos_design::theme::Theme;
use rune::{El, Tx};

use crate::quiet_action::quiet_icon_action;
use crate::view_state::ChatViews;

const COPIED: Duration = Duration::from_millis(1000);

/// What a copy button copies, read when it's pressed so no row carries its text twice.
pub type CopySource = Rc<dyn Fn(&Kosmos) -> Option<String>>;

fn forget_copied(state: &mut Kosmos, _tx: &mut Tx) {
    state.features.get_mut::<ChatViews>().copied = None;
}

fn copy(key: String, source: CopySource) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        let Some(text) = source(state) else { return };
        tx.copy(text);
        state.features.get_mut::<ChatViews>().copied = Some(key.clone());
        state.timers.arm(Timer::CopiedMessage, COPIED, forget_copied, tx);
    }
}

/// `key` is unique on screen; `copied` says it is the one just pressed. `name` is what screen readers call it.
pub fn copy_action(key: &str, source: CopySource, name: &str, copied: bool, theme: &Theme) -> El {
    let (glyph, name) = if copied { (&icons::CHECK, "Copied") } else { (&icons::COPY, name) };
    quiet_icon_action(format!("{key}/copy"), glyph, name, copied, copy(key.to_owned(), source), theme)
}
