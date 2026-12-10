//! `import` and `from ... import` statements.

use super::walk::Walk;
use crate::domain::syntax::{children, dotted_name, identifier, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingFlag, ImportOrigin, MODULE_ID, ReferenceAccess};

impl Walk {
    pub(super) fn import_name(&mut self, statement: &SyntaxNode) {
        for names in children(statement, "dotted_as_names") {
            for alias in children(names, "dotted_as_name") {
                self.dotted_alias(alias);
            }
        }
    }

    fn dotted_alias(&mut self, alias: &SyntaxNode) {
        let module = children(alias, "dotted_name")[0];
        let aliased = children(alias, "name");
        let bound = aliased
            .first()
            .copied()
            .unwrap_or_else(|| children(module, "name")[0]);
        self.declare_import(bound, &dotted_name(module), "", alias.span);
    }

    pub(super) fn import_from(&mut self, statement: &SyntaxNode) {
        let module = from_module(statement);
        if statement.children.iter().any(|child| text(child) == "*") {
            self.builder.mark_open(self.builder.current());
            return;
        }
        for names in children(statement, "import_as_names") {
            for alias in children(names, "import_as_name") {
                self.import_member(alias, &module, statement.span);
            }
        }
    }

    fn import_member(&mut self, alias: &SyntaxNode, module: &str, site: Span) {
        let names = children(alias, "name");
        let member = identifier(names[0]);
        self.declare_import(names[names.len() - 1], module, &member, site);
    }

    fn declare_import(&mut self, bound: &SyntaxNode, module: &str, member: &str, site: Span) {
        let word = identifier(bound);
        let mut flags = BTreeSet::new();
        if self.builder.current() == MODULE_ID && self.exported.contains(&word) {
            flags.insert(BindingFlag::Exported);
        }
        let origin = ImportOrigin {
            specifier: module.to_string(),
            member: member.to_string(),
            site,
        };
        self.builder
            .declare_import(&word, bound.span, origin, flags);
        self.builder
            .reference(&word, bound.span, ReferenceAccess::Write);
    }
}

fn from_module(statement: &SyntaxNode) -> String {
    let mut module = String::new();
    for child in &statement.children {
        let word = text(child);
        if word.starts_with('.') {
            module.push_str(word);
        } else if child.kind == "dotted_name" {
            module.push_str(&dotted_name(child));
        } else if word == "import" {
            break;
        }
    }
    module
}
