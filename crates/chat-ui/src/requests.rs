//! What the agent asks of the user: a yes for something it wants to do, asked where it happens,
//! and questions, docked above the composer that answers them.

use std::time::Duration;

use kosmos_app::stores::chat;
use kosmos_app::{Kosmos, Timer};
use kosmos_contracts::{ApprovalIntent, ApprovalOption, ApprovalRequest, ChatRequest, ChatResponse, Question, QuestionOption, QuestionRequest};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, Theme, depth, icons};
use rune::{Color, El, Key, KeyEvent, ScrollSpec, Tx, col, row, text};
use rune_kit::headless;

use crate::chat_layout::code_text;
use crate::question_flow::QuestionFlow;
use crate::view_state::{Advancing, ChatViews, thread_view_state, thread_view_state_mut};

/// A single choice moves on by itself after this long, enough to see what was picked.
const ADVANCE: Duration = Duration::from_millis(200);
const DETAIL_HEIGHT: f32 = 160.0;

/// Refusals first, the plain yes last, where the eye ends up.
fn option_order(intent: ApprovalIntent) -> u8 {
    match intent {
        ApprovalIntent::Deny => 0,
        ApprovalIntent::AllowAlways => 1,
        ApprovalIntent::Allow => 2,
    }
}

fn option_variant(intent: ApprovalIntent) -> ButtonVariant {
    match intent {
        ApprovalIntent::Allow => ButtonVariant::Default,
        ApprovalIntent::AllowAlways => ButtonVariant::Secondary,
        ApprovalIntent::Deny => ButtonVariant::Ghost,
    }
}

fn card(theme: &Theme) -> El {
    depth::surface(col().w_full().gap(space(3.0)).padding(space(3.5)).radius(theme.radius.xl), theme)
}

fn approval_button(thread_id: &str, request_id: &str, option: &ApprovalOption, design: &Design) -> El {
    let (thread, request, chosen) = (thread_id.to_owned(), request_id.to_owned(), option.id.clone());
    let answer = move |state: &mut Kosmos| chat::respond(state, &thread, &request, ChatResponse::Approval { option_id: chosen.clone() });
    let key = format!("{thread_id}/{request_id}/{}", option.id);
    Button::new(option.label.as_str()).key(key).size(ButtonSize::Sm).variant(option_variant(option.intent)).on_press(answer).build(design)
}

fn approval_detail(detail: &str, theme: &Theme) -> El {
    let words = text(detail).font(code_text(theme)).color(theme.foreground).wrap_anywhere().selectable(true);
    depth::well(col().w_full().max_h(DETAIL_HEIGHT).px(space(2.5)).py(space(1.5)).radius(theme.radius.md), theme).scroll(ScrollSpec::default()).child(words)
}

/// Something the agent wants to do and needs a yes for, asked where it happens: in the conversation.
pub fn approval_card(thread_id: &str, request: &ApprovalRequest, design: &Design) -> El {
    let theme = &design.theme;
    let mut options: Vec<&ApprovalOption> = request.options.iter().collect();
    options.sort_by_key(|option| option_order(option.intent));
    let buttons = options.into_iter().map(|option| approval_button(thread_id, &request.id, option, design));
    let title = text(request.title.as_str()).font(medium(theme.text.sm)).color(theme.card_foreground).wrap();
    let detail = request.detail.as_deref().filter(|detail| !detail.is_empty()).map(|detail| approval_detail(detail, theme));
    card(theme).child(title).children(detail).child(row().w_full().flex_wrap().justify_end().gap(space(2.0)).children(buttons))
}

/// The thread's question request, if the agent is asking one.
pub fn pending_question(requests: &[ChatRequest]) -> Option<&QuestionRequest> {
    requests.iter().find_map(|request| match request {
        ChatRequest::Question(question) => Some(question),
        ChatRequest::Approval(_) => None,
    })
}

/// The thread's question request as it stands in the store, with the flow that is answering it.
fn asked<'a>(state: &'a mut Kosmos, thread_id: &str) -> Option<(QuestionRequest, &'a mut QuestionFlow)> {
    let request = pending_question(&state.chats.chats.get(thread_id)?.state.requests)?.clone();
    let flow = &mut thread_view_state_mut(state, thread_id).flow;
    if flow.request_id != request.id {
        *flow = QuestionFlow::starting(&request);
    }
    Some((request, flow))
}

/// Where the user is in the request: the flow kept for it, or one that starts it.
pub fn flow_of(state: &Kosmos, thread_id: &str, request: &QuestionRequest) -> QuestionFlow {
    let kept = thread_view_state(state, thread_id).map(|view| &view.flow).filter(|flow| flow.request_id == request.id);
    kept.cloned().unwrap_or_else(|| QuestionFlow::starting(request))
}

fn respond_if_done(state: &mut Kosmos, thread_id: &str, request_id: &str, response: Option<ChatResponse>) {
    if let Some(response) = response {
        chat::respond(state, thread_id, request_id, response);
    }
}

/// Answers the question with what was typed in the composer, or with what's chosen when nothing was.
pub fn submit_answer(state: &mut Kosmos, thread_id: &str, typed: &str) {
    let Some((request, flow)) = asked(state, thread_id) else { return };
    let response = flow.submit(&request, typed);
    respond_if_done(state, thread_id, &request.id, response);
}

fn advance(state: &mut Kosmos, _tx: &mut Tx) {
    let Some(advancing) = state.features.get_mut::<ChatViews>().advancing.take() else { return };
    let Some((request, flow)) = asked(state, &advancing.thread_id) else { return };
    if request.id != advancing.request_id || flow.index != advancing.index {
        return;
    }
    let response = flow.settle_chosen(&request);
    respond_if_done(state, &advancing.thread_id, &request.id, response);
}

pub fn pick_option(state: &mut Kosmos, tx: &mut Tx, thread_id: &str, label: &str) {
    let Some((request, flow)) = asked(state, thread_id) else { return };
    let Some(question) = flow.question(&request) else { return };
    if !flow.pick(question, label) {
        return;
    }
    let advancing = Advancing { thread_id: thread_id.to_owned(), request_id: request.id.clone(), index: flow.index };
    state.features.get_mut::<ChatViews>().advancing = Some(advancing);
    state.timers.arm(Timer::QuestionAdvance, ADVANCE, advance, tx);
}

fn previous_question(thread_id: String) -> impl Fn(&mut Kosmos) {
    move |state| {
        if let Some((_, flow)) = asked(state, &thread_id) {
            flow.back();
        }
    }
}

/// The option a bare digit picks, if that's what the key is.
fn digit_option<'a>(event: &KeyEvent, question: &'a Question) -> Option<&'a QuestionOption> {
    let Key::Text(typed) = &event.key else { return None };
    let held = event.mods.ctrl || event.mods.cmd || event.mods.alt;
    let number: usize = typed.parse().ok().filter(|number| (1..=9).contains(number) && !held)?;
    question.options.get(number - 1)
}

/// Digits pick an option, unless they're being typed somewhere.
fn pick_by_digit(thread_id: String, question: Question) -> impl Fn(&mut Kosmos, &KeyEvent, &mut Tx) -> bool {
    move |state, event, tx| {
        let Some(option) = digit_option(event, &question).filter(|_| !tx.text_focused()) else { return false };
        pick_option(state, tx, &thread_id, &option.label);
        true
    }
}

/// The question being answered, docked above the composer.
pub fn question_panel(thread_id: &str, request: &QuestionRequest, flow: &QuestionFlow, design: &Design) -> Option<El> {
    let theme = &design.theme;
    let question = flow.question(request)?;
    let back = (flow.index > 0).then(|| {
        Button::icon(&icons::ARROW_LEFT, "Previous question").key(format!("{thread_id}/question/back")).variant(ButtonVariant::Ghost).size(ButtonSize::IconXs).on_press(previous_question(thread_id.to_owned())).build(design)
    });
    let asked = text(question.question.as_str()).font(medium(theme.text.sm)).color(theme.card_foreground).wrap().grow(1.0).min_w(0.0);
    let place = (request.questions.len() > 1).then(|| text(format!("{}/{}", flow.index + 1, request.questions.len())).font(theme.text.xs).color(theme.faint_foreground));
    let head = row().w_full().items_start().gap(space(2.0)).children(back).child(asked).children(place);
    let chosen = flow.chosen(question);
    let choices = question.options.iter().enumerate().map(|(index, option)| choice(thread_id, index + 1, option, chosen.contains(&option.label), design));
    let list = (!question.options.is_empty()).then(|| col().w_full().gap(space(1.0)).role("group").label(question.question.as_str()).children(choices));
    Some(card(theme).key(format!("{thread_id}/question")).key_layer(pick_by_digit(thread_id.to_owned(), question.clone())).child(head).children(list))
}

/// Pressed while it's among the answers so far.
fn choice(thread_id: &str, number: usize, option: &QuestionOption, pressed: bool, design: &Design) -> El {
    let theme = &design.theme;
    let (thread, label) = (thread_id.to_owned(), option.label.clone());
    let digit = (number <= 9).then(|| text(number.to_string()).font(code_text(theme)).color(theme.faint_foreground));
    let ink = if pressed { theme.foreground } else { theme.muted_foreground };
    let name = text(option.label.as_str()).font(theme.text.sm).color(theme.foreground);
    let about = option.description.as_deref().map(|about| text(about).font(theme.text.xs).color(ink).group_color(theme.foreground).truncate());
    let (fill, edge) = if pressed { (theme.accent, theme.primary) } else { (Color::TRANSPARENT, Color::TRANSPARENT) };
    let face = row().key(format!("{thread_id}/question/option-{number}")).w_full().items_baseline().gap(space(2.5)).px(space(2.5)).py(space(1.5)).radius(theme.radius.md);
    let face = face.fill(fill).border(1.0, edge).hover_fill(theme.accent).hover_group().focus_ring(2.0, 0.0, theme.ring).children(digit).child(name).children(about);
    headless::Toggle::new(pressed, face).on_toggle_tx(move |state: &mut Kosmos, tx| pick_option(state, tx, &thread, &label)).build()
}
