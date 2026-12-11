use crate::listeners::Listeners;
use crate::subscription::Subscription;
use crate::transport::{CloseListener, MessageListener, Transport};
use mio::{Events, Interest, Poll, Token, Waker};
use rustls::{ClientConfig, RootCertStore};
use std::fmt;
use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::http::Uri;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Connector, Message, WebSocket};

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Why no connection was made. It leaves the address out, which may carry a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectError(String);

impl fmt::Display for ConnectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "could not connect: {}", self.0)
    }
}

impl std::error::Error for ConnectError {}

fn failed(reason: impl fmt::Display) -> ConnectError {
    ConnectError(reason.to_string())
}

/// Opens a transport over a WebSocket, `ws://` or `wss://`, blocking until it is open or `timeout` has passed.
///
/// Its listeners run on the connection's own thread, which also does the reading and the writing.
pub fn connect_websocket(url: &str, timeout: Duration) -> Result<Box<dyn Transport>, ConnectError> {
    let (url, deadline) = (url.to_owned(), Instant::now() + timeout);
    let (opened, outcome) = channel();
    // Looking a name up can't be given a deadline, so the wait for all of it is bounded from here.
    thread::spawn(move || drop(opened.send(handshake(&url, deadline))));
    let socket = outcome.recv_timeout(timeout).map_err(|_| failed("timed out"))??;
    Ok(Box::new(Wire::start(socket).map_err(failed)?))
}

fn handshake(url: &str, deadline: Instant) -> Result<Socket, ConnectError> {
    let request = url.into_client_request().map_err(failed)?;
    let stream = dial(request.uri(), deadline)?;
    let connector = connector(request.uri())?;
    let (socket, _) =
        tungstenite::client_tls_with_config(request, stream, Some(unlimited()), Some(connector)).map_err(failed)?;
    Ok(socket)
}

/// A browser's WebSocket takes a message of any size, and the server was written against one.
fn unlimited() -> WebSocketConfig {
    WebSocketConfig::default().max_message_size(None).max_frame_size(None)
}

fn is_secure(address: &Uri) -> bool {
    address.scheme_str() == Some("wss")
}

fn connector(address: &Uri) -> Result<Connector, ConnectError> {
    if !is_secure(address) {
        return Ok(Connector::Plain);
    }
    static TLS: OnceLock<Result<Arc<ClientConfig>, ConnectError>> = OnceLock::new();
    TLS.get_or_init(tls_config).clone().map(Connector::Rustls)
}

/// The provider is named because rustls refuses to pick one when the build holds more than one.
fn tls_config() -> Result<Arc<ClientConfig>, ConnectError> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(failed)?;
    Ok(Arc::new(builder.with_root_certificates(trusted_roots()).with_no_client_auth()))
}

/// The system's authorities, so a private one installed there is honored, and the bundled ones for a system with none.
fn trusted_roots() -> RootCertStore {
    let mut roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    roots
}

/// A TCP connection to the first of the host's addresses that takes one, set to give up at the deadline.
fn dial(address: &Uri, deadline: Instant) -> Result<TcpStream, ConnectError> {
    let host = address.host().ok_or_else(|| failed("the address names no host"))?;
    let port = address.port_u16().unwrap_or(if is_secure(address) { 443 } else { 80 });
    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
    let mut last = failed("the host has no address");
    for candidate in (unbracketed, port).to_socket_addrs().map_err(failed)? {
        match TcpStream::connect_timeout(&candidate, remaining(deadline)?) {
            Ok(stream) => return prepared(stream, deadline),
            Err(error) => last = failed(error),
        }
    }
    Err(last)
}

fn remaining(deadline: Instant) -> Result<Duration, ConnectError> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() { Err(failed("timed out")) } else { Ok(left) }
}

fn prepared(stream: TcpStream, deadline: Instant) -> Result<TcpStream, ConnectError> {
    let patience = Some(remaining(deadline)?);
    stream.set_read_timeout(patience).map_err(failed)?;
    stream.set_write_timeout(patience).map_err(failed)?;
    // Calls are small and wait on their answers; batching them only adds delay.
    stream.set_nodelay(true).map_err(failed)?;
    Ok(stream)
}

fn tcp_of(socket: &Socket) -> io::Result<&TcpStream> {
    match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => Ok(stream),
        MaybeTlsStream::Rustls(stream) => Ok(&stream.sock),
        _ => Err(io::Error::other("a stream of an unknown kind")),
    }
}

enum Command {
    Send(String),
    Close,
}

const SOCKET: Token = Token(0);
const WAKE: Token = Token(1);

struct WebSocketTransport {
    commands: Sender<Command>,
    waker: Arc<Waker>,
    messages: Listeners<MessageListener>,
    closes: Listeners<CloseListener>,
}

impl WebSocketTransport {
    fn command(&self, command: Command) {
        // Either fails only once the connection's thread has ended, when there is nothing left to tell.
        let _ = self.commands.send(command);
        let _ = self.waker.wake();
    }
}

impl Transport for WebSocketTransport {
    fn send(&self, message: String) {
        self.command(Command::Send(message));
    }

    fn on_message(&self, listener: Box<MessageListener>) -> Subscription {
        self.messages.add(Arc::from(listener))
    }

    fn on_close(&self, listener: Box<CloseListener>) -> Subscription {
        self.closes.add(Arc::from(listener))
    }

    fn close(&self) {
        self.command(Command::Close);
    }
}

impl Drop for WebSocketTransport {
    fn drop(&mut self) {
        self.close();
    }
}

/// The connection is over, by either side or by a fault.
struct Ended;

/// The socket and the one thread that touches it. The thread sleeps until the socket can be read
/// or written or a command wakes it, so a send never waits behind a read.
struct Wire {
    socket: Socket,
    poll: Poll,
    /// The same socket as the one read, held for what it is registered under.
    _registered: mio::net::TcpStream,
    commands: Receiver<Command>,
    messages: Listeners<MessageListener>,
    closes: Listeners<CloseListener>,
}

impl Wire {
    fn start(socket: Socket) -> io::Result<WebSocketTransport> {
        let poll = Poll::new()?;
        let mut registered = registered_clone(&socket)?;
        poll.registry().register(&mut registered, SOCKET, Interest::READABLE | Interest::WRITABLE)?;
        let waker = Arc::new(Waker::new(poll.registry(), WAKE)?);
        let (commands, received) = channel();
        let (messages, closes) = (Listeners::new(), Listeners::new());
        let (heard, ended) = (messages.clone(), closes.clone());
        let wire = Self { socket, poll, _registered: registered, commands: received, messages: heard, closes: ended };
        thread::spawn(move || wire.run());
        Ok(WebSocketTransport { commands, waker, messages, closes })
    }

    fn run(mut self) {
        let mut events = Events::with_capacity(8);
        while self.pump().is_ok() && self.sleep(&mut events).is_ok() {}
        for listener in self.closes.snapshot() {
            listener();
        }
    }

    fn sleep(&mut self, events: &mut Events) -> Result<(), Ended> {
        match self.poll.poll(events, None) {
            Err(error) if error.kind() != io::ErrorKind::Interrupted => Err(Ended),
            _ => Ok(()),
        }
    }

    /// Readiness is reported once per change, so each pass writes and reads until the socket would block.
    fn pump(&mut self) -> Result<(), Ended> {
        self.write_queued()?;
        self.read_available()
    }

    fn write_queued(&mut self) -> Result<(), Ended> {
        loop {
            match self.commands.try_recv() {
                Ok(Command::Send(message)) => unless_blocked(self.socket.write(Message::text(message)))?,
                Ok(Command::Close) | Err(TryRecvError::Disconnected) => return Err(self.hang_up()),
                Err(TryRecvError::Empty) => return unless_blocked(self.socket.flush()),
            }
        }
    }

    fn read_available(&mut self) -> Result<(), Ended> {
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => self.deliver(text.as_str()),
                // Pings and a closing handshake are answered by the socket itself as it reads on.
                Ok(_) => {}
                Err(error) => return unless_blocked(Err(error)),
            }
        }
    }

    fn deliver(&self, message: &str) {
        for listener in self.messages.snapshot() {
            listener(message);
        }
    }

    /// Says goodbye as far as the socket will take it right now; the server learns the rest from the closed socket.
    fn hang_up(&mut self) -> Ended {
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
        Ended
    }
}

/// A second handle on the socket's connection for the poll to watch, with the connection set never to block.
fn registered_clone(socket: &Socket) -> io::Result<mio::net::TcpStream> {
    let stream = tcp_of(socket)?;
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(None)?;
    stream.set_nonblocking(true)?;
    Ok(mio::net::TcpStream::from_std(stream.try_clone()?))
}

/// A socket that would block has taken what it can for now and keeps the rest; it is no fault.
fn unless_blocked(outcome: tungstenite::Result<()>) -> Result<(), Ended> {
    match outcome {
        Err(tungstenite::Error::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
        Err(_) => Err(Ended),
        Ok(()) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const PATIENCE: Duration = Duration::from_secs(5);

    /// A server on a loopback port that echoes each text, hangs up on "bye", and says when a connection ends.
    fn echo_server() -> (String, Receiver<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (ended, endings) = channel();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let ended = ended.clone();
                thread::spawn(move || echo(stream.unwrap(), &ended));
            }
        });
        (url, endings)
    }

    fn echo(stream: TcpStream, ended: &Sender<()>) {
        let mut socket = tungstenite::accept(stream).unwrap();
        loop {
            match socket.read() {
                Ok(Message::Text(text)) if text.as_str() == "bye" => socket.close(None).unwrap(),
                Ok(Message::Text(text)) => socket.send(Message::text(format!("echo: {text}"))).unwrap(),
                Ok(_) => {}
                Err(_) => break,
            }
        }
        ended.send(()).unwrap();
    }

    struct Connected {
        transport: Arc<dyn Transport>,
        messages: Receiver<String>,
        closes: Receiver<()>,
        server_endings: Receiver<()>,
    }

    fn connect() -> Connected {
        let (url, server_endings) = echo_server();
        let transport: Arc<dyn Transport> = Arc::from(connect_websocket(&url, PATIENCE).unwrap());
        let (heard, messages) = channel();
        let (closed, closes) = channel();
        transport.on_message(Box::new(move |message| heard.send(message.to_owned()).unwrap()));
        transport.on_close(Box::new(move || closed.send(()).unwrap()));
        Connected { transport, messages, closes, server_endings }
    }

    #[test]
    fn carries_text_both_ways_whichever_thread_sends_it() {
        let connected = connect();
        connected.transport.send("one".into());
        assert_eq!(connected.messages.recv_timeout(PATIENCE).unwrap(), "echo: one");
        // By now the connection's thread is asleep waiting to read, which a send has to cut short.
        let elsewhere = Arc::clone(&connected.transport);
        thread::spawn(move || elsewhere.send("two".into())).join().unwrap();
        assert_eq!(connected.messages.recv_timeout(PATIENCE).unwrap(), "echo: two");
    }

    #[test]
    fn carries_a_message_larger_than_the_socket_takes_at_once() {
        let connected = connect();
        let large = "k".repeat(8 * 1024 * 1024);
        connected.transport.send(large.clone());
        connected.transport.send("after".into());
        assert_eq!(connected.messages.recv_timeout(PATIENCE).unwrap().len(), "echo: ".len() + large.len());
        assert_eq!(connected.messages.recv_timeout(PATIENCE).unwrap(), "echo: after");
    }

    #[test]
    fn says_when_the_server_hangs_up() {
        let connected = connect();
        connected.transport.send("bye".into());
        connected.closes.recv_timeout(PATIENCE).unwrap();
    }

    #[test]
    fn closes_while_waiting_to_read_and_says_so_once() {
        let connected = connect();
        connected.transport.send("one".into());
        connected.messages.recv_timeout(PATIENCE).unwrap();
        connected.transport.close();
        connected.closes.recv_timeout(PATIENCE).unwrap();
        connected.server_endings.recv_timeout(PATIENCE).unwrap();
        connected.transport.send("into the void".into());
        connected.transport.close();
        assert!(connected.closes.recv_timeout(Duration::from_millis(40)).is_err());
    }

    #[test]
    fn gives_up_on_a_server_that_never_answers_the_handshake() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let asked = Instant::now();
        assert!(connect_websocket(&url, Duration::from_millis(150)).is_err());
        assert!(asked.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn fails_where_nothing_listens() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(connect_websocket(&format!("ws://127.0.0.1:{port}"), PATIENCE).is_err());
    }
}
