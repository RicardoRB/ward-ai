//! The sites of the parameters of a method or lambda: each with its annotations.

use super::names::identifier_of;
use super::site_parts::formals_in;
use super::sites::JavaSites;
use super::syntax::{first_of, parts, text};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, SyntaxNode};

impl JavaSites {
    pub(super) fn parameters(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut formals = Vec::new();
        formals_in(node, &mut formals);
        let mut found = Vec::new();
        for formal in formals {
            self.parameter(formal, &mut found);
        }
        found
    }

    fn parameter(&self, formal: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let inner = parts(formal);
        let Some(id) = first_of(&inner, "variableDeclaratorId") else {
            return;
        };
        let name = identifier_of(Some(id)).map(text).unwrap_or_default();
        let ty = first_of(&inner, "typeType");
        if let Some(ty) = ty {
            self.state
                .borrow_mut()
                .declared
                .insert(name.clone(), text(ty));
        }
        let mut annotations = Vec::new();
        self.collect_annotations(formal, &mut annotations);
        if !annotations.is_empty() {
            found.push(FlowSite {
                kind: FlowSiteKind::Parameter,
                name: name.into(),
                qualifier: Default::default(),
                receiver_type: ty.and_then(|t| self.types.resolve(&text(t))).map(Into::into),
                annotations: annotations.into(),
                arguments: Default::default(),
                span: formal.span,
            });
        }
    }

    fn collect_annotations(&self, node: &SyntaxNode, found: &mut Vec<String>) {
        for child in &node.children {
            if child.kind == "annotation" {
                if let Some(name) = first_of(&parts(child), "qualifiedName") {
                    let compact: String = text(name).split_whitespace().collect();
                    found.push(self.types.annotation(&compact));
                }
            } else {
                self.collect_annotations(child, found);
            }
        }
    }
}
