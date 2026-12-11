use kosmos_contracts::RpcError;
use std::fmt;

/// Why a call has no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The server answered that it couldn't.
    Server(RpcError),
    /// The connection went before the answer came; the server may still have done it.
    Closed,
    /// The server answered with something the method's result type can't hold.
    InvalidResult(String),
}

impl fmt::Display for CallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server(error) => formatter.write_str(&error.message),
            Self::Closed => formatter.write_str("connection closed"),
            Self::InvalidResult(reason) => write!(formatter, "unexpected result: {reason}"),
        }
    }
}

impl std::error::Error for CallError {}
