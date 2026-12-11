//! How conversations with agents behave.

use kosmos_app::Kosmos;
use kosmos_app::stores::settings;
use kosmos_contracts::{AUTO_COMPACT_MAX_TOKENS, AUTO_COMPACT_MIN_TOKENS, ChatSettings, ChatSettingsPatch, FollowUp, IdleCompaction, SettingsPatch};
use kosmos_design::Design;
use kosmos_design::spacing::space;
use rune::{El, Tx, col};
use rune_kit::{NumberField, NumberFieldState};

use crate::choice_group::{Choice, segmented_choices};
use crate::field::{field, hint};

const FOLLOW_UPS: [Choice<FollowUp>; 2] = [Choice::new(FollowUp::Steer, "Steer"), Choice::new(FollowUp::Queue, "Queue")];

const IDLE_COMPACTIONS: [Choice<IdleCompaction>; 3] = [
    Choice::new(IdleCompaction::OnReturn, "When I return"),
    Choice::new(IdleCompaction::BeforeCacheExpires, "Before the cache expires"),
    Choice::new(IdleCompaction::Off, "Never"),
];

const FOLLOW_UP_HINT: &str = "What Enter does while the agent is working: steer sends the message into the running turn, queue holds it until the turn ends. Ctrl+Enter does the other for one message.";
const IDLE_COMPACTION_HINT: &str = "A Claude Code thread over 200,000 tokens costs its whole context again once its prompt cache expires. Kosmos can offer to compact it when you come back to it, or compact it by itself just before the cache runs out.";
const AUTO_COMPACT_WIDTH: f32 = 192.0;

/// What is being typed into the section's fields before it is taken.
#[derive(Default)]
pub struct ChatFields {
    auto_compact: NumberFieldState,
}

pub fn chat_settings(state: &Kosmos, design: &Design) -> El {
    let Some(chat) = state.settings.settings.as_ref().map(|settings| &settings.chat) else { return col() };
    let theme = &design.theme;
    let follow_up = segmented_choices("settings-follow-up", "Follow-up messages", &FOLLOW_UPS, chat.follow_up, design, |state, follow_up, tx| {
        change(state, tx, ChatSettingsPatch { follow_up: Some(follow_up), ..ChatSettingsPatch::default() });
    });
    let idle = segmented_choices("settings-idle-compaction", "Compact idle threads", &IDLE_COMPACTIONS, chat.idle_compaction, design, |state, idle_compaction, tx| {
        change(state, tx, ChatSettingsPatch { idle_compaction: Some(idle_compaction), ..ChatSettingsPatch::default() });
    });
    col()
        .gap(space(9.0))
        .child(field("Follow-up messages", [follow_up, hint(FOLLOW_UP_HINT, theme)], theme))
        .child(field("Compact idle threads", [idle, hint(IDLE_COMPACTION_HINT, theme)], theme))
        .child(field("Auto-compact after", [auto_compact_input(state, chat, design), hint(auto_compact_hint(), theme)], theme))
}

fn change(state: &mut Kosmos, tx: &mut Tx, patch: ChatSettingsPatch) {
    settings::update(state, tx, SettingsPatch { chat: Some(patch), ..SettingsPatch::default() });
}

/// A token count, taken when the field is left; one out of range is pulled back into it. Empty is Claude's default.
fn auto_compact_input(state: &Kosmos, chat: &ChatSettings, design: &Design) -> El {
    let fallback = ChatFields::default();
    let fields = state.features.get::<ChatFields>().unwrap_or(&fallback);
    NumberField::new(&fields.auto_compact)
        .label("Auto-compact after, in tokens")
        .range(f64::from(AUTO_COMPACT_MIN_TOKENS)..=f64::from(AUTO_COMPACT_MAX_TOKENS))
        .step(1.0)
        .integer()
        .placeholder("Claude's default")
        .controlled_value(chat.auto_compact_at.map(f64::from))
        .width(Some(AUTO_COMPACT_WIDTH))
        .on_edit(|state: &mut Kosmos| &mut state.features.get_mut::<ChatFields>().auto_compact)
        .on_commit_tx(|state: &mut Kosmos, tokens, tx| take_auto_compact(state, tx, tokens.map(whole_tokens)))
        .build(&design.kit)
        .key("settings-auto-compact")
}

fn whole_tokens(tokens: f64) -> u32 {
    tokens.round().clamp(f64::from(AUTO_COMPACT_MIN_TOKENS), f64::from(AUTO_COMPACT_MAX_TOKENS)) as u32
}

fn take_auto_compact(state: &mut Kosmos, tx: &mut Tx, tokens: Option<u32>) {
    let current = state.settings.settings.as_ref().map(|settings| settings.chat.auto_compact_at);
    if current != Some(tokens) {
        change(state, tx, ChatSettingsPatch { auto_compact_at: Some(tokens), ..ChatSettingsPatch::default() });
    }
}

fn auto_compact_hint() -> String {
    format!(
        "The context size, in tokens, at which Claude Code compacts on its own: {} to {}. Leave it empty for Claude's default. Applies to sessions started from now on.",
        grouped(AUTO_COMPACT_MIN_TOKENS),
        grouped(AUTO_COMPACT_MAX_TOKENS)
    )
}

/// A count with its thousands set apart: `1,000,000`.
fn grouped(count: u32) -> String {
    let digits = count.to_string();
    let lead = digits.len() % 3;
    let groups = digits.as_bytes()[lead..].chunks(3).map(|group| String::from_utf8_lossy(group).into_owned());
    let head = (lead > 0).then(|| digits[..lead].to_owned());
    head.into_iter().chain(groups).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_are_set_apart() {
        assert_eq!([grouped(0), grouped(999), grouped(1_000), grouped(100_000), grouped(1_000_000)], ["0", "999", "1,000", "100,000", "1,000,000"]);
    }

    #[test]
    fn a_count_out_of_range_is_pulled_back_into_it() {
        assert_eq!(whole_tokens(5.0), AUTO_COMPACT_MIN_TOKENS);
        assert_eq!(whole_tokens(9e9), AUTO_COMPACT_MAX_TOKENS);
        assert_eq!(whole_tokens(250_000.4), 250_000);
    }

    #[test]
    fn the_hint_names_the_range_the_contract_allows() {
        assert!(auto_compact_hint().contains("100,000 to 1,000,000"));
    }
}
