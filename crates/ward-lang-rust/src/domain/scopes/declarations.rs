//! The names items declare: functions, types, constants, modules and imports, hoisted to the top
//! of their module or block. An item with a visibility is exported.
use super::walk::{Walk, silences_unused};
use crate::domain::trees::{child, children, find, is_token, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ImportOrigin};

fn named(kind: &str) -> Option<BindingKind> {
    Some(match kind {
        "function_" => BindingKind::Function,
        "enumeration" | "union_" | "trait_" => BindingKind::Class,
        "typeAlias" | "module" => BindingKind::Type,
        "constantItem" => BindingKind::Constant,
        "staticItem" => BindingKind::Variable,
        _ => return None,
    })
}

fn has(tree: &SyntaxNode, token: &str) -> bool {
    tree.children.iter().any(|c| is_token(c, token))
}

impl Walk {
    /// Declares what each of `items` (nodes of kind `item`) names.
    pub(super) fn declare_all<'a>(&mut self, items: impl Iterator<Item = &'a SyntaxNode>) {
        for item in items {
            let Some(vis_item) = child(item, "visItem") else {
                continue;
            };
            let mut flags = BTreeSet::from([BindingFlag::Hoisted]);
            if child(vis_item, "visibility").is_some() || silences_unused(item) {
                flags.insert(BindingFlag::Exported);
            }
            vis_item
                .children
                .iter()
                .for_each(|inner| self.declare_inner(inner, &flags));
        }
    }

    fn declare_inner(&mut self, inner: &SyntaxNode, flags: &BTreeSet<BindingFlag>) {
        let kind = inner.kind.as_str();
        if let Some(binding) = named(kind) {
            // rustc reports an unused item constant or static as dead code, not as an unused variable.
            let mut flags = flags.clone();
            if matches!(kind, "constantItem" | "staticItem") {
                flags.insert(BindingFlag::Exported);
            }
            self.declare_named(inner, binding, &flags);
        } else if kind == "struct_" {
            inner
                .children
                .iter()
                .for_each(|each| self.declare_named(each, BindingKind::Class, flags));
        } else if kind == "useDeclaration" {
            if let Some(tree) = child(inner, "useTree") {
                self.use_tree(tree, &[], flags);
            }
        } else if kind == "externCrate" {
            self.extern_crate(inner);
        } else if kind == "externBlock" {
            for item in children(inner, "externalItem") {
                item.children
                    .iter()
                    .for_each(|each| self.declare_inner(each, flags));
            }
        }
    }

    fn declare_named(&mut self, item: &SyntaxNode, kind: BindingKind, flags: &BTreeSet<BindingFlag>) {
        if let Some(identifier) = child(item, "identifier") {
            self.builder
                .declare(&name(identifier), kind, identifier.span, flags.clone());
        }
    }

    fn extern_crate(&mut self, node: &SyntaxNode) {
        let identifier = match child(node, "asClause") {
            Some(alias) => child(alias, "identifier"),
            None => child(node, "crateRef").and_then(|c| find(c, "identifier")),
        };
        if let Some(identifier) = identifier {
            self.builder.declare(
                &name(identifier),
                BindingKind::Import,
                identifier.span,
                BTreeSet::from([BindingFlag::Hoisted]),
            );
        }
    }

    fn use_tree(&mut self, tree: &SyntaxNode, prefix: &[String], flags: &BTreeSet<BindingFlag>) {
        let path = child(tree, "simplePath");
        let mut segments = prefix.to_vec();
        if let Some(path) = path {
            segments.extend(children(path, "simplePathSegment").map(text));
        }
        if has(tree, "'{'") {
            children(tree, "useTree").for_each(|c| self.use_tree(c, &segments, flags));
        } else if has(tree, "'*'") {
            let current = self.builder.current();
            self.builder.mark_open(current);
        } else if let Some(path) = path {
            self.imported_name(tree, path, &segments, flags);
        }
    }

    fn imported_name(
        &mut self,
        tree: &SyntaxNode,
        path: &SyntaxNode,
        segments: &[String],
        flags: &BTreeSet<BindingFlag>,
    ) {
        let Some(last) = children(path, "simplePathSegment").last() else {
            return;
        };
        if has(tree, "'_'") {
            return;
        }
        let last_text = text(last);
        let own = last_text == "self";
        let member = if own { String::new() } else { last_text };
        let from = &segments[..segments.len() - 1];
        let alias = child(tree, "identifier");
        let plain = if own {
            from.last().cloned().unwrap_or_default()
        } else {
            member.clone()
        };
        let imported = alias.map_or(plain, name);
        let at = alias.map_or(last.span, |a| a.span);
        let origin = ImportOrigin {
            specifier: from.join("::"),
            member,
            site: path.span,
        };
        self.builder
            .declare_import(&imported, at, origin, flags.clone());
    }
}
