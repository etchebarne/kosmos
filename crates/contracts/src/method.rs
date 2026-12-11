use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// One call the server answers, as `defineMethod` declares it in `packages/contracts`.
pub trait Method {
    const NAME: &'static str;
    type Params: Serialize;
    type Result: DeserializeOwned + Send + 'static;
}

/// A call that takes nothing: `z.object({})`, on the wire as `{}`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoParams {}

/// A call whose answer says only that it was done: `z.object({})`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoResult {}

macro_rules! define_method {
    ($(#[$doc:meta])* $marker:ident, $name:literal, $params:ty => $result:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy)]
        pub struct $marker;

        impl $crate::Method for $marker {
            const NAME: &'static str = $name;
            type Params = $params;
            type Result = $result;
        }
    };
}
pub(crate) use define_method;
