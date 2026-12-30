//! A regular expression literal that a function builds again at each call, where one built once
//! would do the same. A global or sticky expression keeps the position where `exec` and `test` left
//! it, so sharing it changes what they find; `match`, `replace` and their kin start at the beginning
//! each time, so a global expression that only they take is reported.

use super::support::{leaf_texts, nodes_of};
use crate::domain::syntax::{leaf_text, leaves};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The methods of a string that carry no position from one call to the next.
const RESTARTING: [&str; 6] = ["match", "matchAll", "replace", "replaceAll", "search", "split"];

/// The check over the literals that `inner` finds.
#[derive(Debug, Clone)]
pub struct ReusedRegexCheck<C>(C);

impl<C> ReusedRegexCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C) -> Self {
        Self(inner)
    }
}

impl<C: RuleCheck> RuleCheck for ReusedRegexCheck<C> {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let flags = flags_by_start(root);
        let restarted = restarted_starts(root);
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            matched.span.is_none_or(|span| match flags.get(&span.start_offset()) {
                Some(flags) if flags.contains('y') => false,
                Some(flags) if flags.contains('g') => restarted.contains(&span.start_offset()),
                _ => true,
            })
        });
        found
    }
}

/// The flags of each regular expression literal, by its start.
fn flags_by_start(root: &SyntaxNode) -> BTreeMap<usize, String> {
    nodes_of(root, "RegularExpressionLiteral")
        .into_iter()
        .filter_map(|literal| {
            let written = leaf_texts(literal).concat();
            let (_, flags) = written.rsplit_once('/')?;
            Some((literal.span.start_offset(), flags.to_owned()))
        })
        .collect()
}

/// The starts of the expressions that only a restarting method takes: its first argument, or the
/// value of a variable that is used nowhere else than as such an argument.
fn restarted_starts(root: &SyntaxNode) -> BTreeSet<usize> {
    let mut starts: BTreeSet<usize> = nodes_of(root, "singleExpression")
        .into_iter()
        .filter_map(restarted_argument)
        .map(|argument| argument.span.start_offset())
        .collect();
    let mut uses = Uses::default();
    uses.walk(root);
    for declaration in nodes_of(root, "variableDeclaration") {
        let [name, .., equals, value] = declaration.children.as_slice() else {
            continue;
        };
        let places = leaves(name).first().and_then(|name| uses.of.get(&name.span.start_offset()));
        if equals.kind == "'='" && places.is_some_and(|places| places.iter().all(|at| starts.contains(at))) {
            starts.insert(value.span.start_offset());
        }
    }
    starts
}

/// Where each variable and parameter of a file is used, by the start of the name it declares.
#[derive(Default)]
struct Uses<'t> {
    /// The names each scope around the walk declares, innermost last.
    scopes: Vec<BTreeMap<&'t str, usize>>,
    of: BTreeMap<usize, Vec<usize>>,
}

impl<'t> Uses<'t> {
    fn walk(&mut self, node: &'t SyntaxNode) {
        let opens = self.scopes.is_empty() || opens_scope(node);
        if opens {
            let mut declared = BTreeMap::new();
            declare(node, true, &mut declared);
            self.scopes.push(declared);
        }
        match node.kind.as_str() {
            // the name of a member or of a type is no use of a variable
            "propertyName" | "typeAnnotation" => {}
            "Identifier" => self.used(node),
            _ => {
                let mut member = false;
                for child in &node.children {
                    if !(member && child.kind == "identifierName") {
                        self.walk(child);
                    }
                    member = matches!(child.kind.as_str(), "'.'" | "'?.'");
                }
            }
        }
        if opens {
            self.scopes.pop();
        }
    }

    fn used(&mut self, name: &'t SyntaxNode) {
        let at = name.span.start_offset();
        if let Some(&declared) = self.scopes.iter().rev().find_map(|scope| scope.get(leaf_text(name)))
            && declared != at
        {
            self.of.entry(declared).or_default().push(at);
        }
    }
}

/// Whether the names declared in `node` are its own: a function, a block, a loop or a `catch`.
fn opens_scope(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "block" | "caseBlock" | "iterationStatement" | "catchProduction")
        || node.children.iter().any(|child| matches!(child.kind.as_str(), "functionBody" | "arrowFunctionBody"))
}

/// Adds the names that the scope of `node` declares, leaving the scopes inside it alone.
fn declare<'t>(node: &'t SyntaxNode, own: bool, declared: &mut BTreeMap<&'t str, usize>) {
    if !own && opens_scope(node) {
        return;
    }
    let named = match node.kind.as_str() {
        "variableDeclaration" => node.children.first(),
        "formalParameterArg" | "requiredParameter" | "optionalParameter" | "restParameter" | "catchProduction" => {
            node.children.iter().find(|child| !child.children.is_empty() && child.kind != "block")
        }
        _ => None,
    };
    for name in named.into_iter().flat_map(leaves).filter(|leaf| leaf.kind == "Identifier") {
        declared.insert(leaf_text(name), name.span.start_offset());
    }
    node.children.iter().for_each(|child| declare(child, false, declared));
}

/// The first argument of a call of a restarting method.
fn restarted_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = call.children.as_slice() else {
        return None;
    };
    if arguments.kind != "arguments" || !RESTARTING.contains(&leaf_texts(callee).last()?.as_str()) {
        return None;
    }
    let list = arguments.children.get(1)?;
    if list.kind == "argumentList" { list.children.first() } else { Some(list) }
}
