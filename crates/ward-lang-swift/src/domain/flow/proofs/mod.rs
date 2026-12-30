//! Where a body has proved what a value is: the reads of an immutable name past a `guard`, inside
//! the branch or the `case` that tests it, and the expressions whose value is fixed by the code (an
//! element of a table of literals, a case of an enum, a choice between two literals, a filtered or
//! escaped text). Each is a site of kind `Validated` that names what was proved; a taint
//! specification lists as sanitizers the proofs that make a value safe for its sinks. Only a `let`
//! or a parameter that is not `inout` is proved, so nothing can change it after its test.

mod conditions;
mod file;
mod keeps;
mod values;

use super::syntax::{OTHER_BODIES, child, statements};
use crate::domain::checks::trees::{leaves, token};
use conditions::{DIGITS, FIXED, Facts, NAME, WORD, implied};
use keeps::Kept;
pub(super) use file::File;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

/// The proven sites of one body, in the order of their starts.
#[derive(Debug, Default)]
pub struct Proofs {
    sites: Vec<FlowSite>,
}

impl Proofs {
    /// The sites within `span`.
    pub(super) fn within(&self, span: Span) -> impl Iterator<Item = &FlowSite> {
        let from = self.sites.partition_point(|site| site.span.start_offset() < span.start_offset());
        self.sites[from..]
            .iter()
            .take_while(move |site| site.span.start_offset() <= span.end_offset())
            .filter(move |site| site.span.end_offset() <= span.end_offset())
    }

    /// The proofs of the body `block` of a file.
    pub(super) fn of(block: &SyntaxNode, body: Span, file: &File) -> Self {
        let mut found = Found::default();
        found.walk(block, file);
        let mut sites = found.values;
        if found.regions.is_empty() && sites.is_empty() {
            return Self::default();
        }
        let kept = Kept::of(block, body, file, sites.iter().map(|site| site.span));
        // a constant of the code is no one's input, whatever becomes of it
        sites.retain(|site| site.name.as_str() == "swift:fixed" || kept.keeps(site.span));
        sites.extend(reads(&found.regions, body, file, &kept));
        sites.sort_by_key(|site| site.span.start_offset());
        Self { sites }
    }
}

/// A part of the body where a name has been proved.
struct Region {
    name: usize,
    bits: u8,
    start: usize,
    end: usize,
}

#[derive(Default)]
struct Found {
    regions: Vec<Region>,
    values: Vec<FlowSite>,
}

impl Found {
    fn region(&mut self, facts: &Facts, start: usize, end: usize) {
        self.regions.extend(facts.iter().map(|(name, bits)| Region { name: *name, bits: *bits, start, end }));
    }

    fn walk(&mut self, node: &SyntaxNode, file: &File) {
        if OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        match node.kind.as_str() {
            "statements" => self.after_exits(node, file),
            "if_statement" => self.branches(node, file),
            "while_statement" => self.loop_body(node, file),
            "switch_statement" => self.cases(node, file),
            "postfix_expression" => self.values.extend(values::postfix(node, file)),
            "expression" => self.values.extend(values::ternary(node)),
            _ => {}
        }
        node.children.iter().for_each(|c| self.walk(c, file));
    }

    /// What holds in the statements after a `guard`, or after an `if` whose branch leaves.
    fn after_exits(&mut self, list: &SyntaxNode, file: &File) {
        for statement in statements(Some(list)) {
            let Some(inner) = statement.children.first().filter(|c| c.kind == "branch_statement") else { continue };
            let Some(branch) = inner.children.first() else { continue };
            let Some(conditions) = child(branch, "condition_list") else { continue };
            let (start, end) = (statement.span.end_offset(), list.span.end_offset());
            match branch.kind.as_str() {
                "guard_statement" => self.region(&conditions::of_list(conditions, file).holds, start, end),
                "if_statement" => {
                    let truth = conditions::of_list(conditions, file);
                    if child(branch, "code_block").is_some_and(exits) {
                        self.region(&truth.fails, start, end);
                    }
                    if child(branch, "else_clause").and_then(|c| child(c, "code_block")).is_some_and(exits) {
                        self.region(&truth.holds, start, end);
                    }
                }
                _ => {}
            }
        }
    }

    fn branches(&mut self, node: &SyntaxNode, file: &File) {
        let Some(conditions) = child(node, "condition_list") else { return };
        let truth = conditions::of_list(conditions, file);
        if let Some(block) = child(node, "code_block") {
            self.region(&truth.holds, block.span.start_offset(), block.span.end_offset());
        }
        if let Some(clause) = child(node, "else_clause") {
            self.region(&truth.fails, clause.span.start_offset(), clause.span.end_offset());
        }
    }

    fn loop_body(&mut self, node: &SyntaxNode, file: &File) {
        let (Some(conditions), Some(block)) = (child(node, "condition_list"), child(node, "code_block")) else { return };
        let truth = conditions::of_list(conditions, file);
        self.region(&truth.holds, block.span.start_offset(), block.span.end_offset());
    }

    /// A `case` of literals fixes the subject, unless the case before it falls through into it.
    fn cases(&mut self, node: &SyntaxNode, file: &File) {
        let Some(name) = child(node, "expression").and_then(|subject| file.name(subject)) else { return };
        let mut cases = Vec::new();
        collect_cases(node, &mut cases);
        let mut fallen = false;
        for case in cases {
            let literal = case.children.first().is_some_and(literal_label);
            if literal && !fallen
                && let Some(block) = child(case, "statements")
            {
                let facts = Facts::from([(name, implied(FIXED))]);
                self.region(&facts, block.span.start_offset(), block.span.end_offset());
            }
            fallen = leaves(case).into_iter().any(|leaf| token(leaf) == Some("fallthrough"));
        }
    }
}

fn collect_cases<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        match c.kind.as_str() {
            "switch_case" => found.push(c),
            "switch_cases" => collect_cases(c, found),
            _ => {}
        }
    }
}

/// Whether every pattern of a `case` label is a literal.
fn literal_label(label: &SyntaxNode) -> bool {
    let mut patterns = Vec::new();
    collect_patterns(label, &mut patterns);
    label.kind == "case_label"
        && !patterns.is_empty()
        && patterns.iter().all(|pattern| {
            child(pattern, "expression_pattern").and_then(|p| child(p, "expression")).is_some_and(conditions::is_literal)
        })
}

fn collect_patterns<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        match c.kind.as_str() {
            "pattern" => found.push(c),
            "case_item_list" => collect_patterns(c, found),
            _ => {}
        }
    }
}

/// Whether the block ends by leaving the code around it.
fn exits(block: &SyntaxNode) -> bool {
    let last = statements(child(block, "statements")).last().and_then(|s| s.children.first());
    let transfer = last.filter(|c| c.kind == "control_transfer_statement").and_then(|c| c.children.first());
    transfer.is_some_and(|t| {
        matches!(t.kind.as_str(), "return_statement" | "throw_statement" | "break_statement" | "continue_statement")
    })
}

/// A site for each read of a proved name. A text with interpolations is proved only when each of
/// them is a proved name or a literal, and only as far as each of them.
fn reads(regions: &[Region], body: Span, file: &File, kept: &Kept) -> Vec<FlowSite> {
    if regions.is_empty() {
        return Vec::new();
    }
    let mut found: BTreeMap<(usize, usize), (u8, Span)> = BTreeMap::new();
    let mut names: BTreeMap<(usize, usize), BTreeSet<usize>> = BTreeMap::new();
    for (span, declaration) in file.reads_in(body) {
        if declaration.start_offset() < body.start_offset() || declaration.end_offset() > body.end_offset() {
            continue;
        }
        let name = declaration.start_offset();
        let proved = regions
            .iter()
            .filter(|r| r.name == name && r.start <= span.start_offset() && span.end_offset() <= r.end)
            .fold(0, |bits, r| bits | r.bits);
        let entry = found.entry((span.start_offset(), span.end_offset())).or_insert((u8::MAX, *span));
        entry.0 &= implied(proved);
        names.entry((span.start_offset(), span.end_offset())).or_default().insert(name);
    }
    found
        .into_iter()
        .filter(|(place, _)| kept.texts.get(place).is_none_or(|codes| interpolates_only(codes, names[place].len())))
        .filter(|(_, (bits, span))| bits & FIXED != 0 || kept.keeps(*span))
        .filter_map(|(_, (bits, span))| proof(bits).map(|name| site(name, vec![span], span)))
        .collect()
}

/// Whether the interpolations are literals and `names` names, so none is a value of its own.
fn interpolates_only(codes: &[String], names: usize) -> bool {
    let mut identifiers = BTreeSet::new();
    let each = codes.iter().map(|code| code.trim()).all(|code| {
        let number = !code.is_empty() && code.chars().all(|c| c.is_ascii_digit());
        let literal = number || code.len() > 1 && code.starts_with('"') && code.ends_with('"') && !code.contains('\\');
        let name = code.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && code.chars().all(|c| c.is_alphanumeric() || c == '_');
        if name {
            identifiers.insert(code);
        }
        literal || name
    });
    each && identifiers.len() == names
}

/// The name of the strongest proof that `bits` hold.
fn proof(bits: u8) -> Option<&'static str> {
    [(FIXED, "swift:fixed"), (DIGITS, "swift:digits"), (WORD, "swift:word"), (NAME, "swift:path")]
        .into_iter()
        .find(|(bit, _)| bits & bit != 0)
        .map(|(_, name)| name)
}

fn site(name: &str, arguments: Vec<Span>, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Validated,
        name: name.into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: arguments.into(),
        span,
    }
}
