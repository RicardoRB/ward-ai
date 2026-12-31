//! The excuses of the rules of declarations and macros.
use super::{Place, at_places, place};
use crate::domain::trees::{all, child, find, leaves, name, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A bound `T: 'a` on a type that no field infers, so it is required: a field infers it where it refers to a type
/// that names `T` for `'a`, or hands `'a` and `T` to one type.
pub fn explicit_outlives_requirements(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let own: BTreeMap<String, bool> = ["structStruct", "tupleStruct", "enumeration"]
        .into_iter()
        .flat_map(|kind| all(root, kind))
        .filter_map(|one| {
            let written = text(one);
            Some((name(child(one, "identifier")?), written.contains(":'") || written.contains("&'")))
        })
        .collect();
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, _| {
        let declares = matches!(node.kind.as_str(), "structStruct" | "tupleStruct" | "enumeration");
        if declares && !inferred(node, &own) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether a field of the type infers one of its bounds. `own` tells for each type of the file whether it holds
/// such a bound or reference itself.
fn inferred(item: &SyntaxNode, own: &BTreeMap<String, bool>) -> bool {
    let fields: Vec<String> = ["structField", "tupleField", "enumItemStruct", "enumItemTuple"]
        .into_iter()
        .flat_map(|kind| all(item, kind))
        .map(text)
        .collect();
    let Some(parameters) = child(item, "genericParams") else { return false };
    all(parameters, "typeParam").into_iter().any(|parameter| {
        let Some((of, lifetime)) = text(parameter).split_once(':').map(|(a, b)| (a.to_owned(), b.to_owned())) else {
            return false;
        };
        fields.iter().any(|field| referred_to(field, &of, &lifetime) || handed_to(field, &of, &lifetime, own))
    })
}

/// `&'a ..T..`: the type after the reference, up to where it ends, names the parameter.
fn referred_to(field: &str, of: &str, lifetime: &str) -> bool {
    let reference = format!("&{lifetime}");
    field.match_indices(reference.as_str()).any(|(at, _)| {
        let after = &field[at + reference.len()..];
        names(one_type(after.strip_prefix("mut").unwrap_or(after)), of)
    })
}

/// `Name<'a, ..T..>`: one list of arguments holds both.
fn handed_to(field: &str, of: &str, lifetime: &str, own: &BTreeMap<String, bool>) -> bool {
    let list = format!("<{lifetime},");
    field.match_indices(list.as_str()).any(|(at, _)| {
        let owner = field[..at].rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or_default();
        own.get(owner) != Some(&false) && names(one_type(&field[at + list.len()..]), of)
    })
}

/// The start of `written` up to the comma or the bracket that closes the list it stands in.
fn one_type(written: &str) -> &str {
    let mut depth = 0_i32;
    let end = written.find(|c: char| {
        let closes = matches!(c, '>' | ')' | ']' | '}');
        let ends = depth == 0 && (closes || c == ',');
        depth += i32::from(matches!(c, '<' | '(' | '[')) - i32::from(closes);
        ends
    });
    end.map_or(written, |at| &written[..at])
}

/// Whether `ty` names the parameter as a whole word that is not a lifetime.
fn names(ty: &str, parameter: &str) -> bool {
    ty.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\'')).any(|word| word == parameter)
}

/// An unsafe block of a macro into which no code of the caller can come: each of its metavariables is a name, a
/// lifetime or a literal, or stands after a `.` where only the name of a field or a method can.
pub fn macro_metavars_in_unsafe(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut declared = HashMap::new();
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let definition = above.iter().rev().find(|one| one.kind == "macroRulesDefinition");
        if let Some(definition) = definition
            && node.kind == "delimTokenTree"
            && only_names(&tokens(node), declared.entry(place(definition)).or_insert_with(|| fragments(definition)))
        {
            excused.insert(place(node));
        }
    });
    excused
}

fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found.into_iter().map(text).collect()
}

/// The tokens that declare a metavariable: `$`, its name, `:` and its fragment.
const DECLARATION: usize = 4;

/// Whether every metavariable that the matchers of `definition` declare holds a name, by the metavariable.
fn fragments(definition: &SyntaxNode) -> HashMap<String, bool> {
    let tokens = tokens(definition);
    let mut names = HashMap::new();
    for window in tokens.windows(DECLARATION) {
        if let [dollar, metavariable, colon, fragment] = window
            && dollar == "$"
            && colon == ":"
        {
            let is_name = matches!(fragment.as_str(), "ident" | "lifetime" | "literal");
            *names.entry(metavariable.clone()).or_insert(true) &= is_name;
        }
    }
    names
}

/// Whether the blocks that follow `unsafe` in `tokens` hold no metavariable that could be code of the caller.
fn only_names(tokens: &[String], names: &HashMap<String, bool>) -> bool {
    let mut depth = 0_usize;
    for (at, token) in tokens.iter().enumerate() {
        let opens = token == "{" && (depth > 0 || at > 0 && tokens[at - 1] == "unsafe");
        depth += usize::from(opens);
        depth -= usize::from(depth > 0 && token == "}");
        if depth == 0 || token != "$" {
            continue;
        }
        let Some(metavariable) = tokens.get(at + 1) else { continue };
        let named = metavariable == "("
            || metavariable == "crate"
            || names.get(metavariable) == Some(&true)
            || tokens[at - 1] == ".";
        if !named {
            return false;
        }
    }
    true
}

/// A `_NAME` of another crate, which the file cannot rename.
pub fn used_underscore_items(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let own = own_roots(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, _| {
        let written = text(node);
        let first = written.trim_start_matches("::").split("::").next().unwrap_or_default();
        let path = written.split('(').next().is_some_and(|callee| callee.contains("::"));
        let foreign = first.starts_with(|c: char| c.is_ascii_lowercase())
            && !matches!(first, "crate" | "self" | "super")
            && !own.contains(first);
        if node.kind == "expression" && path && foreign {
            excused.insert(place(node));
        }
    });
    excused
}

/// The names that start a path to the project: the modules of the file and what it imports from the project.
fn own_roots(root: &SyntaxNode) -> BTreeSet<String> {
    let mut own: BTreeSet<String> =
        all(root, "module").into_iter().filter_map(|one| find(one, "identifier").map(name)).collect();
    for declaration in all(root, "useDeclaration") {
        let written = text(declaration);
        if ["usecrate::", "useself::", "usesuper::"].iter().any(|start| written.starts_with(start)) {
            own.extend(all(declaration, "identifier").into_iter().map(name));
        }
    }
    own
}
