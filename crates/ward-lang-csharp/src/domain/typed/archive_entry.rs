//! `archive-entry-path-traversal`: the `FullName` of a `ZipArchiveEntry` reaches the target path of
//! `ExtractToFile`, `File.Open`, `File.OpenWrite`, `File.Create`, `new FileStream` or `new FileInfo`
//! in the same body, directly, through a local, or through other calls such as `Path.Combine`. The
//! entry must resolve to `ZipArchiveEntry`. `Path.GetFileName` keeps the last name only, so it ends the
//! flow, and a body that calls `StartsWith` is taken to check the prefix of the path and reports nothing.
//! shortcut: the flow stays inside one body and the prefix check is not tied to the path it guards;
//! follow calls into other methods when the engine's taint rules can carry a source typed by receiver.

use super::library::{as_call, call_parts, core, is_type, type_of};
use super::scope_values::{assigned_values, scopes, walk};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("archive-entry-path-traversal", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "argument_value", "type_"];
const ENTRY: &str = "System.IO.Compression.ZipArchiveEntry";
const FILE_SINKS: [&str; 3] = ["Open", "OpenWrite", "Create"];
const CLEAN: [&str; 2] = ["GetFileName", "GetFileNameWithoutExtension"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for scope in scopes(root) {
        let mut checks_prefix = false;
        walk(scope, &mut |node| checks_prefix |= as_call(node).is_some_and(|call| call.name == "StartsWith"));
        if checks_prefix {
            continue;
        }
        let entries = entry_variables(scope, types);
        let names = tainted_names(scope, types, &entries);
        walk(scope, &mut |node| {
            if sink_argument(node).is_some_and(|argument| tainted(argument, types, &entries, &names)) {
                found.push(node.span);
            }
        });
    }
    found
}

/// The locals that hold the name of an entry, found by following the values they are given until no more are.
fn tainted_names(scope: &SyntaxNode, types: &UnitTypeFacts, entries: &[String]) -> Vec<String> {
    let values = assigned_values(scope);
    let mut names: Vec<String> = Vec::new();
    loop {
        let before = names.len();
        for (name, held) in &values {
            if !names.contains(name) && held.iter().any(|value| tainted(value, types, entries, &names)) {
                names.push(name.clone());
            }
        }
        if names.len() == before {
            return names;
        }
    }
}

/// The parameters and the loop variables of the body whose written type resolves to `ZipArchiveEntry`; the facts
/// do not type a loop variable, but they type the name that is written for it.
fn entry_variables(scope: &SyntaxNode, types: &UnitTypeFacts) -> Vec<String> {
    let mut found = Vec::new();
    walk(scope, &mut |node| {
        if matches!(node.kind.as_str(), "parameter" | "foreach_statement")
            && written_type(node).is_some_and(|ty| is_type(type_of(types, ty), ENTRY))
        {
            found.push(name_text(node));
        }
    });
    found
}

/// Whether the expression holds the full name of an entry or a local that does.
fn tainted(node: &SyntaxNode, types: &UnitTypeFacts, entries: &[String], names: &[String]) -> bool {
    if as_call(node).is_some_and(|call| CLEAN.contains(&call.name.as_str()) && text(call.receiver) == "Path") {
        return false;
    }
    if node.kind == "simple_name" && names.contains(&text(node)) {
        return true;
    }
    if let [receiver, dot, name] = node.children.as_slice()
        && node.kind == "primary_expression"
        && text(dot) == "."
        && text(name) == "FullName"
        && (is_type(type_of(types, core(receiver)), ENTRY) || entries.contains(&text(receiver)))
    {
        return true;
    }
    node.children.iter().any(|c| tainted(c, types, entries, names))
}

/// The target path argument when `node` is a call or a creation that writes to a path.
fn sink_argument(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "object_creation_expression" {
        let created = text(child(node, "type_")?);
        let list = child(node, "argument_list")?;
        return matches!(created.rsplit('.').next()?, "FileStream" | "FileInfo").then(|| children(list, "argument").next()).flatten();
    }
    let (callee, args) = call_parts(node)?;
    let [receiver, dot, name] = callee.children.as_slice() else { return None };
    if text(dot) != "." {
        return None;
    }
    let by_name = text(name);
    let on_file = matches!(text(receiver).as_str(), "File" | "System.IO.File") && FILE_SINKS.contains(&by_name.as_str());
    (on_file || by_name == "ExtractToFile").then(|| args.first().copied()).flatten()
}

/// The `type_` node a parameter or a loop variable is declared with.
fn written_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, "type_").or_else(|| child(child(node, "local_variable_type")?, "type_"))
}
