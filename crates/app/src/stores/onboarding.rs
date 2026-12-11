use kosmos_contracts::{NoParams, OnboardingCompleteMethod, OnboardingStateMethod};

use crate::Kosmos;

#[derive(Debug, Default)]
pub struct OnboardingStore {
    /// None until the server answers, so the first frame never flashes the wrong screen.
    pub completed: Option<bool>,
    /// The welcome screen has been read; it comes before the agents are set up.
    pub welcomed: bool,
}

pub(crate) fn load(state: &mut Kosmos) {
    state.server.call::<OnboardingStateMethod>(NoParams {}, |state, _, answer| {
        if let Ok(onboarding) = answer {
            state.onboarding.completed = Some(onboarding.completed);
        }
    });
}

pub fn finish(state: &mut Kosmos) {
    state.onboarding.completed = Some(true);
    state.server.tell::<OnboardingCompleteMethod>(NoParams {});
}
