use std::collections::BTreeMap;

use kosmos_chat::question_flow::QuestionFlow;
use kosmos_contracts::{ChatResponse, Question, QuestionOption, QuestionRequest};

fn question(id: &str, options: &[&str], multi_select: bool) -> Question {
    let options = options.iter().map(|label| QuestionOption { label: (*label).into(), description: None }).collect();
    Question { id: id.into(), header: None, question: format!("{id}?"), options, multi_select }
}

fn request(questions: Vec<Question>) -> QuestionRequest {
    QuestionRequest { id: "request".into(), questions }
}

fn answers(pairs: &[(&str, &[&str])]) -> Option<ChatResponse> {
    let answers: BTreeMap<String, Vec<String>> = pairs.iter().map(|(id, values)| ((*id).to_owned(), values.iter().map(|value| (*value).to_owned()).collect())).collect();
    Some(ChatResponse::Question { answers })
}

#[test]
fn a_single_choice_is_the_whole_answer_and_picking_it_again_takes_it_back() {
    let asked = request(vec![question("color", &["red", "blue"], false)]);
    let mut flow = QuestionFlow::starting(&asked);
    assert!(flow.pick(&asked.questions[0], "red"));
    assert!(flow.pick(&asked.questions[0], "blue"));
    assert_eq!(flow.chosen(&asked.questions[0]), ["blue"]);
    assert!(!flow.pick(&asked.questions[0], "blue"));
    assert!(flow.chosen(&asked.questions[0]).is_empty());
    assert_eq!(flow.settle_chosen(&asked), None);
}

#[test]
fn each_answer_moves_to_the_next_question_and_the_last_one_sends_them_all() {
    let asked = request(vec![question("color", &["red", "blue"], false), question("size", &["s", "m"], false)]);
    let mut flow = QuestionFlow::starting(&asked);
    flow.pick(&asked.questions[0], "red");
    assert_eq!(flow.settle_chosen(&asked), None);
    assert_eq!(flow.index, 1);
    flow.back();
    flow.back();
    assert_eq!((flow.index, flow.chosen(&asked.questions[0])), (0, ["red".to_owned()].as_slice()));
    assert_eq!(flow.submit(&asked, ""), None);
    assert_eq!(flow.submit(&asked, "xl"), answers(&[("color", &["red"]), ("size", &["xl"])]));
}

#[test]
fn several_choices_wait_to_be_submitted_and_what_is_typed_joins_them() {
    let asked = request(vec![question("tools", &["git", "cargo"], true)]);
    let mut flow = QuestionFlow::starting(&asked);
    assert!(!flow.pick(&asked.questions[0], "git"));
    assert!(!flow.pick(&asked.questions[0], "cargo"));
    assert_eq!(flow.clone().submit(&asked, ""), answers(&[("tools", &["git", "cargo"])]));
    assert_eq!(flow.submit(&asked, "pnpm"), answers(&[("tools", &["git", "cargo", "pnpm"])]));
}

#[test]
fn nothing_chosen_and_nothing_typed_answers_nothing() {
    let asked = request(vec![question("color", &["red"], false)]);
    assert_eq!(QuestionFlow::starting(&asked).submit(&asked, ""), None);
    assert_eq!(QuestionFlow::starting(&asked).submit(&asked, "green"), answers(&[("color", &["green"])]));
}
