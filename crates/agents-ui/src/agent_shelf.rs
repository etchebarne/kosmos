//! Every agent as a card, with its install, sign-in or update job one click away.

use kosmos_app::Kosmos;
use kosmos_app::stores::agents;
use kosmos_design::Design;
use kosmos_design::spacing::space;
use rune::El;

use crate::agent_card::agent_card;

/// How a host lays the shelf out.
#[derive(Debug, Clone, Copy)]
pub struct ShelfLook {
    /// The narrowest a card gets before the shelf takes another row.
    pub min_card_width: f32,
    /// When each card rises in, by position and in seconds, so the shelf arrives as one wave;
    /// without it the cards are just there.
    pub enter_delay: Option<fn(usize) -> f32>,
}

impl Default for ShelfLook {
    fn default() -> ShelfLook {
        ShelfLook { min_card_width: space(34.0), enter_delay: None }
    }
}

/// The shelf for a host that sets its own card width or entrance; [`crate::agent_shelf`] is the plain one.
pub fn agent_shelf_with(state: &Kosmos, design: &Design, look: ShelfLook) -> El {
    let cards = state.agents.agents.iter().enumerate().map(|(index, agent)| agent_card(state, agent, look.enter_delay.map(|delay| delay(index)), design));
    rune::el()
        .key("agent-shelf")
        .role("list")
        .w_full()
        .auto_fit_columns(look.min_card_width)
        .gap(space(3.0))
        .children(cards)
        // Whatever changed since the last look: an agent installed from a terminal, a sign-in elsewhere.
        .on_mount(|state: &mut Kosmos, _| agents::refresh(state))
}
