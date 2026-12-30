//! Where a proved value stays the value that was proved. A proof holds for a text as it is written:
//! a call that can change it (decoding, parsing, replacing) may give what the test would have
//! refused. So only the calls of a closed list keep a proof: those that join a value to a path or
//! copy it, and the calls that are the sinks themselves. A value that goes into any other call, into
//! a member, out of the body or into a variable loses it, also through a `let`.

use super::File;
use crate::domain::checks::trees::{child, children, compact, text_of};
use crate::domain::scopes::expressions::interpolation_codes;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The start and end offset of a read or of a proved expression.
type Place = (usize, usize);

/// Initializers that hold their text as it is, by the label of their first argument.
const COPIES: [(&str, &[&str]); 4] = [
    ("String", &["", "describing"]),
    ("NSString", &["string"]),
    ("URL", &["fileURLWithPath"]),
    ("URLQueryItem", &["name"]),
];
/// Members that join a path or give a file URL's path back.
const JOINS: [&str; 5] = ["appendingPathComponent", "appendingPathExtension", "appending", "path", "description"];
/// The initializers that are sinks, by the label of their first argument.
const SINK_INITIALIZERS: [(&str, &[&str]); 14] = [
    ("Data", &["contentsOf"]),
    ("NSData", &["contentsOf", "contentsOfFile"]),
    ("String", &["contentsOf", "contentsOfFile"]),
    ("NSString", &["contentsOf", "contentsOfFile"]),
    ("FileHandle", &["forReadingAtPath", "forReadingFrom", "forUpdating", "forUpdatingAtPath", "forWritingAtPath", "forWritingTo"]),
    ("InputStream", &["fileAtPath"]),
    ("OutputStream", &["toFileAtPath"]),
    ("NSRegularExpression", &["pattern"]),
    ("Regex", &[""]),
    ("XMLDocument", &["xmlString"]),
    ("XMLElement", &["xmlString"]),
    ("SQLRequest", &["sql"]),
    ("MustacheTemplate", &["string"]),
    ("Template", &["templateString"]),
];
/// The functions and methods that are sinks of a specification that reads proofs.
const SINKS: &[&str] = &[
    "add", "addValue", "attributesOfItem", "bytes", "contents", "contentsOfDirectory", "copyItem", "createDirectory", "createFile",
    "createSymbolicLink", "critical", "data", "dataTask", "debug", "delete", "destinationOfSymbolicLink", "download", "downloadTask",
    "error", "execl", "execlp", "execute", "executeQuery", "executeStatements", "executeUpdate", "execv", "execvp", "fetchAll",
    "fetchOne", "fileExists", "fopen", "get", "info", "launchedProcess", "linkItem", "load", "loadHTMLString", "log", "moveItem",
    "nodes", "notice", "NSLog", "objects", "patch", "popen", "posix_spawn", "posix_spawnp", "post", "prepare", "put", "putenv",
    "redirect", "remove", "removeItem", "renderTemplate", "replaceOrAdd", "run", "scalar", "send", "setenv", "setValue",
    "sqlite3_exec", "sqlite3_prepare", "sqlite3_prepare16", "sqlite3_prepare16_v2", "sqlite3_prepare16_v3", "sqlite3_prepare_v2",
    "sqlite3_prepare_v3", "streamTask", "system", "trace", "unsetenv", "upload", "uploadTask", "warning", "webSocketTask", "write",
];
/// The properties whose assignment is a sink.
const SINK_PROPERTIES: [&str; 4] = ["arguments", "environment", "executableURL", "launchPath"];
const COMPARISONS: [&str; 7] = ["==", "!=", "<=", ">=", "===", "!==", "~="];

/// What the walk of a body finds about its values.
#[derive(Default)]
pub(super) struct Kept {
    /// The reads and proved expressions whose value may be changed.
    changed: HashSet<Place>,
    /// The interpolations of each text that has them.
    pub(super) texts: HashMap<Place, Vec<String>>,
}

impl Kept {
    pub(super) fn keeps(&self, span: Span) -> bool {
        !self.changed.contains(&place(span))
    }

    /// `values` are the places of the proved expressions of the body.
    pub(super) fn of(block: &SyntaxNode, body: Span, file: &File, values: impl Iterator<Item = Span>) -> Self {
        let reads = file.reads_in(body);
        let candidates: HashSet<Place> = reads.iter().map(|(span, _)| place(*span)).chain(values.map(place)).collect();
        let mut walk = Walk { file, candidates, kept: Self::default(), bindings: Vec::new() };
        walk.node(block);
        walk.follow(reads);
        walk.kept
    }
}

fn place(span: Span) -> Place {
    (span.start_offset(), span.end_offset())
}

struct Walk<'f> {
    file: &'f File,
    candidates: HashSet<Place>,
    kept: Kept,
    /// Each `let` of the body with the values it holds.
    bindings: Vec<(usize, Vec<Place>)>,
}

impl Walk<'_> {
    /// A `let` whose value is changed somewhere changes what it was made from.
    fn follow(&mut self, reads: &[(Span, Span)]) {
        loop {
            let before = self.kept.changed.len();
            for (declaration, values) in &self.bindings {
                let changed = reads.iter().any(|(span, of)| of.start_offset() == *declaration && !self.kept.keeps(*span));
                if changed {
                    self.kept.changed.extend(values.iter().copied());
                }
            }
            if self.kept.changed.len() == before {
                return;
            }
        }
    }

    fn node(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "postfix_expression" => self.postfix(node),
            "expression" => self.assignment(node),
            "return_statement" => self.change(node),
            "pattern_initializer" | "optional_binding_condition" => self.binding(node),
            "string_literal" => self.text(node),
            _ => {}
        }
        node.children.iter().for_each(|child| self.node(child));
    }

    fn change(&mut self, node: &SyntaxNode) {
        let mut found = Vec::new();
        self.carried(node, &mut found);
        self.kept.changed.extend(found);
    }

    /// The candidates whose value `node` can hold: what a sink is given is not in its result.
    fn carried(&self, node: &SyntaxNode, found: &mut Vec<Place>) {
        let at = place(node.span);
        if self.candidates.contains(&at) {
            found.push(at);
        }
        if let Some(call) = Call::of(node)
            && self.is_sink(&call)
        {
            return;
        }
        node.children.iter().for_each(|child| self.carried(child, found));
    }

    fn postfix(&mut self, node: &SyntaxNode) {
        if let Some(call) = Call::of(node) {
            if !self.is_sink(&call) && !self.copies(&call) {
                call.arguments.iter().for_each(|argument| self.change(argument));
            }
            return;
        }
        let Some(first) = node.children.first() else { return };
        let member = node.children.iter().any(|child| child.kind == "'.'") && node.children.last().is_some_and(|name| !JOINS.contains(&compact(name).as_str()));
        let subscript = node.children.iter().any(|child| child.kind == "'['");
        if member || subscript {
            self.change(first);
        }
    }

    fn is_sink(&self, call: &Call<'_>) -> bool {
        if SINK_INITIALIZERS.iter().any(|(name, labels)| *name == call.name && labels.contains(&call.label.as_str())) {
            return true;
        }
        SINKS.contains(&call.name.as_str()) && !self.file.declares(&call.name)
    }

    fn copies(&self, call: &Call<'_>) -> bool {
        let copy = COPIES.iter().any(|(name, labels)| *name == call.name && labels.contains(&call.label.as_str()));
        (copy || JOINS.contains(&call.name.as_str())) && !self.file.declares(&call.name)
    }

    /// What is assigned leaves the reach of the proof, unless the assignment is the sink.
    fn assignment(&mut self, node: &SyntaxNode) {
        let (Some(target), Some(rest)) = (child(node, "prefix_expression"), child(node, "binary_expressions")) else { return };
        let target = compact(target);
        if SINK_PROPERTIES.contains(&target.rsplit('.').next().unwrap_or_default()) {
            return;
        }
        let parts: Vec<&SyntaxNode> = children(rest, "binary_expression").collect();
        if parts.iter().any(|part| assigns(part)) {
            self.change(rest);
        }
    }

    /// A `let` is followed to its reads; a `var` can be changed later.
    fn binding(&mut self, node: &SyntaxNode) {
        let Some(value) = child(node, "initializer").or_else(|| child(node, "initializer__condition")) else { return };
        let constant = !node.children.iter().any(|child| child.kind == "'var'");
        match super::file::bound(node).filter(|_| constant && node.kind == "pattern_initializer") {
            Some(name) => {
                let mut found = Vec::new();
                self.carried(value, &mut found);
                self.bindings.push((name, found));
            }
            None => self.change(value),
        }
    }

    fn text(&mut self, node: &SyntaxNode) {
        let codes = interpolation_codes(&text_of(node));
        if !codes.is_empty() {
            self.kept.texts.insert(place(node.span), codes);
        }
    }
}

/// Whether the part of an expression assigns, plainly or with an operator, as `+=` does.
pub(super) fn assigns(part: &SyntaxNode) -> bool {
    if child(part, "assignment_operator").is_some() {
        return true;
    }
    child(part, "binary_operator").is_some_and(|operator| {
        let written = compact(operator);
        written.ends_with('=') && !COMPARISONS.contains(&written.as_str())
    })
}

/// A call with the last part of its callee's name and the label of its first argument.
struct Call<'a> {
    name: String,
    label: String,
    arguments: Vec<&'a SyntaxNode>,
}

impl<'a> Call<'a> {
    fn of(node: &'a SyntaxNode) -> Option<Self> {
        if node.kind != "postfix_expression" {
            return None;
        }
        let [callee, last] = node.children.as_slice() else { return None };
        let (callee, clause, closure) = match last.kind.as_str() {
            "function_call_argument_clause" => (callee, Some(last), None),
            "trailing_closure" => match callee.children.as_slice() {
                [inner, clause] if clause.kind == "function_call_argument_clause" => (inner, Some(clause), Some(last)),
                _ => (callee, None, Some(last)),
            },
            _ => return None,
        };
        let mut arguments: Vec<&SyntaxNode> = clause
            .map(|clause| child(clause, "function_call_argument_list").unwrap_or(clause))
            .map(|list| children(list, "function_call_argument").collect())
            .unwrap_or_default();
        let label = arguments.first().and_then(|first| child(first, "label_identifier")).map(compact).unwrap_or_default();
        arguments.extend(closure);
        let written = compact(callee);
        let name = written.rsplit('.').next().unwrap_or_default().to_owned();
        Some(Self { name, label, arguments })
    }
}
