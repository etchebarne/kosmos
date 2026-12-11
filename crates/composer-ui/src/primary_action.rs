//! What the composer's one button does, decided from the situation alone.

use kosmos_contracts::FollowUp;

/// What the composer's one button does right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryAction {
    Send,
    Steer,
    Queue,
    Stop,
    Resume,
    Answer,
}

impl From<FollowUp> for PrimaryAction {
    fn from(follow_up: FollowUp) -> Self {
        match follow_up {
            FollowUp::Steer => PrimaryAction::Steer,
            FollowUp::Queue => PrimaryAction::Queue,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComposerSituation {
    /// An agent's question is open, and the composer answers it.
    pub answering: bool,
    pub running: bool,
    /// There's something written or attached.
    pub has_content: bool,
    pub queue_held: bool,
    /// What a message does to the running turn.
    pub follow_up: FollowUp,
}

/// A running turn is stopped unless there's something to say, which steers it or queues behind it.
/// With nothing to say and a queue waiting, the button lets the queue go on.
pub fn primary_action(situation: ComposerSituation) -> PrimaryAction {
    let ComposerSituation { answering, running, has_content, queue_held, follow_up } = situation;
    if answering {
        return PrimaryAction::Answer;
    }
    if running {
        return if has_content { follow_up.into() } else { PrimaryAction::Stop };
    }
    if queue_held && !has_content { PrimaryAction::Resume } else { PrimaryAction::Send }
}

/// The follow-up a message gets: the user's usual one, or the other while the modifier is held.
pub fn follow_up_for(usual: FollowUp, alternate: bool) -> FollowUp {
    match (usual, alternate) {
        (usual, false) => usual,
        (FollowUp::Steer, true) => FollowUp::Queue,
        (FollowUp::Queue, true) => FollowUp::Steer,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionConditions {
    pub blocked: bool,
    pub has_content: bool,
    pub stopping: bool,
    /// An option is chosen or something is typed, so the question has an answer.
    pub answerable: bool,
}

/// Whether the button does anything: a stop can't be asked twice, and nothing is sent empty or while blocked.
pub fn is_enabled(action: PrimaryAction, conditions: ActionConditions) -> bool {
    match action {
        PrimaryAction::Stop => !conditions.stopping,
        PrimaryAction::Answer => conditions.answerable,
        PrimaryAction::Resume => true,
        PrimaryAction::Send | PrimaryAction::Steer | PrimaryAction::Queue => !conditions.blocked && conditions.has_content,
    }
}

/// What the button is called while it does `action`.
pub fn action_label(action: PrimaryAction) -> &'static str {
    match action {
        PrimaryAction::Send => "Send",
        PrimaryAction::Steer => "Steer message",
        PrimaryAction::Queue => "Queue message",
        PrimaryAction::Stop => "Stop",
        PrimaryAction::Resume => "Resume queued messages",
        PrimaryAction::Answer => "Answer",
    }
}

/// What the button says it will do: a question names its own step, and a stop on its way says so.
pub fn button_title(action: PrimaryAction, answer_label: Option<&str>, stopping: bool, compact_first: bool) -> String {
    if action == PrimaryAction::Answer {
        return answer_label.unwrap_or(action_label(action)).to_owned();
    }
    let said = if stopping {
        "Stopping"
    } else if compact_first {
        "Compact and send"
    } else {
        action_label(action)
    };
    said.to_owned()
}

/// What the empty input says: why nothing can be sent, what the question wants, or what typing will do.
pub fn placeholder(blocked: Option<&str>, answer: Option<&str>, hint: Option<&str>, running: bool, follow_up: FollowUp) -> String {
    let usual = match (running, follow_up) {
        (false, _) => "Ask for anything",
        (true, FollowUp::Steer) => "Steer the agent",
        (true, FollowUp::Queue) => "Queue a message",
    };
    blocked.or(answer).or(hint).unwrap_or(usual).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: ComposerSituation = ComposerSituation { answering: false, running: false, has_content: false, queue_held: false, follow_up: FollowUp::Steer };
    const OPEN: ActionConditions = ActionConditions { blocked: false, has_content: true, stopping: false, answerable: true };

    #[test]
    fn an_idle_thread_sends() {
        assert_eq!(primary_action(IDLE), PrimaryAction::Send);
        assert_eq!(primary_action(ComposerSituation { has_content: true, ..IDLE }), PrimaryAction::Send);
    }

    #[test]
    fn a_running_turn_is_stopped_until_there_is_something_to_say() {
        let running = ComposerSituation { running: true, ..IDLE };
        assert_eq!(primary_action(running), PrimaryAction::Stop);
        assert_eq!(primary_action(ComposerSituation { has_content: true, ..running }), PrimaryAction::Steer);
        assert_eq!(primary_action(ComposerSituation { has_content: true, follow_up: FollowUp::Queue, ..running }), PrimaryAction::Queue);
    }

    #[test]
    fn a_held_queue_resumes_only_from_an_empty_composer() {
        let held = ComposerSituation { queue_held: true, ..IDLE };
        assert_eq!(primary_action(held), PrimaryAction::Resume);
        assert_eq!(primary_action(ComposerSituation { has_content: true, ..held }), PrimaryAction::Send);
    }

    #[test]
    fn a_running_turn_comes_before_a_held_queue() {
        let both = ComposerSituation { running: true, queue_held: true, ..IDLE };
        assert_eq!(primary_action(both), PrimaryAction::Stop);
    }

    #[test]
    fn an_open_question_is_answered_whatever_else_is_going_on() {
        let asked = ComposerSituation { answering: true, running: true, has_content: true, queue_held: true, ..IDLE };
        assert_eq!(primary_action(asked), PrimaryAction::Answer);
        assert_eq!(primary_action(ComposerSituation { answering: true, ..IDLE }), PrimaryAction::Answer);
    }

    #[test]
    fn the_modifier_flips_the_usual_follow_up() {
        assert_eq!(follow_up_for(FollowUp::Steer, false), FollowUp::Steer);
        assert_eq!(follow_up_for(FollowUp::Steer, true), FollowUp::Queue);
        assert_eq!(follow_up_for(FollowUp::Queue, false), FollowUp::Queue);
        assert_eq!(follow_up_for(FollowUp::Queue, true), FollowUp::Steer);
    }

    #[test]
    fn a_stop_is_asked_once() {
        assert!(is_enabled(PrimaryAction::Stop, ActionConditions { has_content: false, ..OPEN }));
        assert!(!is_enabled(PrimaryAction::Stop, ActionConditions { stopping: true, ..OPEN }));
    }

    #[test]
    fn a_message_needs_content_and_nothing_blocking_it() {
        for action in [PrimaryAction::Send, PrimaryAction::Steer, PrimaryAction::Queue] {
            assert!(is_enabled(action, OPEN));
            assert!(!is_enabled(action, ActionConditions { has_content: false, ..OPEN }));
            assert!(!is_enabled(action, ActionConditions { blocked: true, ..OPEN }));
        }
    }

    #[test]
    fn resuming_is_always_possible_and_answering_needs_an_answer() {
        assert!(is_enabled(PrimaryAction::Resume, ActionConditions { blocked: true, has_content: false, stopping: true, answerable: false }));
        assert!(is_enabled(PrimaryAction::Answer, ActionConditions { blocked: true, has_content: false, ..OPEN }));
        assert!(!is_enabled(PrimaryAction::Answer, ActionConditions { answerable: false, ..OPEN }));
    }

    #[test]
    fn the_button_is_named_for_what_it_will_do() {
        assert_eq!(button_title(PrimaryAction::Send, None, false, false), "Send");
        assert_eq!(button_title(PrimaryAction::Send, None, false, true), "Compact and send");
        assert_eq!(button_title(PrimaryAction::Stop, None, true, false), "Stopping");
        assert_eq!(button_title(PrimaryAction::Queue, None, false, false), "Queue message");
        assert_eq!(button_title(PrimaryAction::Resume, None, false, false), "Resume queued messages");
    }

    #[test]
    fn an_answer_takes_the_questions_own_label() {
        assert_eq!(button_title(PrimaryAction::Answer, Some("Next question"), true, true), "Next question");
        assert_eq!(button_title(PrimaryAction::Answer, None, false, false), "Answer");
    }

    #[test]
    fn the_placeholder_says_the_most_pressing_thing() {
        assert_eq!(placeholder(None, None, None, false, FollowUp::Steer), "Ask for anything");
        assert_eq!(placeholder(None, None, None, true, FollowUp::Steer), "Steer the agent");
        assert_eq!(placeholder(None, None, None, true, FollowUp::Queue), "Queue a message");
        assert_eq!(placeholder(None, None, Some("Describe the bug"), true, FollowUp::Queue), "Describe the bug");
        assert_eq!(placeholder(None, Some("Type your own answer"), Some("hint"), false, FollowUp::Steer), "Type your own answer");
        assert_eq!(placeholder(Some("Claude isn't signed in"), Some("answer"), Some("hint"), false, FollowUp::Steer), "Claude isn't signed in");
    }
}
