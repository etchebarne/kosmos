use std::any::{Any, TypeId};
use std::collections::HashMap;

/// State that belongs to one feature's views: which menu is open, a field's text, a drag in
/// flight. Each feature crate keeps its own type here, so this crate never has to know them.
#[derive(Default)]
pub struct FeatureStates {
    states: HashMap<TypeId, Box<dyn Any>>,
}

impl FeatureStates {
    /// The feature's state, if anything has written it yet. Views read through this and fall back
    /// to a default of their own, since a view can't create it.
    pub fn get<Feature: Any>(&self) -> Option<&Feature> {
        self.states.get(&TypeId::of::<Feature>()).and_then(|state| state.downcast_ref())
    }

    /// The feature's state, created on first use.
    pub fn get_mut<Feature: Any + Default>(&mut self) -> &mut Feature {
        let state = self.states.entry(TypeId::of::<Feature>()).or_insert_with(|| Box::<Feature>::default());
        state.downcast_mut().expect("each entry is keyed by its own type")
    }
}

impl std::fmt::Debug for FeatureStates {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("FeatureStates").field("features", &self.states.len()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default, Debug, PartialEq)]
    struct Menu {
        open: bool,
    }

    #[test]
    fn a_feature_reads_back_what_it_wrote_and_nothing_before_that() {
        let mut features = FeatureStates::default();
        assert_eq!(features.get::<Menu>(), None);
        features.get_mut::<Menu>().open = true;
        assert_eq!(features.get::<Menu>(), Some(&Menu { open: true }));
    }
}
