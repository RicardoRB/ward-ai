//! The walk that builds a `NameTable`: it opens a scope for each function and class and hands each
//! statement that binds a name to the `Binder`.
use super::bodies::own_scope;
use super::name_table::{Bind, MODULE, NameTable, Scope};
use super::name_table_bindings::Binder;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The statements that run the definitions below them only sometimes, or more than once.
const BRANCHES: [&str; 6] = ["if_stmt", "for_stmt", "while_stmt", "try_stmt", "with_stmt", "match_stmt"];
/// Where the children of a `for_stmt` hold what it binds: `for target in ...`.
const FOR_TARGET: usize = 1;
/// Where the children of a `with_item` hold what it binds: `value as target`.
const WITH_TARGET: usize = 2;
/// Where the children of an `except_clause` hold what it binds: `except type as name`.
const EXCEPT_TARGET: usize = 3;
/// Where the children of a `pattern_capture_target` hold the name it captures.
const CAPTURE_TARGET: usize = 0;

#[derive(Clone, Copy)]
struct Context {
    scope: usize,
    branched: bool,
}

/// The bindings of the file that `root` is.
pub(super) fn build(root: &SyntaxNode) -> NameTable<'_> {
    let mut walker = Walker { binder: Binder::new() };
    walker.walk(root, Context { scope: MODULE, branched: false });
    walker.binder.finish()
}

struct Walker<'t> {
    binder: Binder<'t>,
}

impl<'t> Walker<'t> {
    fn walk(&mut self, node: &'t SyntaxNode, context: Context) {
        match node.kind.as_str() {
            "funcdef" => return self.function(node, context),
            "classdef" => return self.class(node, context),
            "lambdef" => return,
            "expr_stmt" => self.binder.assignment(node, context.scope),
            "for_stmt" => self.binder.other_at(node, FOR_TARGET, context.scope),
            "with_item" => self.binder.other_at(node, WITH_TARGET, context.scope),
            "except_clause" => self.binder.other_at(node, EXCEPT_TARGET, context.scope),
            "pattern_capture_target" => self.binder.other_at(node, CAPTURE_TARGET, context.scope),
            "namedexpr_test" => self.binder.walrus(node, context.scope),
            "del_stmt" => self.binder.deletion(node, context.scope),
            "import_name" | "import_from" => self.binder.import(node, context.scope),
            _ => {}
        }
        let branched = context.branched || BRANCHES.contains(&node.kind.as_str());
        for child in &node.children {
            self.walk(child, Context { branched, ..context });
        }
    }

    fn open(&mut self, node: &SyntaxNode, parent: usize, is_class: bool) -> usize {
        let id = self.binder.table.scopes.len();
        self.binder.table.scopes.push(Scope { parent: Some(parent), is_class, ..Scope::default() });
        self.binder.table.by_start.insert(node.span.start_offset(), id);
        id
    }

    fn function(&mut self, node: &'t SyntaxNode, context: Context) {
        if let Some(name) = node.children.get(1) {
            self.binder.bind(context.scope, &text(name), Bind::Other);
        }
        let scope = self.open(node, context.scope, false);
        for statement in own_scope(node, &["global_stmt", "nonlocal_stmt"]) {
            let names = statement.children.iter().filter(|c| c.kind == "name").map(text);
            if statement.kind == "global_stmt" {
                self.binder.table.scopes[scope].globals.extend(names);
            } else {
                self.binder.table.scopes[scope].nonlocals.extend(names);
            }
        }
        for child in &node.children {
            if child.kind == "parameters" {
                self.parameters(child, scope);
            } else {
                self.walk(child, Context { scope, branched: false });
            }
        }
    }

    /// Parameters bind in the function; those after a star hold a tuple or a dictionary.
    fn parameters(&mut self, node: &'t SyntaxNode, scope: usize) {
        for list in &node.children {
            let items = if list.kind == "typedargslist" { list.children.as_slice() } else { std::slice::from_ref(list) };
            let mut starred = false;
            for item in items {
                if item.kind == "tfpdef" {
                    let bind = match item.children.get(2) {
                        Some(annotation) if !starred => Bind::Annotation(annotation),
                        _ => Bind::Other,
                    };
                    if let Some(name) = item.children.first() {
                        self.binder.bind(scope, &text(name), bind);
                    }
                }
                starred = matches!(text(item).as_str(), "*" | "**");
            }
        }
    }

    fn class(&mut self, node: &'t SyntaxNode, context: Context) {
        if let Some(name) = node.children.get(1) {
            let class = Bind::Class { node, direct: !context.branched };
            self.binder.bind(context.scope, &text(name), class);
        }
        let scope = self.open(node, context.scope, true);
        for child in &node.children {
            self.walk(child, Context { scope, branched: false });
        }
    }
}
