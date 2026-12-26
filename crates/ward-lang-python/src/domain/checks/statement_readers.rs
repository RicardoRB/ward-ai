//! Readers shared by the checks of statements, calls and function bodies: statement lists, method calls and their arguments.
use crate::domain::syntax::METHOD_CALL_PARTS;
use super::bodies::own_scope;
use super::helpers::{of_kinds, unwrap_any};
use super::shapes::statements;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text};

pub(super) fn is_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.is_empty() && text(node) == word
}

/// The statement lists of the file and of every block.
pub(super) fn statement_lists(root: &SyntaxNode) -> Vec<Vec<&SyntaxNode>> {
    let mut lists = vec![statements(root)];
    lists.extend(of_kinds(root, &["block"]).into_iter().map(|visit| statements(visit.node)));
    lists
}

/// The statement a `stmt` node holds, looked through its wrappers and its line of simple statements.
pub(super) fn core(statement: &SyntaxNode) -> &SyntaxNode {
    let node = unwrap_any(statement);
    match node.children.first() {
        Some(first) if node.kind == "simple_stmts" => unwrap_any(first),
        _ => node,
    }
}

pub(super) fn sole_statement(block: &SyntaxNode) -> Option<&SyntaxNode> {
    let all = statements(block);
    (all.len() == 1).then(|| all[0])
}

/// The arguments of a call trailer `( ... )`, the commas dropped.
pub(super) fn call_arguments(trailer: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    if trailer.kind != "trailer" || !trailer.children.first().is_some_and(|open| is_token(open, "(")) {
        return None;
    }
    Some(match trailer.children.as_slice() {
        [_, inner, _] if inner.kind == "arglist" => inner.children.iter().filter(|c| !is_token(c, ",")).collect(),
        [_, inner, _] => vec![inner],
        _ => Vec::new(),
    })
}

/// A call `receiver.method(arguments)` read from an `atom_expr`.
pub(super) struct MethodCall<'t> {
    pub(super) receiver: Vec<&'t SyntaxNode>,
    pub(super) method: String,
    pub(super) arguments: Vec<&'t SyntaxNode>,
}

pub(super) fn method_call(node: &SyntaxNode) -> Option<MethodCall<'_>> {
    if node.kind != "atom_expr" || node.children.len() < METHOD_CALL_PARTS {
        return None;
    }
    let (receiver, tail) = node.children.split_at(node.children.len() - 2);
    let [dot, call] = tail else { return None };
    let [point, name] = dot.children.as_slice() else { return None };
    if dot.kind != "trailer" || !is_token(point, ".") {
        return None;
    }
    Some(MethodCall { receiver: receiver.iter().collect(), method: text(name), arguments: call_arguments(call)? })
}

pub(super) fn receiver_text(call: &MethodCall<'_>) -> String {
    call.receiver.iter().map(|part| text(part)).collect()
}

pub(super) fn is_generator(function: &SyntaxNode) -> bool {
    !own_scope(function, &["yield_expr", "yield_stmt"]).is_empty()
}

pub(super) fn returned(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    statement.children.get(1)
}

pub(super) fn is_none(value: &SyntaxNode) -> bool {
    text(value) == "None"
}

/// Whether the file imports the module `module`, as `import module` or `from module import`.
pub(super) fn imports(root: &SyntaxNode, module: &str) -> bool {
    of_kinds(root, &["import_name", "import_from"]).into_iter().any(|visit| {
        let tokens: Vec<String> = leaves(visit.node).into_iter().map(text).collect();
        if visit.node.kind == "import_from" {
            return tokens.get(1).is_some_and(|name| name == module);
        }
        tokens.iter().enumerate().any(|(at, word)| word == module && tokens.get(at + 1).is_none_or(|next| next != "."))
    })
}
