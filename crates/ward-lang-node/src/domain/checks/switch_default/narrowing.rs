//! Where each body first names what a `switch` of the file compares, gathered once for a body
//! however many switches it holds.

use super::{EXPRESSION, subject_of};
use crate::domain::checks::written::syntax::{joined, unwrap};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

/// The first offset of each subject that a body names.
type Places = HashMap<String, usize>;

#[derive(Default)]
pub(super) struct Narrowing {
    /// What the switches of the file compare, as written.
    subjects: OnceCell<HashSet<String>>,
    bodies: RefCell<HashMap<*const SyntaxNode, Rc<Places>>>,
}

impl Narrowing {
    /// Whether `body` names the subject `text` before the offset `before`.
    pub(super) fn named_before(&self, root: &SyntaxNode, body: &SyntaxNode, text: &str, before: usize) -> bool {
        self.places(root, body).get(text).is_some_and(|first| *first < before)
    }

    fn places(&self, root: &SyntaxNode, body: &SyntaxNode) -> Rc<Places> {
        let subjects = self.subjects.get_or_init(|| subjects(root));
        Rc::clone(self.bodies.borrow_mut().entry(std::ptr::from_ref(body)).or_insert_with(|| Rc::new(places(body, subjects))))
    }
}

fn subjects(root: &SyntaxNode) -> HashSet<String> {
    visits(root, &|kind| kind == "switchStatement").into_iter().filter_map(|visit| subject_of(visit.node)).map(|subject| joined(unwrap(subject))).collect()
}

fn places(body: &SyntaxNode, subjects: &HashSet<String>) -> Places {
    let mut found = Places::new();
    for visit in visits(body, &|kind| kind == EXPRESSION) {
        let text = joined(visit.node);
        if subjects.contains(&text) {
            let at = visit.node.span.start_offset();
            found.entry(text).and_modify(|first| *first = (*first).min(at)).or_insert(at);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::Narrowing;
    use std::rc::Rc;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};

    #[test]
    fn a_body_is_read_once_however_many_switches_it_holds() {
        let body = SyntaxNode::leaf("functionDeclaration".to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        let narrowing = Narrowing::default();
        assert!(Rc::ptr_eq(&narrowing.places(&body, &body), &narrowing.places(&body, &body)));
    }
}
