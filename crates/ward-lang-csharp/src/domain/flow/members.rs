//! What a type declaration and a file's usings tell the taint run about calls that leave the body:
//! empty graphs named `Type#ward:kind:key:value` that the engine reads across files.

use super::types::simple;
use crate::domain::syntax::{child, children, has_token, name_text, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, Span, SyntaxNode};

/// The usings of a file that name a type: its aliases and its `using static` types.
#[derive(Debug, Default, Clone)]
pub struct TypeUsings {
    pub aliases: HashMap<String, String>,
    pub statics: Vec<String>,
}

impl TypeUsings {
    /// Reads the usings under `tree`, and records a mark for each `global` one.
    pub fn read(tree: &SyntaxNode, marks: &mut Vec<ControlFlowGraph>) -> Self {
        let mut found = Self::default();
        found.walk(tree, marks);
        found
    }

    fn walk(&mut self, node: &SyntaxNode, marks: &mut Vec<ControlFlowGraph>) {
        if node.kind == "using_directive" {
            self.using(node, marks);
        } else {
            node.children.iter().for_each(|c| self.walk(c, marks));
        }
    }

    fn using(&mut self, node: &SyntaxNode, marks: &mut Vec<ControlFlowGraph>) {
        // An alias names its target as a type, a `using static` as a name.
        let Some(target) = child(node, "namespace_or_type_name").or_else(|| child(node, "type_")).and_then(|t| simple(&text(t))) else {
            return;
        };
        let global = has_token(node, "global");
        if has_token(node, "static") {
            if global {
                marks.extend(mark("", "static", &target, node.span));
            }
            self.statics.push(target);
        } else if has_token(node, "=") {
            let alias = name_text(node);
            if global {
                marks.extend(mark(&alias, "alias", &target, node.span));
            }
            self.aliases.insert(alias, target);
        }
    }
}

/// An empty graph that carries `value` under `scope#ward:key`.
pub fn mark(scope: &str, key: &str, value: &str, span: Span) -> Option<ControlFlowGraph> {
    let blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
    ControlFlowGraph::new(format!("{scope}#ward:{key}:{value}"), span, blocks, 0, 1).ok()
}

/// The marks of the members of the type `scope`: the types of its fields and properties that another
/// part or a derived class can name (all of them in a `partial` type or an interface), the types its
/// methods return, and its extension methods.
pub fn member_marks(scope: &str, declaration: &SyntaxNode, shared: bool, marks: &mut Vec<ControlFlowGraph>) {
    let shared = shared || declaration.kind == "interface_declaration";
    let members = child(declaration, "class_body").into_iter().flat_map(|body| children(body, "member_declaration"));
    for declared in members {
        let Some(member) = child(declared, "member_body").and_then(|body| body.children.first()) else {
            continue;
        };
        let visible = shared || children(declared, "modifier").any(|m| matches!(text(m).as_str(), "public" | "protected" | "internal"));
        match member.kind.as_str() {
            "method_declaration" => method_marks(scope, member, marks),
            "field_declaration" | "property_declaration" if visible => value_marks(scope, member, marks),
            _ => {}
        }
    }
}

fn value_marks(scope: &str, member: &SyntaxNode, marks: &mut Vec<ControlFlowGraph>) {
    let Some(found) = child(member, "type_").and_then(|t| simple(&text(t))) else {
        return;
    };
    let declarators = member.children.iter().filter(|list| list.kind.ends_with("_declarators")).flat_map(|list| &list.children);
    let mut names: Vec<String> = declarators.filter(|d| child(d, "identifier").is_some()).map(name_text).collect();
    names.extend(child(member, "member_name").map(text));
    for name in names {
        marks.extend(mark(scope, &format!("member:{name}"), &found, member.span));
    }
}

fn method_marks(scope: &str, method: &SyntaxNode, marks: &mut Vec<ControlFlowGraph>) {
    let Some(name) = child(method, "member_name").map(name_text) else {
        return;
    };
    let parameters: Vec<&SyntaxNode> = child(method, "parameter_list").map(|list| children(list, "parameter").collect()).unwrap_or_default();
    let arity = parameters.len();
    if let Some(first) = parameters.first()
        && children(first, "parameter_modifier").any(|word| text(word) == "this")
        && let Some(written) = child(first, "type_").map(text)
    {
        let receiver = simple(&written).unwrap_or_else(|| written.trim_end_matches('?').to_owned());
        marks.extend(mark("", &format!("extension:{name}/{arity}"), &format!("{scope}|{receiver}"), method.span));
    }
    // A private factory too: the call of its own type looks here.
    if let Some(returned) = child(method, "return_type").and_then(|t| result_type(&text(t)))
    {
        marks.extend(mark(scope, &format!("returns:{name}/{arity}"), &returned, method.span));
    }
}

/// The simple name of the type a method gives its caller, which for a task is what it awaits.
fn result_type(written: &str) -> Option<String> {
    let awaited = ["Task<", "ValueTask<"].iter().find_map(|task| written.rsplit('.').next()?.strip_prefix(task)?.strip_suffix('>'));
    simple(awaited.unwrap_or(written)).filter(|found| found != "Task" && found != "ValueTask")
}
