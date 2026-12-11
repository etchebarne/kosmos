use serde::{Deserialize, Serialize};

use crate::method::{NoParams, define_method};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingState {
    pub completed: bool,
}

define_method!(OnboardingStateMethod, "onboarding.state", NoParams => OnboardingState);
define_method!(OnboardingCompleteMethod, "onboarding.complete", NoParams => OnboardingState);
