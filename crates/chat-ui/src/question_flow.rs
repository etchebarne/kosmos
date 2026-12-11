//! Answering an agent's questions one at a time; what's typed in the composer is the answer nobody offered.

use std::collections::BTreeMap;

use kosmos_contracts::{ChatResponse, Question, QuestionRequest};

/// Where the user is in a request's questions, and what they've chosen so far.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct QuestionFlow {
    /// The request these answers belong to; another request starts over.
    pub request_id: String,
    pub index: usize,
    answers: BTreeMap<String, Vec<String>>,
}

impl QuestionFlow {
    pub fn starting(request: &QuestionRequest) -> QuestionFlow {
        QuestionFlow { request_id: request.id.clone(), ..QuestionFlow::default() }
    }

    /// The question being answered; the last one if the request has fewer than it had.
    pub fn question<'a>(&self, request: &'a QuestionRequest) -> Option<&'a Question> {
        request.questions.get(self.index).or(request.questions.last())
    }

    pub fn chosen(&self, question: &Question) -> &[String] {
        self.answers.get(&question.id).map(Vec::as_slice).unwrap_or_default()
    }

    /// Chooses the option, or takes it back. True when the choice is the whole answer, which
    /// moves on by itself once it has been seen.
    pub fn pick(&mut self, question: &Question, label: &str) -> bool {
        let picked = toggled(self.chosen(question), label, question.multi_select);
        let settles = !question.multi_select && !picked.is_empty();
        self.answers.insert(question.id.clone(), picked);
        settles
    }

    pub fn back(&mut self) {
        self.index = self.index.saturating_sub(1);
    }

    /// Answers the question with what was typed, or with what's chosen when nothing was.
    pub fn submit(&mut self, request: &QuestionRequest, typed: &str) -> Option<ChatResponse> {
        let question = self.question(request)?;
        let answer = match typed {
            "" => self.chosen(question).to_vec(),
            typed if question.multi_select => [self.chosen(question), &[typed.to_owned()]].concat(),
            typed => vec![typed.to_owned()],
        };
        self.settle(request, answer)
    }

    /// Takes the question's chosen options as its answer.
    pub fn settle_chosen(&mut self, request: &QuestionRequest) -> Option<ChatResponse> {
        let chosen = self.chosen(self.question(request)?).to_vec();
        self.settle(request, chosen)
    }

    /// Keeps the answer and moves to the next question; after the last, the response to send.
    fn settle(&mut self, request: &QuestionRequest, answer: Vec<String>) -> Option<ChatResponse> {
        let question = self.question(request)?;
        if answer.is_empty() {
            return None;
        }
        self.answers.insert(question.id.clone(), answer);
        if self.index + 1 < request.questions.len() {
            self.index += 1;
            return None;
        }
        Some(ChatResponse::Question { answers: self.answers.clone() })
    }
}

fn toggled(current: &[String], label: &str, multi_select: bool) -> Vec<String> {
    if current.iter().any(|existing| existing == label) {
        return current.iter().filter(|existing| *existing != label).cloned().collect();
    }
    if multi_select { [current, &[label.to_owned()]].concat() } else { vec![label.to_owned()] }
}
