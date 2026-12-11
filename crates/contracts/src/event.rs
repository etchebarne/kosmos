use serde::de::DeserializeOwned;

/// One message the server pushes unasked, as `defineEvent` declares it in `packages/contracts`.
pub trait Event {
    const NAME: &'static str;
    type Payload: DeserializeOwned + Send + 'static;
}

macro_rules! define_event {
    ($(#[$doc:meta])* $marker:ident, $name:literal, $payload:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy)]
        pub struct $marker;

        impl $crate::Event for $marker {
            const NAME: &'static str = $name;
            type Payload = $payload;
        }
    };
}
pub(crate) use define_event;
