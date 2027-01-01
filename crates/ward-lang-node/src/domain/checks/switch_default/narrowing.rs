//! Where each body first names what a `switch` of the file compares, gathered once for a body
//! however many switches it holds. A name counts for a switch only where the function that names it
//! is around the switch: what a sibling function does narrows nothing there.

use super::{EXPRESSION, guards, subject_of};
use crate::domain::checks::written::syntax::{joined, unwrap};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::ScopeKind;
use ward_analysis_engine::domain::check::{ScopeView, visits};

/// Where a node is, by its first and last offset.
type Extent = (usize, usize);

/// The first offset of each subject that a body names, by the function inside the body that names
/// it, none for the statements of the body itself.
type Places = HashMap<String, HashMap<Option<Extent>, usize>>;

fn extent(node: &SyntaxNode) -> Extent {
    (node.span.start_offset(), node.span.end_offset())
}

#[derive(Default)]
pub(super) struct Narrowing {
    /// What the switches of the file compare, as written.
    subjects: OnceCell<Subjects>,
    scopes: OnceCell<Scoped>,
    bodies: RefCell<HashMap<*const SyntaxNode, Rc<Places>>>,
}

#[derive(Default)]
struct Subjects {
    /// The subjects as written.
    names: HashSet<String>,
    /// The objects that member subjects are read through.
    objects: HashSet<String>,
}

/// Before the object that a call in a condition gets, which no subject starts with.
const GUARDED: char = '?';

/// What the scope analysis of the file says a mention is read with.
#[derive(Default)]
struct Scoped {
    /// Where the functions are.
    functions: HashSet<Extent>,
    /// Where names are declared: a pattern writes one like an expression.
    declarations: HashSet<usize>,
}

/// One `switch` and the body whose statements before it may narrow what it compares.
pub(super) struct Asked<'a> {
    pub root: &'a SyntaxNode,
    pub view: Option<&'a ScopeView>,
    pub body: &'a SyntaxNode,
    pub switch: &'a SyntaxNode,
    /// The nodes around the switch.
    pub ancestors: &'a [&'a SyntaxNode],
}

impl Narrowing {
    /// Whether the body names `subject` before the switch, or gives its object to a call in a
    /// condition, in a function around the switch.
    pub(super) fn named_before(&self, asked: &Asked, subject: &SyntaxNode) -> bool {
        let places = self.places(asked.root, asked.view, asked.body);
        let guarded = guards::objects(subject).into_iter().map(|object| format!("{GUARDED}{object}"));
        std::iter::once(joined(subject)).chain(guarded).any(|text| places.get(&text).is_some_and(|named| around(asked, named)))
    }

    fn places(&self, root: &SyntaxNode, view: Option<&ScopeView>, body: &SyntaxNode) -> Rc<Places> {
        let subjects = self.subjects.get_or_init(|| subjects(root));
        let scopes = self.scopes.get_or_init(|| view.map(scoped).unwrap_or_default());
        Rc::clone(self.bodies.borrow_mut().entry(std::ptr::from_ref(body)).or_insert_with(|| Rc::new(places(body, subjects, scopes))))
    }
}

/// Whether one of the places `named` is before the switch and in a function around it.
fn around(asked: &Asked, named: &HashMap<Option<Extent>, usize>) -> bool {
    let before = asked.switch.span.start_offset();
    let functions = asked.ancestors.iter().map(|node| Some(extent(node))).chain([None]);
    functions.into_iter().any(|function| named.get(&function).is_some_and(|first| *first < before))
}

fn subjects(root: &SyntaxNode) -> Subjects {
    let mut found = Subjects::default();
    let switches = visits(root, &|kind| kind == "switchStatement").into_iter();
    for subject in switches.filter_map(|visit| subject_of(visit.node)).map(unwrap) {
        found.names.insert(joined(subject));
        found.objects.extend(guards::objects(subject));
    }
    found
}

fn scoped(view: &ScopeView) -> Scoped {
    let scopes = view.scopes().scopes().iter();
    let functions = scopes.filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda));
    let functions = functions.map(|scope| (scope.span.start_offset(), scope.span.end_offset())).collect();
    let declarations = view.scopes().bindings().iter().map(|binding| binding.declaration.start_offset()).collect();
    Scoped { functions, declarations }
}

fn places(body: &SyntaxNode, subjects: &Subjects, scopes: &Scoped) -> Places {
    let mut found = Places::new();
    for visit in visits(body, &|kind| kind == EXPRESSION) {
        let mut texts = Vec::new();
        let text = joined(visit.node);
        if subjects.names.contains(&text) && !scopes.declarations.contains(&visit.node.span.start_offset()) {
            texts.push(text);
        }
        let mut given = guards::given(visit.node);
        given.retain(|object| subjects.objects.contains(object));
        if !given.is_empty() && guards::in_a_condition(visit.node, &visit.ancestors) {
            texts.extend(given.into_iter().map(|object| format!("{GUARDED}{object}")));
        }
        if texts.is_empty() {
            continue;
        }
        let function = visit.ancestors.iter().rev().map(|node| extent(node)).find(|at| scopes.functions.contains(at));
        let at = visit.node.span.start_offset();
        for text in texts {
            let first = found.entry(text).or_default().entry(function).or_insert(at);
            *first = (*first).min(at);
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
        assert!(Rc::ptr_eq(&narrowing.places(&body, None, &body), &narrowing.places(&body, None, &body)));
    }
}
