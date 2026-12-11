//! The first run's agent setup. Afterwards agents are managed from settings.

use kosmos_app::Kosmos;
use kosmos_app::stores::agents::AgentsStore;
use kosmos_app::stores::onboarding;
use kosmos_contracts::AgentReadiness;
use kosmos_design::components::{Button, ButtonVariant, tooltip};
use kosmos_design::motion::{rise_in, shake};
use kosmos_design::spacing::space;
use kosmos_design::typography::{SEMIBOLD, tight, weighted};
use kosmos_agents_ui::ShelfLook;
use kosmos_design::{Design, Theme};
use rune::{Cx, El, ScrollSpec, col, el, row, text};

/// The widest the setup gets on a large window.
const WIDTH: f32 = 1024.0;
// The entrance, in reading order: title and subtitle as one beat, then the cards in a wave whose
// gaps shrink as it goes, then the buttons fading in place. Everything is clickable while it plays.
const CARD_DELAYS: [f32; 6] = [0.09, 0.14, 0.18, 0.21, 0.235, 0.255];
const BUTTONS_DELAY: f32 = 0.32;
const NOT_READY: &str = "Get at least one agent ready first";

/// Getting started needs one working agent.
fn can_finish(agents: &AgentsStore) -> bool {
    any_ready(agents.agents.iter().map(|agent| agent.readiness))
}

fn card_delay(index: usize) -> f32 {
    CARD_DELAYS[index.min(CARD_DELAYS.len() - 1)]
}

/// How many times Continue has been pressed before an agent was ready; each press shakes it once more.
#[derive(Debug, Default)]
struct OnboardingView {
    refusals: u32,
}

fn refuse(state: &mut Kosmos) {
    state.features.get_mut::<OnboardingView>().refusals += 1;
}

fn any_ready(mut agents: impl Iterator<Item = AgentReadiness>) -> bool {
    agents.any(|readiness| readiness == AgentReadiness::Ready)
}

pub fn onboarding_screen(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let theme = &design.theme;
    let shelf = kosmos_agents_ui::agent_shelf_with(state, design, ShelfLook { enter_delay: Some(card_delay), ..ShelfLook::default() });
    // An install or sign-in started from a card shows its terminal over this screen.
    kosmos_agents_ui::job_dialog(state, cx, design, layer);
    let setup = col()
        .w_full()
        .max_w(WIDTH)
        .items_center()
        .px(space(8.0))
        .py(space(12.0))
        .child(rise_in(title(theme), 12.0, 0.0))
        .child(rise_in(subtitle(theme).mt(space(2.0)), 12.0, 0.0))
        .child(col().w_full().items_center().mt(space(10.0)).child(shelf))
        .child(rise_in(actions(state, design, layer).mt(space(8.0)), 0.0, BUTTONS_DELAY));
    // Room above and below that only exists while the setup fits: centered then, scrolling from the top once it doesn't.
    let room = || el().grow(1.0);
    col()
        .key("onboarding")
        .w_full()
        .h_full()
        .min_h(0.0)
        .items_center()
        .fill(theme.background)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(room())
        .child(setup)
        .child(room())
}

fn title(theme: &Theme) -> El {
    text("Set up your agents").font(tight(weighted(theme.text.heading, SEMIBOLD))).color(theme.foreground)
}

fn subtitle(theme: &Theme) -> El {
    text("Kosmos installs, signs in and updates your coding agents. Get one ready to start.").font(theme.text.sm).color(theme.muted_foreground).wrap()
}

fn actions(state: &Kosmos, design: &Design, layer: &mut Vec<El>) -> El {
    let skip = Button::new("Skip for now").key("onboarding-skip").variant(ButtonVariant::Ghost).on_press(onboarding::finish).build(design);
    row().gap(space(2.0)).child(skip).child(continue_button(state, design, layer))
}

/// Dimmed rather than disabled until an agent is ready, so it can still be focused and say why.
fn continue_button(state: &Kosmos, design: &Design, layer: &mut Vec<El>) -> El {
    let button = Button::new("Continue").key("onboarding-continue");
    if can_finish(&state.agents) {
        return button.on_press(onboarding::finish).build(design);
    }
    let waiting = button.on_press(refuse).build(design).layer_opacity(0.5).aria_disabled(true).description(NOT_READY);
    let refusals = state.features.get::<OnboardingView>().map_or(0, |view| view.refusals);
    shake(tooltip("onboarding-continue-hint", waiting, NOT_READY, design, layer), "onboarding-continue", refusals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_ready_agent_is_enough_to_finish() {
        assert!(!any_ready([].into_iter()));
        assert!(!any_ready([AgentReadiness::SignIn, AgentReadiness::Install, AgentReadiness::Checking, AgentReadiness::Attention].into_iter()));
        assert!(any_ready([AgentReadiness::SignIn, AgentReadiness::Ready].into_iter()));
    }
}
