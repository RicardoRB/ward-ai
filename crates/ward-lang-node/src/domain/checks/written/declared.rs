//! The type that a declaration of the file gives a name, a field or a new object.

use super::Written;
use super::functions::{annotation, names_a_parameter, type_parameter_names};
use super::syntax::{child, declared_name, fields, initial_value, joined, this_class, unwrap};
use super::types::union;
use super::values::Trail;
use crate::domain::checks::type_text::written_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::BindingKind;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

impl Written<'_> {
    /// `ty`, unless it is a type parameter of something around the place.
    pub(super) fn known_type(&self, ty: &str, ancestors: &[&SyntaxNode]) -> Option<String> {
        let generics: Vec<String> = ancestors.iter().flat_map(|node| type_parameter_names(node)).collect();
        (!ty.is_empty() && !names_a_parameter(ty, &generics)).then(|| ty.to_owned())
    }

    /// `new Name<...>(...)` of a class, an import or a global.
    pub(super) fn constructed(&self, value: &SyntaxNode) -> Option<String> {
        let name = value.children.get(1)?;
        self.constructed_from(name, child(value, "typeArguments"))
    }

    pub(super) fn constructed_from(&self, name: &SyntaxNode, type_arguments: Option<&SyntaxNode>) -> Option<String> {
        let leaf = unwrap(name);
        if leaf.kind != "Identifier" {
            return None;
        }
        let class = match self.binding(leaf) {
            None => self.index.scopes.is_some(),
            Some(binding) => matches!(binding.kind, BindingKind::Class | BindingKind::Import),
        };
        if !class {
            return None;
        }
        let name = leaf_text(leaf);
        match type_arguments {
            Some(arguments) => Some(format!("{name}{}", written_text(arguments))),
            None if name == "Promise" => Some("Promise<unknown>".to_owned()),
            None => Some(name.to_owned()),
        }
    }

    /// A name: what its declaration is annotated with, or the value it keeps.
    pub(super) fn named(&self, leaf: &SyntaxNode, trail: &mut Trail) -> Option<String> {
        let binding = self.binding(leaf)?;
        if !matches!(binding.kind, BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter) {
            return None;
        }
        // a second declaration of the name may give it another value
        if self.index.declarations_of(binding) != 1 {
            return None;
        }
        let declared = binding.declaration.start_offset();
        let declaration = self.index.declarations.get(&declared)?;
        let node = declaration.node;
        if let Some(written) = annotation(node) {
            return self.annotated(node, written, &declaration.ancestors);
        }
        if node.kind != "variableDeclaration" || self.index.reassigned.contains(&declared) {
            return None;
        }
        self.value_type(initial_value(node)?, &declaration.ancestors, trail)
    }

    /// The type the declaration of a name is annotated with, and nothing for a name whose type is
    /// only that of its value.
    #[must_use]
    pub fn annotation_of(&self, name: &SyntaxNode) -> Option<String> {
        let binding = self.binding(name)?;
        let named = matches!(binding.kind, BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter);
        if !named || self.index.declarations_of(binding) != 1 {
            return None;
        }
        let declaration = self.index.declarations.get(&binding.declaration.start_offset())?;
        let written = annotation(declaration.node)?;
        self.annotated(declaration.node, written, &declaration.ancestors)
    }

    /// The type an annotation writes; an optional parameter or field may also be `undefined`.
    fn annotated(&self, node: &SyntaxNode, written: &SyntaxNode, ancestors: &[&SyntaxNode]) -> Option<String> {
        let ty = self.known_type(&self.expanded(&written_text(written)), ancestors)?;
        let optional = child(node, "'?'").is_some();
        Some(if optional { union([ty.as_str(), "undefined"]) } else { ty })
    }

    /// `this.name`, of a field or a parameter property of the class around.
    pub(super) fn field_type(&self, object: &SyntaxNode, name: &str, ancestors: &[&SyntaxNode], trail: &mut Trail) -> Option<String> {
        if joined(object) != "this" {
            return None;
        }
        let (class, element) = this_class(ancestors)?;
        let statics = super::syntax::is_static(element);
        let named: Vec<&SyntaxNode> = fields(class)
            .into_iter()
            .filter(|field| declared_name(field).is_some_and(|leaf| leaf_text(leaf) == name))
            .filter(|field| is_static_field(class, field) == statics)
            .collect();
        let [field] = named[..] else { return None };
        if child(field, "callSignature").is_some() {
            return None;
        }
        if let Some(written) = annotation(field) {
            return self.annotated(field, written, &[class]);
        }
        if assigns_member(class, name) {
            return None;
        }
        self.value_type(initial_value(field)?, &[class], trail)
    }
}

/// Whether the field of `class` is `static`.
fn is_static_field(class: &SyntaxNode, field: &SyntaxNode) -> bool {
    super::syntax::class_elements(class).into_iter().any(|element| {
        super::syntax::is_static(element) && element.children.iter().any(|member| std::ptr::eq(member, field))
    })
}

/// Whether the class assigns a member named `name` anywhere.
fn assigns_member(class: &SyntaxNode, name: &str) -> bool {
    let mut work = vec![class];
    while let Some(node) = work.pop() {
        if let [target, operator, _] = node.children.as_slice()
            && matches!(operator.kind.as_str(), "'='" | "assignmentOperator")
            && target.children.len() > 2
            && leaves(target).last().is_some_and(|leaf| leaf_text(leaf) == name)
        {
            return true;
        }
        work.extend(&node.children);
    }
    false
}
