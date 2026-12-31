//! The shared check of a local variable first used far from its declaration, as
//! `VariableDistanceCheck` measures it.
use super::{RuleCheck, UnitViews};
use crate::domain::rule::RuleMatch;
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, ScopeKind, UnitScopes};

const WRAPPERS: [&str; 4] = ["statements", "statements_impl", "stmt", "statementList"];

/// Given the tree and the places of the names of some variables, which of their declarations have to
/// stay where they are.
type Fixed = fn(&SyntaxNode, &[Span]) -> Vec<bool>;

/// Reports a function or block variable first used more than `max` statements after the
/// statement that declares it; `{value}` is its name and `{max}` the limit.
pub struct VariableDistanceCheck {
    max: usize,
    message: String,
    group_uses: bool,
    fixed: Fixed,
}

impl VariableDistanceCheck {
    /// A check with the limit and message of the rule.
    #[must_use]
    pub fn new(max: usize, message: String) -> Self {
        Self { max, message, group_uses: false, fixed: |_, names| vec![false; names.len()] }
    }

    /// The same check with the rules of a language: a statement that declares a variable first
    /// used by the same statement as the checked one is not counted, as no order puts both next
    /// to their use, and a variable that `fixed` accepts has to stay where it is.
    #[must_use]
    pub const fn with_rules(mut self, fixed: Fixed) -> Self {
        self.group_uses = true;
        self.fixed = fixed;
        self
    }
}

impl RuleCheck for VariableDistanceCheck {
    /// Finds nothing: the check reads the scopes.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes();
        let message = self.message.replace("{max}", &self.max.to_string());
        let mut index = Index::default();
        let far: Vec<&Binding> = scopes
            .scopes()
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Block))
            .flat_map(|scope| {
                let uses = FirstUses::of(&scope.bindings, scopes);
                let far: Vec<&Binding> = uses.0.iter().filter(|used| self.is_far(root, &mut index, &uses, used)).map(|used| used.binding).collect();
                index.grouped.clear();
                far
            })
            .collect();
        // asked once, so a language reads what it needs of the file once
        let names: Vec<Span> = far.iter().map(|binding| binding.declaration).collect();
        let mut found: Vec<RuleMatch> = far
            .into_iter()
            .zip((self.fixed)(root, &names))
            .filter(|(_, fixed)| !fixed)
            .map(|(binding, _)| RuleMatch::at(binding.declaration, message.replace("{value}", &binding.name)))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

impl VariableDistanceCheck {
    /// Whether more than `max` statements stand between the variable and its first use.
    fn is_far<'a>(&self, root: &'a SyntaxNode, index: &mut Index<'a>, uses: &FirstUses<'_>, used: &Used<'_>) -> bool {
        let Some(apart) = index.between(root, &used.binding.declaration, &used.read) else {
            return false;
        };
        let between = apart.to - apart.from - 1;
        if between <= self.max || !self.group_uses {
            return between > self.max;
        }
        let grouped = index.grouped.entry(std::ptr::from_ref(apart.target())).or_insert_with(|| apart.declaring(uses));
        let inside = grouped.partition_point(|&at| at < apart.to) - grouped.partition_point(|&at| at <= apart.from);
        between - inside > self.max
    }
}

/// A variable and the first place it is used.
struct Used<'a> {
    binding: &'a Binding,
    read: Span,
}

/// The used variables of one scope, in declaration order.
struct FirstUses<'a>(Vec<Used<'a>>, Vec<(usize, usize)>);

impl<'a> FirstUses<'a> {
    fn of(bindings: &'a [Binding], scopes: &UnitScopes) -> Self {
        let used: Vec<Used<'a>> = bindings
            .iter()
            .filter(|binding| binding.kind == BindingKind::Variable)
            .filter_map(|binding| first_use(binding, scopes).map(|read| Used { binding, read }))
            .collect();
        // by first use: where each variable is used and where it is declared
        let mut by_read: Vec<(usize, usize)> = used.iter().map(|used| (used.read.start_offset(), used.binding.declaration.start_offset())).collect();
        by_read.sort_unstable();
        Self(used, by_read)
    }
}

/// Two statements of one list: the one that declares and the one that reads.
struct Apart<'a> {
    items: Rc<[&'a SyntaxNode]>,
    from: usize,
    to: usize,
}

impl<'a> Apart<'a> {
    fn target(&self) -> &'a SyntaxNode {
        self.items[self.to]
    }

    /// The places in the list of the statements that declare a variable first used by the target.
    fn declaring(&self, uses: &FirstUses<'_>) -> Vec<usize> {
        let target = self.target().span;
        let start = uses.1.partition_point(|&(read, _)| read < target.start_offset());
        let mut found: Vec<usize> = uses.1[start..]
            .iter()
            .take_while(|&&(read, _)| read < target.end_offset())
            .filter_map(|&(_, declared)| position(&self.items, declared))
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// What is worked out once for a file: the statements of each node and, for the scope at hand, the
/// statements that declare what each statement first uses.
#[derive(Default)]
struct Index<'a> {
    items: HashMap<*const SyntaxNode, Rc<[&'a SyntaxNode]>>,
    grouped: HashMap<*const SyntaxNode, Vec<usize>>,
}

impl<'a> Index<'a> {
    /// The statement that declares and the one that reads, in the innermost list that holds both apart.
    fn between(&mut self, root: &'a SyntaxNode, declaration: &Span, read: &Span) -> Option<Apart<'a>> {
        let mut node = root;
        loop {
            let items = Rc::clone(self.items.entry(std::ptr::from_ref(node)).or_insert_with(|| items(node).into()));
            let from = position(&items, declaration.start_offset())?;
            let to = position(&items, read.start_offset())?;
            if from != to {
                return (to > from).then_some(Apart { items, from, to });
            }
            node = items[from];
        }
    }
}

/// The first place the variable is used, a write included: an assignment is its first use.
fn first_use(binding: &Binding, scopes: &UnitScopes) -> Option<Span> {
    let declared = binding.declaration.start_offset();
    scopes.uses_of(binding).iter().map(|usage| usage.span).filter(|span| span.start_offset() != declared).min_by_key(Span::start_offset)
}

fn items(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if WRAPPERS.contains(&child.kind.as_str()) {
            found.extend(items(child));
        } else if !child.kind.contains("comment") {
            found.push(child);
        }
    }
    found
}

/// The item that covers `offset`; the items stand in order and do not overlap.
fn position(items: &[&SyntaxNode], offset: usize) -> Option<usize> {
    let after = items.partition_point(|item| item.span.start_offset() <= offset);
    after.checked_sub(1).filter(|&at| offset < items[at].span.end_offset())
}
