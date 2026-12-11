use crate::listeners::Listeners;
use crate::subscription::Subscription;
use crate::transport::{CloseListener, MessageListener, Transport};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long to wait before each try; the last one repeats.
pub const RETRY_DELAYS: [Duration; 5] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_millis(1_000),
    Duration::from_millis(2_000),
    Duration::from_millis(5_000),
];

type Connect = Box<dyn Fn() -> Option<Box<dyn Transport>> + Send>;
type ConnectionListener = dyn Fn(bool) + Send + Sync;

/// A transport that survives its connection: it opens a new one whenever the last is lost.
///
/// Whoever holds it sees one channel for the life of the app. Each lost connection is announced
/// through `on_close`, so calls in flight fail at once; what is sent meanwhile waits for the next one.
/// Connecting and every announcement happen on a thread of its own, which `open` starts.
pub struct ReconnectingTransport {
    signals: Sender<Signal>,
    closed: Arc<AtomicBool>,
    hub: Hub,
    unopened: Mutex<Option<Link>>,
}

enum Signal {
    Send(String),
    /// The connection with this number closed by itself.
    Lost(u64),
    Drop,
    /// Only wakes the thread, which then finds the transport closed.
    Close,
}

impl ReconnectingTransport {
    /// `connect` may block; it runs on the transport's own thread.
    pub fn new<E>(connect: impl Fn() -> Result<Box<dyn Transport>, E> + Send + 'static) -> Self {
        Self::with_delays(connect, RETRY_DELAYS.to_vec())
    }

    pub fn with_delays<E>(
        connect: impl Fn() -> Result<Box<dyn Transport>, E> + Send + 'static,
        delays: Vec<Duration>,
    ) -> Self {
        let (signals, received) = channel();
        let (closed, hub) = (Arc::new(AtomicBool::new(false)), Hub::new());
        let link = Link {
            connect: Box::new(move || connect().ok()),
            delays,
            signals: received,
            notices: signals.clone(),
            closed: Arc::clone(&closed),
            hub: hub.clone(),
            current: None,
            waiting: Vec::new(),
            failures: 0,
            connections_made: 0,
        };
        Self { signals, closed, hub, unopened: Mutex::new(Some(link)) }
    }

    /// Starts connecting. Listeners added before this hear of the first connection and miss nothing on it.
    pub fn open(&self) {
        let link = self.unopened.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(link) = link {
            thread::spawn(move || link.run());
        }
    }

    /// Told `false` when the connection is lost and `true` each time one is made, the first included.
    pub fn on_connection(&self, listener: impl Fn(bool) + Send + Sync + 'static) -> Subscription {
        self.hub.connections.add(Arc::new(listener))
    }

    /// Gives up on the current connection as dead, for one that went quiet without closing.
    pub fn drop_connection(&self) {
        self.signal(Signal::Drop);
    }

    fn signal(&self, signal: Signal) {
        // Nobody is left to hear it once the transport has closed, which is what closing means.
        let _ = self.signals.send(signal);
    }
}

impl Transport for ReconnectingTransport {
    fn send(&self, message: String) {
        self.signal(Signal::Send(message));
    }

    fn on_message(&self, listener: Box<MessageListener>) -> Subscription {
        self.hub.messages.add(Arc::from(listener))
    }

    fn on_close(&self, listener: Box<CloseListener>) -> Subscription {
        self.hub.closes.add(Arc::from(listener))
    }

    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.signal(Signal::Close);
    }
}

impl Drop for ReconnectingTransport {
    fn drop(&mut self) {
        self.close();
    }
}

#[derive(Clone)]
struct Hub {
    messages: Listeners<MessageListener>,
    closes: Listeners<CloseListener>,
    connections: Listeners<ConnectionListener>,
}

impl Hub {
    fn new() -> Self {
        Self { messages: Listeners::new(), closes: Listeners::new(), connections: Listeners::new() }
    }

    fn deliver(&self, message: &str) {
        for listener in self.messages.snapshot() {
            listener(message);
        }
    }

    fn announce_close(&self) {
        for listener in self.closes.snapshot() {
            listener();
        }
    }

    fn announce_connection(&self, connected: bool) {
        for listener in self.connections.snapshot() {
            listener(connected);
        }
    }
}

struct Connection {
    number: u64,
    transport: Box<dyn Transport>,
    subscriptions: [Subscription; 2],
}

impl Connection {
    fn release(self) -> Box<dyn Transport> {
        self.subscriptions.into_iter().for_each(Subscription::unsubscribe);
        self.transport
    }
}

/// The state of the channel, owned by the one thread that changes it, so every change and
/// announcement happens in the order the signals came.
struct Link {
    connect: Connect,
    delays: Vec<Duration>,
    signals: Receiver<Signal>,
    /// Handed to each connection to report its own loss.
    notices: Sender<Signal>,
    closed: Arc<AtomicBool>,
    hub: Hub,
    current: Option<Connection>,
    waiting: Vec<String>,
    failures: usize,
    connections_made: u64,
}

impl Link {
    fn run(mut self) {
        while self.is_open() {
            match self.current {
                Some(_) => self.attend_next(),
                None => self.reconnect(),
            }
        }
        if let Some(connection) = self.current.take() {
            connection.release().close();
        }
    }

    fn is_open(&self) -> bool {
        !self.closed.load(Ordering::SeqCst)
    }

    fn attend_next(&mut self) {
        match self.signals.recv() {
            Ok(signal) => self.attend(signal),
            Err(_) => self.closed.store(true, Ordering::SeqCst),
        }
    }

    /// Waits out the retry delay, still taking what is sent meanwhile, then tries once.
    fn reconnect(&mut self) {
        let due = Instant::now() + retry_delay(self.failures, &self.delays);
        while self.is_open() {
            match self.signals.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(signal) => self.attend(signal),
                Err(_) => return self.try_connecting(),
            }
        }
    }

    fn attend(&mut self, signal: Signal) {
        match signal {
            Signal::Send(message) => self.forward(message),
            Signal::Lost(number) if self.is_current(number) => drop(self.lose()),
            Signal::Drop => self.lose().into_iter().for_each(|dead| dead.close()),
            Signal::Lost(_) | Signal::Close => {}
        }
    }

    fn is_current(&self, number: u64) -> bool {
        self.current.as_ref().is_some_and(|connection| connection.number == number)
    }

    fn forward(&mut self, message: String) {
        match &self.current {
            Some(connection) => connection.transport.send(message),
            None => self.waiting.push(message),
        }
    }

    /// Lets go of the connection and says so, handing back what is left of it.
    fn lose(&mut self) -> Option<Box<dyn Transport>> {
        let dead = self.current.take()?.release();
        self.hub.announce_close();
        self.hub.announce_connection(false);
        Some(dead)
    }

    fn try_connecting(&mut self) {
        match (self.connect)() {
            Some(transport) if self.is_open() => self.adopt(transport),
            Some(transport) => transport.close(),
            None => self.failures += 1,
        }
    }

    fn adopt(&mut self, transport: Box<dyn Transport>) {
        let subscriptions = self.listen(transport.as_ref());
        self.failures = 0;
        self.waiting.drain(..).for_each(|message| transport.send(message));
        self.current = Some(Connection { number: self.connections_made, transport, subscriptions });
        self.hub.announce_connection(true);
    }

    fn listen(&mut self, transport: &dyn Transport) -> [Subscription; 2] {
        self.connections_made += 1;
        let (hub, notices, number) = (self.hub.clone(), self.notices.clone(), self.connections_made);
        let on_message = transport.on_message(Box::new(move |message| hub.deliver(message)));
        // The link has gone when this fails, and with it anyone who would want to know.
        let on_close = transport.on_close(Box::new(move || drop(notices.send(Signal::Lost(number)))));
        [on_message, on_close]
    }
}

/// The first try after a connection is immediate; each failure since moves one step down the list.
fn retry_delay(failures: usize, delays: &[Duration]) -> Duration {
    match failures.min(delays.len()) {
        0 => Duration::ZERO,
        step => delays[step - 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_transport::{MemoryTransport, transport_pair};
    use std::sync::mpsc::RecvTimeoutError;

    const PATIENCE: Duration = Duration::from_secs(5);
    /// Long enough for something wrong to have happened, were it going to.
    const SETTLE: Duration = Duration::from_millis(40);

    /// A server that can be down: each connection made while it is up is handed over, far end first.
    struct Remote {
        up: Arc<AtomicBool>,
        far_ends: Receiver<MemoryTransport>,
        received: Receiver<String>,
        transport: ReconnectingTransport,
    }

    fn remote(up: bool) -> Remote {
        let up = Arc::new(AtomicBool::new(up));
        let (connected, far_ends) = channel();
        let (heard, received) = channel();
        let is_up = Arc::clone(&up);
        let connect = move || {
            if !is_up.load(Ordering::SeqCst) {
                return Err("down");
            }
            let (near, far) = transport_pair();
            let heard = heard.clone();
            far.on_message(Box::new(move |message| heard.send(message.to_owned()).unwrap()));
            connected.send(far).unwrap();
            Ok(Box::new(near) as Box<dyn Transport>)
        };
        let transport = ReconnectingTransport::with_delays(connect, vec![Duration::from_millis(1)]);
        Remote { up, far_ends, received, transport }
    }

    #[derive(Debug, PartialEq)]
    enum Seen {
        Connected(bool),
        Closed,
    }

    fn watch(transport: &ReconnectingTransport) -> Receiver<Seen> {
        let (seen, watched) = channel();
        let closes = seen.clone();
        transport.on_connection(move |connected| drop(seen.send(Seen::Connected(connected))));
        transport.on_close(Box::new(move || drop(closes.send(Seen::Closed))));
        watched
    }

    fn next<T>(from: &Receiver<T>) -> T {
        from.recv_timeout(PATIENCE).unwrap()
    }

    #[test]
    fn opens_a_new_connection_when_one_is_lost_and_says_so_both_ways() {
        let remote = remote(true);
        let seen = watch(&remote.transport);
        remote.transport.open();
        next(&remote.far_ends).close();
        let _second = next(&remote.far_ends);
        let seen: Vec<Seen> = (0..4).map(|_| next(&seen)).collect();
        assert_eq!(seen, [Seen::Connected(true), Seen::Closed, Seen::Connected(false), Seen::Connected(true)]);
    }

    #[test]
    fn holds_what_is_sent_while_disconnected_and_delivers_it_in_order_once_connected() {
        let remote = remote(false);
        let connected = watch(&remote.transport);
        remote.transport.open();
        remote.transport.send("one".into());
        remote.transport.send("two".into());
        assert_eq!(remote.received.recv_timeout(SETTLE), Err(RecvTimeoutError::Timeout));
        remote.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&connected), Seen::Connected(true));
        remote.transport.send("three".into());
        let received: Vec<String> = (0..3).map(|_| next(&remote.received)).collect();
        assert_eq!(received, ["one", "two", "three"]);
    }

    #[test]
    fn keeps_delivering_messages_to_the_same_listener_across_connections() {
        let remote = remote(true);
        let (heard, messages) = channel();
        remote.transport.on_message(Box::new(move |message| heard.send(message.to_owned()).unwrap()));
        let seen = watch(&remote.transport);
        remote.transport.open();
        let first = next(&remote.far_ends);
        assert_eq!(next(&seen), Seen::Connected(true));
        first.send("first".into());
        let (dropped, was_dropped) = channel();
        first.on_close(Box::new(move || dropped.send(()).unwrap()));
        remote.transport.drop_connection();
        next(&was_dropped);
        let since: Vec<Seen> = (0..3).map(|_| next(&seen)).collect();
        assert_eq!(since, [Seen::Closed, Seen::Connected(false), Seen::Connected(true)]);
        next(&remote.far_ends).send("second".into());
        assert_eq!([next(&messages), next(&messages)], ["first", "second"]);
    }

    #[test]
    fn stops_for_good_once_closed() {
        let remote = remote(true);
        let seen = watch(&remote.transport);
        remote.transport.open();
        let far = next(&remote.far_ends);
        assert_eq!(next(&seen), Seen::Connected(true));
        let (hung_up, was_hung_up) = channel();
        far.on_close(Box::new(move || hung_up.send(()).unwrap()));
        remote.transport.close();
        next(&was_hung_up);
        assert!(remote.far_ends.recv_timeout(SETTLE).is_err());
        assert!(seen.try_recv().is_err());
    }

    #[test]
    fn a_call_in_flight_fails_when_the_connection_goes_and_the_next_call_uses_the_new_one() {
        use crate::{CallError, Client};
        use kosmos_contracts::Method;

        struct Ping;
        impl Method for Ping {
            const NAME: &'static str = "ping";
            type Params = ();
            type Result = String;
        }

        let Remote { far_ends, received, transport, .. } = remote(true);
        let transport = Arc::new(transport);
        let client = Client::new(Arc::clone(&transport) as Arc<dyn Transport>);
        transport.open();
        let (results, outcomes) = channel();
        let (first, second) = (results.clone(), results);
        client.call::<Ping>(&(), move |outcome| first.send(outcome).unwrap());
        next(&received);
        next(&far_ends).close();
        assert_eq!(next(&outcomes), Err(CallError::Closed));
        client.call::<Ping>(&(), move |outcome| second.send(outcome).unwrap());
        let request: serde_json::Value = serde_json::from_str(&next(&received)).unwrap();
        next(&far_ends).send(serde_json::json!({ "id": request["id"], "ok": true, "result": "pong" }).to_string());
        assert_eq!(next(&outcomes), Ok("pong".to_owned()));
    }

    #[test]
    fn connects_only_once_opened() {
        let remote = remote(true);
        assert!(remote.far_ends.recv_timeout(SETTLE).is_err());
        remote.transport.open();
        next(&remote.far_ends);
    }

    #[test]
    fn retries_at_once_then_ever_slower_up_to_the_last_delay() {
        let delays: Vec<u128> = (0..8).map(|failures| retry_delay(failures, &RETRY_DELAYS).as_millis()).collect();
        assert_eq!(delays, [0, 250, 500, 1_000, 2_000, 5_000, 5_000, 5_000]);
        assert_eq!(retry_delay(3, &[]), Duration::ZERO);
    }
}
