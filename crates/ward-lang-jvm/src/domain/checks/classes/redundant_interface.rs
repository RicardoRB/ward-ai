//! An interface that a type lists although another listed interface, or its superclass, already
//! provides. Only types declared in the same file are followed.
use crate::domain::checks::jnodes::{kid, kids, name};
use crate::domain::checks::jsyntax::TYPE_KINDS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPE_LIST: &str = "typeList";
const TYPE: &str = "typeType";
const CLASS: &str = "classDeclaration";

type Supers = BTreeMap<String, BTreeSet<String>>;

/// The finder of the redundant-interface check; the value is the redundant interface.
pub fn redundant_interface() -> FindBoxed {
    Box::new(|root, _| {
        let declarations = visits(root, &|kind| TYPE_KINDS.contains(&kind));
        let mut supers = Supers::new();
        for visit in &declarations {
            supers
                .entry(name(visit.node))
                .or_default()
                .extend(direct(visit.node));
        }
        declarations
            .iter()
            .flat_map(|visit| redundant(visit.node, &supers))
            .collect()
    })
}

fn redundant(declaration: &SyntaxNode, supers: &Supers) -> Vec<Hit> {
    let own = name(declaration);
    let listed = listed(declaration);
    let mut provided = BTreeSet::new();
    if let Some(parent) = superclass(declaration) {
        provided.extend(closure(&parent, supers));
    }
    for other in &listed {
        provided.extend(closure(&simple_name(other), supers));
    }
    listed
        .iter()
        .filter(|ty| {
            let written = simple_name(ty);
            written != own && provided.contains(&written)
        })
        .map(|ty| Hit::with(ty.span, simple_name(ty)))
        .collect()
}

fn direct(declaration: &SyntaxNode) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = superclass(declaration).into_iter().collect();
    names.extend(listed(declaration).iter().map(|ty| simple_name(ty)));
    names
}

fn superclass(declaration: &SyntaxNode) -> Option<String> {
    (declaration.kind == CLASS)
        .then(|| kid(declaration, TYPE).map(simple_name))
        .flatten()
}

fn listed(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    let marker = if declaration.kind == CLASS {
        "'implements'"
    } else {
        "'extends'"
    };
    declaration
        .children
        .windows(2)
        .find(|pair| pair[0].kind == marker && pair[1].kind == TYPE_LIST)
        .map(|pair| kids(&pair[1], TYPE))
        .unwrap_or_default()
}

fn closure(start: &str, supers: &Supers) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut queue: Vec<String> = supers
        .get(start)
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default();
    while let Some(next) = queue.pop() {
        if seen.insert(next.clone()) {
            queue.extend(supers.get(&next).into_iter().flatten().cloned());
        }
    }
    seen
}

fn simple_name(ty: &SyntaxNode) -> String {
    let written = text(ty);
    let bare = written.split('<').next().unwrap_or_default();
    bare.rsplit('.').next().unwrap_or_default().to_owned()
}
