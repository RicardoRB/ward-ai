//! Walks a Python syntax tree and records its scopes. Python resolves a name with the LEGB order:
//! local, enclosing functions, module, built-ins. A class body is a scope that its methods skip; a
//! comprehension has a scope of its own whose first iterable is evaluated outside it; `global` and
//! `nonlocal` send an assignment past the function's own scope.

use crate::domain::fstring::{is_f_string, names};
use crate::domain::spans::within;
use crate::domain::syntax::{children, identifier, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{
    BindingFlag, MODULE_ID, ReferenceAccess, ScopeBuilder, UnitScopes,
};

/// Names that can create or read names the walk cannot see.
const OPENS_SCOPE: [&str; 4] = ["exec", "eval", "locals", "vars"];
const KEYWORD_ARGUMENT: usize = 3;

/// The state of one walk: the builder and the names `__all__` exports.
pub(super) struct Walk {
    pub(super) builder: ScopeBuilder,
    pub(super) exported: HashSet<String>,
}

impl Walk {
    pub(super) fn new(builder: ScopeBuilder, exported: HashSet<String>) -> Self {
        Self { builder, exported }
    }

    pub(super) fn finish(self) -> UnitScopes {
        self.builder.build()
    }

    /// Visits `node` and everything under it.
    pub(super) fn visit(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "name" => self.read(node),
            "funcdef" => self.function(node),
            "classdef" => self.class_definition(node),
            "lambdef" => self.lambda(node),
            "expr_stmt" => self.assignment(node),
            "namedexpr_test" => self.named_expression(node),
            "for_stmt" => self.for_loop(node),
            "with_item" => self.with_item(node),
            "except_clause" => self.except_clause(node),
            "del_stmt" => self.delete(node),
            "import_name" => self.import_name(node),
            "import_from" => self.import_from(node),
            "global_stmt" => self.alias(node, BindingFlag::Global),
            "nonlocal_stmt" => self.alias(node, BindingFlag::Nonlocal),
            "type_stmt" => self.type_alias(node),
            "pattern_capture_target" => self.assign(&node.children[0], false),
            "attr" => self.visit(&node.children[0]),
            "keyword_pattern" => self.visit(&node.children[2]),
            "trailer" => self.trailer(node),
            "argument" => self.argument(node),
            "atom" => self.atom(node),
            _ => self.generic(node),
        }
    }

    fn generic(&mut self, node: &SyntaxNode) {
        if children(node, "comp_for").is_empty() {
            for child in &node.children {
                self.visit(child);
            }
        } else {
            self.comprehension(node);
        }
    }

    fn read(&mut self, name: &SyntaxNode) {
        let word = identifier(name);
        self.builder
            .reference(&word, name.span, ReferenceAccess::Read);
        if OPENS_SCOPE.contains(&word.as_str()) {
            self.builder.mark_open(self.builder.current());
        } else if word == "globals" {
            self.builder.mark_open(MODULE_ID);
        }
    }

    fn trailer(&mut self, node: &SyntaxNode) {
        if text(&node.children[0]) != "." {
            for child in &node.children {
                self.visit(child);
            }
        }
    }

    fn argument(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        if parts.len() == KEYWORD_ARGUMENT && text(&parts[1]) == "=" {
            self.visit(&parts[2]);
        } else {
            self.generic(node);
        }
    }

    fn atom(&mut self, node: &SyntaxNode) {
        let strings = children(node, "STRING");
        if strings.is_empty() {
            self.generic(node);
        }
        for string in strings {
            let token = text(string);
            if !is_f_string(token) {
                continue;
            }
            let characters: Vec<char> = token.chars().collect();
            for used in names(&characters) {
                let span = within(&string.span, &characters, used.from, used.to);
                self.builder
                    .reference(&used.name, span, ReferenceAccess::Read);
            }
        }
    }
}
