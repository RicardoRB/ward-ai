//! Uses of a local variable whose nullness the code has just established: a variable declared as
//! `null` or as a new object and never assigned again, or a variable inside the branch of an `if`
//! that tests it against `null`. Only a variable that the branch or the rest of its block never
//! assigns is followed; anything else means no finding.
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const DOT: &str = ".";
const NULL: &str = "null";
const CONDITION_AT: usize = 2;
const ELSE_AT: usize = 1;

/// What the check reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A known null value is read, for instance passed on.
    Load,
    /// A value known to be null is compared with null again.
    NullRecheck,
    /// A value known to be non-null is compared with null.
    NonnullComparison,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "load" => Some(Self::Load),
            "null-recheck" => Some(Self::NullRecheck),
            "nonnull-comparison" => Some(Self::NonnullComparison),
            _ => None,
        }
    }

    fn reports(self, usage: Use, is_null: bool) -> bool {
        match self {
            Self::Load => is_null && usage == Use::Load,
            Self::NullRecheck => is_null && usage == Use::NullComparison,
            Self::NonnullComparison => !is_null && usage == Use::NullComparison,
        }
    }
}

/// How one occurrence of the variable is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    NullComparison,
    Receiver,
    Returned,
    Load,
}

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// The patterns that read the conditions and the declarations.
struct Patterns {
    condition: JavaRegex,
    reversed: JavaRegex,
    null_init: JavaRegex,
    nonnull_init: JavaRegex,
}

/// The finder of the `known-null` check; `{value}` is the variable name.
pub fn known_null(mode: Mode) -> FindBoxed {
    let patterns = Patterns {
        condition: pattern("^(\\w+)(==|!=)null$"),
        reversed: pattern("^null(==|!=)(\\w+)$"),
        null_init: pattern("^\\w+=null$"),
        nonnull_init: pattern("^\\w+=(?:new[\\w.]+[(<\\[]|\"|\\d)"),
    };
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|kind| kind == "statement" || kind == "block") {
            if visit.node.kind == "statement" {
                if_branches(mode, &patterns, visit.node, &mut hits);
            } else {
                declarations(mode, &patterns, visit.node, &mut hits);
            }
        }
        hits
    })
}

fn if_branches(mode: Mode, patterns: &Patterns, statement: &SyntaxNode, hits: &mut Vec<Hit>) {
    let parts = &statement.children;
    if parts.first().is_none_or(|first| first.kind != "'if'") || parts.len() <= CONDITION_AT {
        return;
    }
    let branches: Vec<&SyntaxNode> = parts.iter().filter(|p| p.kind == "statement").collect();
    if branches.is_empty() {
        return;
    }
    let written = text(&parts[CONDITION_AT]);
    let found = if let Some(c) = patterns.condition.captures(&written) {
        Some((c.text(1).to_owned(), c.text(2) == "=="))
    } else {
        patterns
            .reversed
            .captures(&written)
            .map(|c| (c.text(2).to_owned(), c.text(1) == "=="))
    };
    let Some((name, null_then)) = found else {
        return;
    };
    follow(mode, &name, &branches[..1], null_then, hits);
    if branches.len() > ELSE_AT {
        follow(mode, &name, &branches[ELSE_AT..=ELSE_AT], !null_then, hits);
    }
}

fn declarations(mode: Mode, patterns: &Patterns, block: &SyntaxNode, hits: &mut Vec<Hit>) {
    let statements = &block.children;
    for (index, statement) in statements.iter().enumerate() {
        if !is_local(statement) {
            continue;
        }
        for declarator in all_descendants(statement)
            .into_iter()
            .filter(|n| n.kind == "variableDeclarator")
        {
            let written = text(declarator);
            let is_null = patterns.null_init.is_match(&written);
            if is_null || patterns.nonnull_init.is_match(&written) {
                let name = written.split('=').next().unwrap_or("");
                let rest: Vec<&SyntaxNode> = statements[index + 1..].iter().collect();
                follow(mode, name, &rest, is_null, hits);
            }
        }
    }
}

fn is_local(statement: &SyntaxNode) -> bool {
    statement.kind == "blockStatement"
        && all_descendants(statement)
            .iter()
            .any(|n| n.kind == "localVariableDeclaration")
}

fn follow(mode: Mode, name: &str, scope: &[&SyntaxNode], is_null: bool, hits: &mut Vec<Hit>) {
    let tokens: Vec<&SyntaxNode> = scope.iter().flat_map(|node| leaves(node)).collect();
    if assigns(&tokens, name) {
        return;
    }
    for (index, token) in tokens.iter().enumerate() {
        if is_name(&tokens, index, name) && mode.reports(classify(&tokens, index), is_null) {
            hits.push(Hit::with(token.span, name));
        }
    }
}

fn token_text<'a>(tokens: &[&'a SyntaxNode], index: Option<usize>) -> &'a str {
    index
        .and_then(|i| tokens.get(i))
        .map_or("", |token| leaf_text(token))
}

fn is_name(tokens: &[&SyntaxNode], index: usize, name: &str) -> bool {
    token_text(tokens, Some(index)) == name
        && (index == 0 || token_text(tokens, Some(index - 1)) != DOT)
}

fn is_equality(token: &str) -> bool {
    token == "==" || token == "!="
}

fn is_assignment(token: &str) -> bool {
    token.ends_with('=') && !is_equality(token) && token != "<=" && token != ">="
}

fn assigns(tokens: &[&SyntaxNode], name: &str) -> bool {
    (0..tokens.len())
        .any(|i| is_name(tokens, i, name) && is_assignment(token_text(tokens, Some(i + 1))))
}

fn classify(tokens: &[&SyntaxNode], index: usize) -> Use {
    let next = token_text(tokens, Some(index + 1));
    let before = token_text(tokens, index.checked_sub(1));
    if next == DOT {
        return Use::Receiver;
    }
    let after = is_equality(next) && token_text(tokens, Some(index + 2)) == NULL;
    let ahead = is_equality(before) && token_text(tokens, index.checked_sub(2)) == NULL;
    if after || ahead {
        Use::NullComparison
    } else if before == "return" {
        Use::Returned
    } else {
        Use::Load
    }
}
