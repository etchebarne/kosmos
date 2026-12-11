use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct RpcRequest<'a, Params> {
    pub id: u64,
    pub method: &'a str,
    pub params: Params,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RpcErrorCode {
    InvalidRequest,
    UnknownMethod,
    InvalidParams,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RpcError {
    pub code: RpcErrorCode,
    pub message: String,
}

/// What the server sends: the answer to a call, or an event nobody asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// `id` is null only when the request was too malformed to carry one.
    Response { id: Option<u64>, result: Result<Value, RpcError> },
    Event { event: String, payload: Value },
}

#[derive(Deserialize)]
struct Wire {
    event: Option<String>,
    payload: Option<Value>,
    id: Option<u64>,
    ok: Option<bool>,
    result: Option<Value>,
    error: Option<RpcError>,
}

/// Reads one message off the wire; anything that is neither shape is dropped, as the TypeScript client does.
pub fn parse_incoming(message: &str) -> Option<Incoming> {
    let wire: Wire = serde_json::from_str(message).ok()?;
    if let Some(event) = wire.event.filter(|name| !name.is_empty()) {
        return Some(Incoming::Event { event, payload: wire.payload.unwrap_or(Value::Null) });
    }
    let result = match wire.ok? {
        true => Ok(wire.result.unwrap_or(Value::Null)),
        false => Err(wire.error?),
    };
    Some(Incoming::Response { id: wire.id, result })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_event_is_told_apart_from_a_response_by_its_name() {
        let parsed = parse_incoming(r#"{"event":"settings.changed","payload":{"a":1}}"#);
        assert_eq!(parsed, Some(Incoming::Event { event: "settings.changed".into(), payload: json!({"a": 1}) }));
    }

    #[test]
    fn a_response_carries_its_result_or_its_error() {
        let ok = parse_incoming(r#"{"id":3,"ok":true,"result":{"version":"1"}}"#);
        assert_eq!(ok, Some(Incoming::Response { id: Some(3), result: Ok(json!({"version": "1"})) }));
        let failed = parse_incoming(r#"{"id":null,"ok":false,"error":{"code":"invalid_request","message":"no"}}"#);
        let error = RpcError { code: RpcErrorCode::InvalidRequest, message: "no".into() };
        assert_eq!(failed, Some(Incoming::Response { id: None, result: Err(error) }));
    }

    #[test]
    fn anything_else_is_dropped() {
        assert_eq!(parse_incoming("not json"), None);
        assert_eq!(parse_incoming(r#"{"id":1}"#), None);
        assert_eq!(parse_incoming(r#"{"id":1,"ok":false}"#), None);
    }
}
