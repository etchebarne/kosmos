//! Up and Down step through what the user already sent, the way a shell does.

use crate::prompt_editor::CaretContext;

/// The prompt last brought back, and where it sits among the earlier ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recalled {
    pub index: usize,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
}

pub struct HistoryKey<'a> {
    pub step: Step,
    /// Alt, Ctrl, the logo key or Shift is held, which makes the arrow something else.
    pub modified: bool,
    /// The user's earlier messages, oldest first.
    pub prompts: &'a [String],
    pub text: &'a str,
    /// False while the draft holds more than text, which recalling a prompt would silently drop.
    pub enabled: bool,
    /// Where the caret is in the message; None while it isn't there.
    pub caret: Option<&'a CaretContext>,
}

/// The text the key brings back, when it is history's to take: only from an empty composer or an
/// untouched recalled prompt, and only when the caret has no line left to move to.
pub fn recall(recalled: &mut Option<Recalled>, key: HistoryKey<'_>) -> Option<String> {
    if key.modified || !key.enabled {
        return None;
    }
    let current = recalled.as_ref().filter(|recalled| recalled.text == key.text).map(|recalled| recalled.index);
    if !key.text.is_empty() && current.is_none() {
        return None;
    }
    let up = key.step == Step::Up;
    if !caret_on_edge_line(key.caret, up) {
        return None;
    }
    let index = stepped(current, key.prompts.len(), up)?;
    let prompt = key.prompts.get(index).cloned().unwrap_or_default();
    *recalled = (index < key.prompts.len()).then(|| Recalled { index, text: prompt.clone() });
    Some(prompt)
}

/// Where the step lands: Up from nothing recalled is the latest prompt, and Down goes nowhere from there.
fn stepped(current: Option<usize>, count: usize, up: bool) -> Option<usize> {
    match (current, up) {
        (Some(index), true) => index.checked_sub(1),
        (Some(index), false) => Some(index + 1),
        (None, true) => count.checked_sub(1),
        (None, false) => None,
    }
}

fn caret_on_edge_line(caret: Option<&CaretContext>, first: bool) -> bool {
    let Some(caret) = caret.filter(|caret| caret.collapsed) else { return false };
    !(if first { &caret.before } else { &caret.after }).contains('\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompts() -> Vec<String> {
        vec!["first".into(), "second".into(), "third".into()]
    }

    fn caret(before: &str, after: &str) -> CaretContext {
        CaretContext { before: before.into(), after: after.into(), collapsed: true }
    }

    struct Composer {
        recalled: Option<Recalled>,
        text: String,
        prompts: Vec<String>,
    }

    impl Composer {
        fn new() -> Composer {
            Composer { recalled: None, text: String::new(), prompts: prompts() }
        }

        /// Presses the key with the caret at the end of the text, as it is after a recall.
        fn press(&mut self, step: Step) -> bool {
            let at_end = caret(&self.text, "");
            self.press_at(step, Some(&at_end))
        }

        fn press_at(&mut self, step: Step, caret: Option<&CaretContext>) -> bool {
            let key = HistoryKey { step, modified: false, prompts: &self.prompts, text: &self.text, enabled: true, caret };
            match recall(&mut self.recalled, key) {
                Some(text) => {
                    self.text = text;
                    true
                }
                None => false,
            }
        }
    }

    #[test]
    fn up_walks_back_from_the_latest_and_stops_at_the_oldest() {
        let mut composer = Composer::new();
        assert!(composer.press(Step::Up));
        assert_eq!(composer.text, "third");
        assert!(composer.press(Step::Up));
        assert!(composer.press(Step::Up));
        assert_eq!(composer.text, "first");
        assert!(!composer.press(Step::Up));
        assert_eq!(composer.text, "first");
    }

    #[test]
    fn down_walks_forward_and_past_the_latest_empties_the_composer() {
        let mut composer = Composer::new();
        composer.press(Step::Up);
        composer.press(Step::Up);
        assert!(composer.press(Step::Down));
        assert_eq!(composer.text, "third");
        assert!(composer.press(Step::Down));
        assert_eq!(composer.text, "");
        assert_eq!(composer.recalled, None);
        assert!(!composer.press(Step::Down));
    }

    #[test]
    fn down_from_an_empty_composer_is_not_history() {
        assert!(!Composer::new().press(Step::Down));
    }

    #[test]
    fn nothing_sent_yet_means_nothing_to_recall() {
        let mut composer = Composer { prompts: Vec::new(), ..Composer::new() };
        assert!(!composer.press(Step::Up));
    }

    #[test]
    fn typed_text_is_never_replaced() {
        let mut composer = Composer { text: "half a thought".into(), ..Composer::new() };
        assert!(!composer.press(Step::Up));
        assert_eq!(composer.text, "half a thought");
    }

    #[test]
    fn an_edited_recalled_prompt_is_the_users_again() {
        let mut composer = Composer::new();
        composer.press(Step::Up);
        composer.text.push_str(" and more");
        assert!(!composer.press(Step::Up));
        assert!(!composer.press(Step::Down));
    }

    #[test]
    fn a_recalled_prompt_typed_back_to_itself_still_steps() {
        let mut composer = Composer::new();
        composer.press(Step::Up);
        composer.text = "third".into();
        assert!(composer.press(Step::Up));
        assert_eq!(composer.text, "second");
    }

    #[test]
    fn the_caret_moves_through_a_recalled_prompts_lines_first() {
        let mut composer = Composer { prompts: vec!["one\ntwo".into(), "last".into()], ..Composer::new() };
        composer.press(Step::Up);
        composer.press(Step::Up);
        assert_eq!(composer.text, "one\ntwo");
        assert!(!composer.press_at(Step::Up, Some(&caret("one\ntwo", ""))));
        assert!(composer.press_at(Step::Down, Some(&caret("one\ntwo", ""))));
        assert_eq!(composer.text, "last");
        composer.press(Step::Up);
        assert!(!composer.press_at(Step::Down, Some(&caret("on", "e\ntwo"))));
    }

    #[test]
    fn a_selection_or_an_unfocused_editor_keeps_the_arrows() {
        let mut composer = Composer::new();
        assert!(!composer.press_at(Step::Up, None));
        let selection = CaretContext { before: String::new(), after: String::new(), collapsed: false };
        assert!(!composer.press_at(Step::Up, Some(&selection)));
    }

    #[test]
    fn a_modified_arrow_or_a_draft_with_attachments_is_left_alone() {
        let mut recalled = None;
        let at_start = caret("", "");
        let prompts = ["only".to_owned()];
        let key = |modified, enabled| HistoryKey { step: Step::Up, modified, prompts: &prompts, text: "", enabled, caret: Some(&at_start) };
        assert_eq!(recall(&mut recalled, key(true, true)), None);
        assert_eq!(recall(&mut recalled, key(false, false)), None);
        assert_eq!(recall(&mut recalled, key(false, true)), Some("only".into()));
    }
}
