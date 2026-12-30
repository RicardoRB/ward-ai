//! The signatures of the methods, and of the fields that hold a function, of the classes of the
//! file.

use super::Written;
use super::functions::Signature;
use super::syntax::{child, class_elements, declared_name, initial_value, is_function, is_static, joined, this_class, unwrap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::BindingKind;
use ward_analysis_engine::domain::check::leaf_text;

impl Written<'_> {
    /// The signature of a method, or of a field that holds a function, of the class around
    /// `ancestors`, called as `this.name()`.
    pub fn method_signature(&self, name: &str, ancestors: &[&SyntaxNode]) -> Option<Signature> {
        let (class, element) = this_class(ancestors)?;
        self.member_signature(class, is_static(element), name)
    }

    /// The signature of a static method or function field of a class of the file, called as
    /// `Class.name()`.
    #[must_use]
    pub fn static_signature(&self, class: &SyntaxNode, name: &str) -> Option<Signature> {
        let class = unwrap(class);
        let binding = self.binding(class).filter(|binding| binding.kind == BindingKind::Class)?;
        let declared = self.index.class_nodes.get(&binding.declaration.start_offset())?;
        self.member_signature(declared, true, name)
    }

    fn member_signature(&self, class: &SyntaxNode, statics: bool, name: &str) -> Option<Signature> {
        let named: Vec<&SyntaxNode> = class_elements(class)
            .into_iter()
            .filter(|member| is_static(member) == statics && member_name(member).is_some_and(|found| found == name))
            .collect();
        let [only] = named[..] else { return None };
        let method = member_of(only)?;
        let accessor = ["getter", "setter", "getAccessor", "setAccessor"].iter().any(|kind| child(method, kind).is_some());
        if accessor {
            return None;
        }
        if method.kind == "methodDefinition" || child(method, "callSignature").is_some() {
            return Some(self.signature(method, None));
        }
        let value = unwrap(initial_value(method)?);
        // the type parameters of a generic arrow stand beside the value, not inside it
        let holder = child(method, "initializer").unwrap_or(method);
        is_function(value).then(|| self.signature(value, Some(holder)))
    }
}

/// The member a class element declares.
fn member_of(element: &SyntaxNode) -> Option<&SyntaxNode> {
    element.children.iter().find(|part| {
        matches!(part.kind.as_str(), "propertyMemberDeclaration" | "methodDefinition" | "fieldDefinition")
    })
}

/// The name of the method or field of a class element.
fn member_name(element: &SyntaxNode) -> Option<String> {
    let member = member_of(element)?;
    let accessor = child(member, "getAccessor").or_else(|| child(member, "setAccessor"));
    let named = accessor.and_then(|accessor| accessor.children.first()).or_else(|| child(member, "getter")).or_else(|| child(member, "setter"));
    if let Some(named) = named {
        return child(named, "classElementName").map(joined);
    }
    declared_name(member).map(|name| leaf_text(name).to_owned())
}
