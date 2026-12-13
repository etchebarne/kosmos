//! Names the Kosmos server this app uses: one kept running on another machine, or the one on this
//! computer. A change is checked first; once it holds, the whole app moves to the new server.

use kosmos_app::stores::connection::server_host;
use kosmos_app::{Kosmos, server};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant, Input};
use kosmos_design::typography::medium;
use kosmos_design::spacing::space;
use kosmos_design::{Design, Theme, icons};
use kosmos_server_link::RemoteServer;
use rune::{El, TextEdit, Tx, col, row, text};


#[derive(Default)]
pub struct ServerForm {
    pub address: TextEdit,
    pub token: TextEdit,
    pub token_shown: bool,
    /// A move is being checked; the buttons wait without changing size or words.
    pub busy: bool,
    /// Why the last move didn't hold.
    pub refusal: Option<String>,
}

impl ServerForm {
    /// The server the fields name, once both are filled in.
    fn named(&self) -> Option<RemoteServer> {
        let (address, token) = (self.address.text.trim(), self.token.text.trim());
        (!address.is_empty() && !token.is_empty()).then(|| RemoteServer { address: self.address.text.clone(), token: self.token.text.clone() })
    }
}

/// Where the app is connected, as a sentence.
pub fn connected_to(state: &Kosmos) -> String {
    match &state.connection.connection {
        Some(connection) if connection.remote => format!("Using the server at {}.", server_host(connection)),
        _ => "Using the server on this computer.".to_owned(),
    }
}

fn connect(state: &mut Kosmos, _: &mut Tx) {
    let form = state.features.get_mut::<ServerForm>();
    if form.busy {
        return;
    }
    if let Some(remote) = form.named() {
        move_to(state, Some(remote));
    }
}

/// Asks to move to `remote`, or back to this computer with None. The answer comes later: a refusal
/// to show, or a whole new app state on the server moved to.
fn move_to(state: &mut Kosmos, remote: Option<RemoteServer>) {
    if !state.server.can_choose() {
        return;
    }
    let form = state.features.get_mut::<ServerForm>();
    form.busy = true;
    form.refusal = None;
    server::choose(state, remote, |state, _, moved| settle(state, moved));
}

fn settle(state: &mut Kosmos, moved: Result<(), String>) {
    let form = state.features.get_mut::<ServerForm>();
    form.busy = false;
    form.refusal = moved.err();
}

/// `beside` is another way out, set before Connect.
pub fn server_form(state: &Kosmos, beside: Option<El>, design: &Design) -> El {
    let theme = &design.theme;
    let fallback = ServerForm::default();
    let form = state.features.get::<ServerForm>().unwrap_or(&fallback);
    let connect_button = Button::new("Connect").key("server-connect").disabled(form.busy || form.named().is_none()).on_press(connect).build(design);
    col()
        .key("server-form")
        .w_full()
        .gap(space(3.0))
        .child(labelled("Address", address_input(form, design), theme))
        .child(labelled("Token", token_input(form, design), theme))
        .child(row().w_full().justify_end().gap(space(2.0)).children(beside).child(connect_button))
        .children(form.refusal.as_deref().map(|refusal| refusal_line(refusal, theme)))
}

fn labelled(label: &str, input: El, theme: &Theme) -> El {
    col().gap(space(1.5)).child(text(label).font(medium(theme.text.sm)).color(theme.foreground)).child(input)
}

/// The way back from a remote server; None while already on this computer.
pub fn use_this_computer(state: &Kosmos, design: &Design) -> Option<El> {
    let remote = state.connection.connection.as_ref().is_some_and(|connection| connection.remote);
    let busy = state.features.get::<ServerForm>().is_some_and(|form| form.busy);
    remote.then(|| {
        Button::new("Use this computer")
            .key("server-use-this-computer")
            .variant(ButtonVariant::Secondary)
            .disabled(busy)
            .on_press(|state: &mut Kosmos| move_to(state, None))
            .build(design)
    })
}

fn address_input(form: &ServerForm, design: &Design) -> El {
    Input::new(&form.address)
        .label("Address")
        .placeholder("home.example.com or 100.64.0.7:7717")
        .with(|field| field.spellcheck(false).width(None))
        .on_edit(|state: &mut Kosmos| &mut state.features.get_mut::<ServerForm>().address)
        .on_submit(connect)
        .build(design)
        .key("server-address")
}

fn token_input(form: &ServerForm, design: &Design) -> El {
    let shown = form.token_shown;
    let (glyph, name) = if shown { (&icons::EYE_OFF, "Hide token") } else { (&icons::EYE, "Show token") };
    let toggle = Button::icon(glyph, name)
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::IconXs)
        .key("server-token-toggle")
        .on_press(|state: &mut Kosmos| {
            let form = state.features.get_mut::<ServerForm>();
            form.token_shown = !form.token_shown;
        })
        .build(design);
    Input::new(&form.token)
        .label("Token")
        .placeholder("From server-token in the server's data folder")
        .with(move |field| field.secure().revealed(shown).width(None).trailing(toggle))
        .on_edit(|state: &mut Kosmos| &mut state.features.get_mut::<ServerForm>().token)
        .on_submit(connect)
        .build(design)
        .key("server-token")
}

fn refusal_line(refusal: &str, theme: &Theme) -> El {
    text(refusal).key("server-refusal").font(theme.text.sm).color(theme.destructive_foreground).wrap().w_full().role("alert")
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_server_link::ServerConnection;

    fn form(address: &str, token: &str) -> ServerForm {
        ServerForm { address: TextEdit::new(address), token: TextEdit::new(token), ..ServerForm::default() }
    }

    #[test]
    fn a_server_is_named_only_once_both_fields_are_filled_in() {
        assert_eq!(form("", "secret").named(), None);
        assert_eq!(form("box.example", "  ").named(), None);
        assert_eq!(form("box.example", "secret").named(), Some(RemoteServer { address: "box.example".into(), token: "secret".into() }));
    }

    #[test]
    fn the_status_says_which_server_without_its_token() {
        let mut state = Kosmos::default();
        assert_eq!(connected_to(&state), "Using the server on this computer.");
        state.connection.connection = Some(ServerConnection { url: "wss://box.example:7717/?token=secret".into(), remote: true });
        assert_eq!(connected_to(&state), "Using the server at box.example:7717.");
        state.connection.connection = Some(ServerConnection { url: "ws://127.0.0.1:4100/?token=secret".into(), remote: false });
        assert_eq!(connected_to(&state), "Using the server on this computer.");
    }

    #[test]
    fn a_refused_move_frees_the_form_and_says_why() {
        let mut state = Kosmos::default();
        state.features.get_mut::<ServerForm>().busy = true;
        settle(&mut state, Err("No Kosmos server answered at box.example.".into()));
        let form = state.features.get::<ServerForm>().expect("the form was written");
        assert!(!form.busy);
        assert_eq!(form.refusal.as_deref(), Some("No Kosmos server answered at box.example."));
    }

    #[test]
    fn a_move_that_held_clears_the_last_refusal() {
        let mut state = Kosmos::default();
        state.features.get_mut::<ServerForm>().refusal = Some("refused".into());
        settle(&mut state, Ok(()));
        assert_eq!(state.features.get::<ServerForm>().and_then(|form| form.refusal.clone()), None);
    }

    #[test]
    fn without_a_server_to_leave_nothing_is_left_waiting() {
        let mut state = Kosmos::default();
        move_to(&mut state, None);
        assert!(!state.features.get::<ServerForm>().is_some_and(|form| form.busy));
    }
}
