//! The members of an exported enum or namespace, read from the tokens of its file, and how a file
//! uses a name bound to one: as `name.member`, or in any other way, which uses every member.

use super::modules::{DECLARATIONS, Symbol};
use super::tokens::{IDENTIFIER, STRING, Tokens, signed};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const DOT: &str = ".";
const OPEN: &str = "{";
const CLOSE: &str = "}";
const COMMA: &str = ",";
const EXPORT: &str = "export";
const IMPORT: &str = "import";
const ENUM: &str = "enum";
const NAMESPACE: &str = "namespace";

/// How a file uses a name bound to an enum or namespace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemberUsage {
    /// The members reached as `name.member`.
    pub members: BTreeSet<String>,
    /// Whether the name is used in any other way, which uses every member.
    pub escaped: bool,
}

impl MemberUsage {
    /// Adds the members and the escape of `other`.
    pub fn absorb(&mut self, other: Self) {
        self.members.extend(other.members);
        self.escaped = self.escaped || other.escaped;
    }
}

/// The members `tree` declares for the enum or namespace `name`: an enum's members are its names, a
/// namespace's are its exported declarations.
#[must_use]
pub fn declared_members(tree: &SyntaxNode, name: &str, keyword: &str) -> Vec<Symbol> {
    let tokens = Tokens::of(tree);
    let mut members = Vec::new();
    let mut i = 0;
    while i + 2 < signed(tokens.len()) {
        if tokens.is_keyword(i, keyword)
            && tokens.text(i + 1) == name
            && tokens.is_punctuation(i + 2, OPEN)
        {
            collect_members(&tokens, i + 2, keyword, &mut members);
            break;
        }
        i += 1;
    }
    members
}

/// Adds the members between the brace at `open` and its close, at the outer depth only.
fn collect_members(tokens: &Tokens<'_>, open: isize, keyword: &str, members: &mut Vec<Symbol>) {
    let mut depth = 0;
    for j in open..signed(tokens.len()) {
        if tokens.is_punctuation(j, OPEN) {
            depth += 1;
        } else if tokens.is_punctuation(j, CLOSE) {
            depth -= 1;
            if depth == 0 {
                return;
            }
        } else if depth == 1 && tokens.kind(j) == IDENTIFIER && is_member(tokens, j, keyword) {
            members.push(Symbol {
                name: tokens.text(j).to_owned(),
                span: tokens.span(j),
            });
        }
    }
}

fn is_member(tokens: &Tokens<'_>, j: isize, keyword: &str) -> bool {
    if keyword == ENUM {
        return tokens.is_punctuation(j - 1, OPEN) || tokens.is_punctuation(j - 1, COMMA);
    }
    j >= 2 && tokens.is_keyword(j - 2, EXPORT) && DECLARATIONS.contains(&tokens.text(j - 1))
}

/// How `tree` uses each of `names`: the members reached as `name.member`, and whether it uses the
/// name in any other way (passed as a value, indexed, spread, or re-exported). Read in one pass; a
/// name used in no way has no entry.
#[must_use]
pub fn member_usages(tree: &SyntaxNode, names: &BTreeSet<&str>) -> BTreeMap<String, MemberUsage> {
    let mut found: BTreeMap<String, MemberUsage> = BTreeMap::new();
    if names.is_empty() {
        return found;
    }
    let tokens = Tokens::of(tree);
    let mut i = 0;
    while i < signed(tokens.len()) {
        if tokens.is_keyword(i, IMPORT) {
            i = import_end(&tokens, i);
        } else if tokens.kind(i) == IDENTIFIER && names.contains(tokens.text(i)) && !is_declaration_or_property(&tokens, i) {
            let usage = found.entry(tokens.text(i).to_owned()).or_default();
            if !member_access(&tokens, i, &mut usage.members) {
                usage.escaped = true;
            }
        }
        i += 1;
    }
    found
}

/// The index of the module string that ends the import at `at`; the end if there is none.
fn import_end(tokens: &Tokens<'_>, at: isize) -> isize {
    let mut end = at;
    while end < signed(tokens.len()) && tokens.kind(end) != STRING {
        end += 1;
    }
    end
}

/// Records `local.member` at `i` and reports whether the token starts one.
fn member_access(tokens: &Tokens<'_>, i: isize, members: &mut BTreeSet<String>) -> bool {
    if tokens.is_punctuation(i + 1, DOT)
        && i + 2 < signed(tokens.len())
        && tokens.kind(i + 2) == IDENTIFIER
    {
        members.insert(tokens.text(i + 2).to_owned());
        return true;
    }
    false
}

fn is_declaration_or_property(tokens: &Tokens<'_>, i: isize) -> bool {
    i > 0
        && (tokens.is_keyword(i - 1, ENUM)
            || tokens.is_keyword(i - 1, NAMESPACE)
            || tokens.is_punctuation(i - 1, DOT))
}
