use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kosmos_contracts::{Event, Method, NoParams, ServerInfoMethod};
use kosmos_rpc::{CallError, Client, ReconnectingTransport, Subscription, connect_websocket};
use kosmos_server_link::{RemoteServer, ServerChoice, ServerConnection, ServerLaunch, connect_server};
use rune::{AppHandle, Tx};

use crate::{Kosmos, Timer, stores};

/// A server on another machine is asked this often whether it is still there.
const HEARTBEAT: Duration = Duration::from_secs(20);
/// No answer in this long means the connection died without closing, as after sleep or a change of network.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(8);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Where this client's own data lives and how it starts a server on this machine.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub data_dir: PathBuf,
    pub launch: ServerLaunch,
}

type Deferred = Box<dyn FnOnce(&Client)>;

struct Link {
    client: Client,
    transport: Arc<ReconnectingTransport>,
    /// Whether the server has answered at least once: the next time it does, it is a return.
    reached: bool,
    _listeners: Vec<Subscription>,
}

/// The window's one line to the server. It outlives its connection: a lost one is made again
/// underneath, and calls made before the server is found wait for it.
#[derive(Default)]
pub struct Server {
    handle: Option<AppHandle<Kosmos>>,
    choice: Option<Arc<ServerChoice>>,
    link: Option<Link>,
    waiting: Vec<Deferred>,
}

impl Server {
    /// Asks the server and hands its answer to `then` on the UI thread. Without a window (a test, a
    /// snapshot) nothing is asked.
    pub fn call<M: Method>(&mut self, params: M::Params, then: impl FnOnce(&mut Kosmos, &mut Tx, Result<M::Result, CallError>) + Send + 'static)
    where
        M::Params: 'static,
    {
        let Some(handle) = self.handle.clone() else { return };
        self.with_client(move |client| {
            client.call::<M>(&params, move |result| handle.update(move |state, tx| then(state, tx, result)));
        });
    }

    /// A call whose answer nobody waits for: the server's own events report what came of it.
    pub fn tell<M: Method>(&mut self, params: M::Params)
    where
        M::Params: 'static,
    {
        self.call::<M>(params, |_, _, _| ());
    }

    /// Runs blocking `work` (reading a file, say) off the UI thread and hands what it made to
    /// `then` on it. Without a window nothing runs.
    pub fn off_thread<Made: Send + 'static>(&self, work: impl FnOnce() -> Made + Send + 'static, then: impl FnOnce(&mut Kosmos, &mut Tx, Made) + Send + 'static) {
        let Some(handle) = self.handle.clone() else { return };
        std::thread::spawn(move || {
            let made = work();
            handle.update(move |state, tx| then(state, tx, made));
        });
    }

    /// Wakes the window from another thread, for work that finishes there (an image decoding). None without a window.
    pub fn waker(&self) -> Option<rune::Waker> {
        let handle = self.handle.clone()?;
        Some(Arc::new(move || handle.wake()))
    }

    /// Whether [`choose`] can move the app: a server was found, so there is a choice to change.
    pub fn can_choose(&self) -> bool {
        self.choice.is_some() && self.handle.is_some()
    }

    fn with_client(&mut self, run: impl FnOnce(&Client) + 'static) {
        match &self.link {
            Some(link) => run(&link.client),
            None => self.waiting.push(Box::new(run)),
        }
    }
}

/// What a failed call says to the user.
pub fn call_error_message(error: &CallError) -> String {
    match error {
        CallError::Server(error) => error.message.clone(),
        CallError::Closed => "connection closed".to_owned(),
        CallError::InvalidResult(reason) => reason.clone(),
    }
}

/// Finds the server this window uses, starting one on this machine unless another was chosen.
/// That can take seconds, so it happens off the UI thread; calls made meanwhile wait.
pub fn start(state: &mut Kosmos, handle: AppHandle<Kosmos>, config: ServerConfig) {
    state.server.handle = Some(handle.clone());
    std::thread::spawn(move || {
        let found = open_choice(config);
        handle.update(move |state, tx| found_server(state, tx, found));
    });
}

fn open_choice(config: ServerConfig) -> Result<ServerChoice, String> {
    let ServerConfig { data_dir, launch } = config;
    let local_dir = data_dir.clone();
    ServerChoice::open(data_dir, |name| std::env::var(name).ok(), move || connect_server(&launch, &local_dir))
}

fn found_server(state: &mut Kosmos, tx: &mut Tx, found: Result<ServerChoice, String>) {
    match found {
        Ok(choice) => {
            state.server.choice = Some(Arc::new(choice));
            attach(state, tx);
        }
        Err(reason) => state.connection.failure = Some(reason),
    }
}

/// Opens the line to the chosen server and reads everything from it.
fn attach(state: &mut Kosmos, tx: &mut Tx) {
    let (Some(choice), Some(handle)) = (state.server.choice.clone(), state.server.handle.clone()) else { return };
    let connection = choice.connection();
    let transport = Arc::new(reconnecting(&connection));
    let client = Client::new(transport.clone());
    let mut listeners = stores::listen(&client, &handle);
    listeners.push(transport.on_connection(move |connected| handle.update(move |state, tx| connection_changed(state, tx, connected))));
    transport.open();
    state.server.waiting.drain(..).for_each(|run| run(&client));
    state.server.link = Some(Link { client, transport, reached: false, _listeners: listeners });
    if connection.remote {
        state.timers.arm(Timer::Heartbeat, HEARTBEAT, heartbeat, tx);
    }
    state.connection.connection = Some(connection);
    stores::connection::await_server(state, tx);
    stores::load(state);
}

fn reconnecting(connection: &ServerConnection) -> ReconnectingTransport {
    let url = connection.url.clone();
    ReconnectingTransport::new(move || connect_websocket(&url, CONNECT_TIMEOUT))
}

/// Each time the server is reached again after being lost, every store reads its state anew: the
/// events sent meanwhile never arrived, and it may be a server that restarted.
fn connection_changed(state: &mut Kosmos, tx: &mut Tx, connected: bool) {
    stores::connection::set_connected(state, tx, connected);
    let Some(link) = state.server.link.as_mut() else { return };
    let returned = connected && link.reached;
    link.reached |= connected;
    if returned {
        stores::load(state);
    }
}

fn heartbeat(state: &mut Kosmos, tx: &mut Tx) {
    state.timers.arm(Timer::Heartbeat, HEARTBEAT, heartbeat, tx);
    if !state.connection.connected {
        return;
    }
    state.timers.arm(Timer::HeartbeatSilence, HEARTBEAT_TIMEOUT, give_up_on_connection, tx);
    state.server.call::<ServerInfoMethod>(NoParams {}, |state, tx, _| state.timers.cancel(Timer::HeartbeatSilence, tx));
}

fn give_up_on_connection(state: &mut Kosmos, _tx: &mut Tx) {
    if let Some(link) = &state.server.link {
        link.transport.drop_connection();
    }
}

/// Moves the app to a standing server, or back to this machine with None. `then` hears why it
/// couldn't; once moved, everything the old server said is forgotten and read from the new one.
pub fn choose(state: &mut Kosmos, remote: Option<RemoteServer>, then: impl FnOnce(&mut Kosmos, &mut Tx, Result<(), String>) + Send + 'static) {
    let (Some(choice), Some(handle)) = (state.server.choice.clone(), state.server.handle.clone()) else { return };
    std::thread::spawn(move || {
        let chosen = choice.choose(remote);
        handle.update(move |state, tx| {
            if chosen.is_ok() {
                move_to_chosen_server(state, tx);
            }
            then(state, tx, chosen);
        });
    });
}

fn move_to_chosen_server(state: &mut Kosmos, tx: &mut Tx) {
    if let Some(link) = state.server.link.take() {
        link.client.close();
    }
    state.timers.cancel(Timer::Heartbeat, tx);
    state.timers.cancel(Timer::HeartbeatSilence, tx);
    state.forget_server_state();
    attach(state, tx);
}

/// Subscribes `apply` to an event, run on the UI thread with the state.
pub fn on_event<E: Event>(client: &Client, handle: &AppHandle<Kosmos>, apply: fn(&mut Kosmos, &mut Tx, E::Payload)) -> Subscription {
    let handle = handle.clone();
    client.on::<E>(move |payload| handle.update(move |state, tx| apply(state, tx, payload)))
}
