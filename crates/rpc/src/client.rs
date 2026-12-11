use crate::error::CallError;
use crate::listeners::Listeners;
use crate::pending_calls::{PendingCalls, Settle};
use crate::subscription::Subscription;
use crate::transport::Transport;
use kosmos_contracts::{Event, Incoming, Method, RpcError, RpcErrorCode, RpcRequest, parse_incoming};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

type EventListener = dyn Fn(&Value) + Send + Sync;

/// The typed calls and events of one transport. Cloning shares it.
///
/// Callbacks run on the thread the transport delivers on (a WebSocket's reader thread), with no lock held.
#[derive(Clone)]
pub struct Client(Arc<Inner>);

struct Inner {
    transport: Arc<dyn Transport>,
    calls: PendingCalls,
    events: Mutex<HashMap<&'static str, Listeners<EventListener>>>,
    subscriptions: Mutex<Vec<Subscription>>,
}

impl Client {
    pub fn new(transport: Arc<dyn Transport>) -> Self {
        let inner = Arc::new(Inner {
            transport,
            calls: PendingCalls::new(),
            events: Mutex::new(HashMap::new()),
            subscriptions: Mutex::new(Vec::new()),
        });
        let subscriptions = inner.listen();
        inner.subscriptions.lock().unwrap_or_else(PoisonError::into_inner).extend(subscriptions);
        Self(inner)
    }

    /// Returns at once; the answer, or why there is none, reaches `on_result` exactly once.
    pub fn call<M: Method>(
        &self,
        params: &M::Params,
        on_result: impl FnOnce(Result<M::Result, CallError>) + Send + 'static,
    ) {
        let settle: Settle = Box::new(move |outcome| on_result(outcome.and_then(typed_result::<M>)));
        match self.0.calls.register(settle) {
            Ok(id) => self.0.request::<M>(id, params),
            Err(settle) => settle(Err(CallError::Closed)),
        }
    }

    /// A payload that doesn't fit `E::Payload` is dropped, as a failed `safeParse` is.
    pub fn on<E: Event>(&self, listener: impl Fn(E::Payload) + Send + Sync + 'static) -> Subscription {
        let typed = move |payload: &Value| {
            if let Ok(payload) = E::Payload::deserialize(payload) {
                listener(payload);
            }
        };
        self.0.listeners_to(E::NAME).add(Arc::new(typed))
    }

    /// Fails the calls in flight and every later one, and closes the transport.
    pub fn close(&self) {
        let subscriptions = std::mem::take(&mut *self.0.subscriptions.lock().unwrap_or_else(PoisonError::into_inner));
        subscriptions.into_iter().for_each(Subscription::unsubscribe);
        self.0.calls.shut();
        self.0.transport.close();
    }
}

impl Inner {
    /// The transport holds the client weakly, or each would keep the other alive.
    fn listen(self: &Arc<Self>) -> [Subscription; 2] {
        let (routed, closed) = (Arc::downgrade(self), Arc::downgrade(self));
        let on_message = move |message: &str| with(&routed, |inner| inner.route(message));
        let on_close = move || with(&closed, |inner| inner.calls.fail_all());
        [self.transport.on_message(Box::new(on_message)), self.transport.on_close(Box::new(on_close))]
    }

    fn request<M: Method>(&self, id: u64, params: &M::Params) {
        match serde_json::to_string(&RpcRequest { id, method: M::NAME, params }) {
            Ok(request) => self.transport.send(request),
            Err(error) => self.calls.settle(id, Err(unsendable(&error))),
        }
    }

    fn route(&self, message: &str) {
        match parse_incoming(message) {
            Some(Incoming::Event { event, payload }) => self.emit(&event, &payload),
            Some(Incoming::Response { id: Some(id), result }) => {
                self.calls.settle(id, result.map_err(CallError::Server));
            }
            Some(Incoming::Response { id: None, .. }) | None => {}
        }
    }

    fn emit(&self, event: &str, payload: &Value) {
        let listeners = self.events.lock().unwrap_or_else(PoisonError::into_inner).get(event).cloned();
        for listener in listeners.iter().flat_map(Listeners::snapshot) {
            listener(payload);
        }
    }

    fn listeners_to(&self, event: &'static str) -> Listeners<EventListener> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).entry(event).or_insert_with(Listeners::new).clone()
    }
}

fn with(inner: &Weak<Inner>, act: impl FnOnce(&Inner)) {
    if let Some(inner) = inner.upgrade() {
        act(&inner);
    }
}

fn typed_result<M: Method>(result: Value) -> Result<M::Result, CallError> {
    serde_json::from_value(result).map_err(|error| CallError::InvalidResult(error.to_string()))
}

/// Params that can't be written as JSON would fail the server's contract too, so they fail the same way.
fn unsendable(error: &serde_json::Error) -> CallError {
    CallError::Server(RpcError { code: RpcErrorCode::InvalidParams, message: error.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_transport::{MemoryTransport, transport_pair};
    use serde::Serialize;
    use serde_json::json;
    use std::sync::mpsc::{Receiver, channel};

    #[derive(Serialize)]
    struct Operands {
        a: f64,
        b: f64,
    }

    struct Add;
    impl Method for Add {
        const NAME: &'static str = "math.add";
        type Params = Operands;
        type Result = f64;
    }

    struct Fail;
    impl Method for Fail {
        const NAME: &'static str = "math.fail";
        type Params = ();
        type Result = f64;
    }

    #[derive(Deserialize)]
    struct Tick {
        at: f64,
    }

    struct Ticked;
    impl Event for Ticked {
        const NAME: &'static str = "clock.ticked";
        type Payload = Tick;
    }

    type Outcome = Result<f64, CallError>;

    fn answer(request: &Value) -> Value {
        let id = &request["id"];
        match request["method"].as_str() {
            Some("math.add") => {
                let sum = request["params"]["a"].as_f64().unwrap() + request["params"]["b"].as_f64().unwrap();
                json!({ "id": id, "ok": true, "result": sum })
            }
            _ => json!({ "id": id, "ok": false, "error": { "code": "internal", "message": "boom" } }),
        }
    }

    /// A client whose far end answers each request as it arrives.
    fn connect() -> (Client, MemoryTransport) {
        let (near, far) = transport_pair();
        let replies = far.clone();
        far.on_message(Box::new(move |message| {
            replies.send(answer(&serde_json::from_str(message).unwrap()).to_string());
        }));
        (Client::new(Arc::new(near)), far)
    }

    /// A client whose far end only collects what it is sent.
    fn connect_silent() -> (Client, MemoryTransport, Receiver<Value>) {
        let (near, far) = transport_pair();
        let (requests, received) = channel();
        far.on_message(Box::new(move |message| requests.send(serde_json::from_str(message).unwrap()).unwrap()));
        (Client::new(Arc::new(near)), far, received)
    }

    fn add(client: &Client, a: f64, b: f64) -> Receiver<Outcome> {
        let (results, outcome) = channel();
        client.call::<Add>(&Operands { a, b }, move |result| results.send(result).unwrap());
        outcome
    }

    #[test]
    fn round_trips_a_typed_call() {
        let (client, _far) = connect();
        assert_eq!(add(&client, 2.0, 3.0).try_recv(), Ok(Ok(5.0)));
    }

    #[test]
    fn surfaces_a_server_failure_with_its_code() {
        let (client, _far) = connect();
        let (results, outcome) = channel();
        client.call::<Fail>(&(), move |result| results.send(result).unwrap());
        let error = RpcError { code: RpcErrorCode::Internal, message: "boom".into() };
        assert_eq!(outcome.try_recv(), Ok(Err(CallError::Server(error))));
    }

    #[test]
    fn matches_each_response_to_its_call_by_id() {
        let (client, far, requests) = connect_silent();
        let (first, second) = (add(&client, 1.0, 1.0), add(&client, 10.0, 10.0));
        let (earlier, later) = (requests.recv().unwrap(), requests.recv().unwrap());
        far.send(answer(&later).to_string());
        assert_eq!(second.try_recv(), Ok(Ok(20.0)));
        assert!(first.try_recv().is_err());
        far.send(answer(&earlier).to_string());
        assert_eq!(first.try_recv(), Ok(Ok(2.0)));
    }

    #[test]
    fn says_when_a_result_does_not_fit_the_method() {
        let (client, far, requests) = connect_silent();
        let outcome = add(&client, 1.0, 1.0);
        let id = requests.recv().unwrap()["id"].clone();
        far.send(json!({ "id": id, "ok": true, "result": "two" }).to_string());
        assert!(matches!(outcome.try_recv(), Ok(Err(CallError::InvalidResult(_)))));
    }

    #[test]
    fn ignores_what_it_cannot_decode_or_place() {
        let (client, far, requests) = connect_silent();
        let outcome = add(&client, 1.0, 1.0);
        let request = requests.recv().unwrap();
        far.send("{nope".into());
        far.send(json!({ "id": 99, "ok": true, "result": 7 }).to_string());
        let unplaced = json!({ "id": null, "ok": false, "error": { "code": "invalid_request", "message": "no" } });
        far.send(unplaced.to_string());
        far.send(json!({ "id": request["id"], "ok": false }).to_string());
        assert!(outcome.try_recv().is_err());
        far.send(answer(&request).to_string());
        assert_eq!(outcome.try_recv(), Ok(Ok(2.0)));
    }

    #[test]
    fn fails_every_pending_call_when_the_connection_closes() {
        let (client, far, _requests) = connect_silent();
        let (first, second) = (add(&client, 1.0, 1.0), add(&client, 2.0, 2.0));
        far.close();
        assert_eq!(first.try_recv(), Ok(Err(CallError::Closed)));
        assert_eq!(second.try_recv(), Ok(Err(CallError::Closed)));
    }

    #[test]
    fn a_transport_that_closed_can_carry_later_calls() {
        let (client, far) = connect();
        far.close();
        assert_eq!(add(&client, 2.0, 3.0).try_recv(), Ok(Ok(5.0)));
    }

    #[test]
    fn closing_the_client_fails_calls_in_flight_and_later_ones() {
        let (client, _far, requests) = connect_silent();
        let pending = add(&client, 1.0, 1.0);
        client.close();
        assert_eq!(pending.try_recv(), Ok(Err(CallError::Closed)));
        assert_eq!(add(&client, 1.0, 1.0).try_recv(), Ok(Err(CallError::Closed)));
        assert_eq!(requests.try_iter().count(), 1);
    }

    #[test]
    fn a_callback_may_call_again() {
        let (client, _far) = connect();
        let (results, outcome) = channel();
        let again = client.clone();
        client.call::<Add>(&Operands { a: 1.0, b: 1.0 }, move |first| {
            let a = first.unwrap();
            again.call::<Add>(&Operands { a, b: 1.0 }, move |second| results.send(second).unwrap());
        });
        assert_eq!(outcome.try_recv(), Ok(Ok(3.0)));
    }

    fn event(name: &str, payload: Value) -> String {
        json!({ "event": name, "payload": payload }).to_string()
    }

    #[test]
    fn delivers_payloads_that_fit_the_event_and_drops_the_rest() {
        let (client, far) = connect();
        let (ticks, received) = channel();
        client.on::<Ticked>(move |tick| ticks.send(tick.at).unwrap());
        far.send(event("clock.ticked", json!({ "at": 1 })));
        far.send(event("clock.ticked", json!({ "at": "late" })));
        far.send(event("clock.unknown", json!({ "at": 2 })));
        far.send(event("clock.ticked", json!({ "at": 3 })));
        assert_eq!(received.try_iter().collect::<Vec<_>>(), [1.0, 3.0]);
    }

    #[test]
    fn an_unsubscribed_listener_hears_no_more_while_the_others_do() {
        let (client, far) = connect();
        let (ticks, received) = channel();
        let (kept, dropped) = (ticks.clone(), ticks);
        client.on::<Ticked>(move |tick| kept.send(tick.at).unwrap());
        let subscription = client.on::<Ticked>(move |tick| dropped.send(-tick.at).unwrap());
        far.send(event("clock.ticked", json!({ "at": 1 })));
        subscription.unsubscribe();
        far.send(event("clock.ticked", json!({ "at": 2 })));
        assert_eq!(received.try_iter().collect::<Vec<_>>(), [1.0, -1.0, 2.0]);
    }
}
