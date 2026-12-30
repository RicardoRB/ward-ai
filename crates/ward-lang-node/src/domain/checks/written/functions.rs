//! What the declaration of a function or a method of the file writes: its parameters, type
//! parameters and result.

use super::Written;
use super::syntax::{child, initial_value, is_function, only_child_chain};
use super::types::members;
use crate::domain::checks::type_text::written_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::BindingKind;
use ward_analysis_engine::domain::check::{Visit, leaf_text, leaves};

/// One parameter of a written signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenParameter {
    /// The written type, with the aliases of the file expanded; none for an unannotated one.
    pub type_text: Option<String>,
    /// Whether it takes the remaining arguments.
    pub rest: bool,
    /// Whether a call may leave it out.
    pub optional: bool,
}

/// What a function declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The parameters, without `this`.
    pub parameters: Vec<WrittenParameter>,
    /// The names of its type parameters: a type written as one of them is no known type.
    pub type_parameters: Vec<String>,
    /// The type of the result of a call, when written or `async`, and no type parameter.
    pub returns: Option<String>,
}

impl<'u> Written<'u> {
    /// The node that declares the signature of a callee that is a name: the one function
    /// declaration of that name, the function a never reassigned variable holds, or the function
    /// type the variable is annotated with. None when overloaded.
    #[must_use]
    pub fn function_of(&self, callee: &SyntaxNode) -> Option<&'u SyntaxNode> {
        self.declared_function(callee).map(|(node, _)| node)
    }

    /// The parameters of the function a callee names.
    #[must_use]
    pub fn parameters_of(&self, callee: &SyntaxNode) -> Option<Vec<WrittenParameter>> {
        self.signature_of(callee).map(|signature| signature.parameters)
    }

    /// The signature of the function a callee names.
    #[must_use]
    pub fn signature_of(&self, callee: &SyntaxNode) -> Option<Signature> {
        let (node, outer) = self.declared_function(callee)?;
        Some(self.signature(node, outer))
    }

    /// The signature of every overload of the function a name calls, empty when it is not
    /// overloaded.
    #[must_use]
    pub fn overload_signatures(&self, callee: &SyntaxNode) -> Vec<Signature> {
        let Some(binding) = self.binding(super::syntax::unwrap(callee)) else { return Vec::new() };
        let found = self.index.overloads(binding.declaration.start_offset());
        if found.len() < 2 {
            return Vec::new();
        }
        found.into_iter().map(|node| self.signature(node, None)).collect()
    }

    /// The function node, and the variable declaration that holds it.
    fn declared_function(&self, callee: &SyntaxNode) -> Option<(&'u SyntaxNode, Option<&'u SyntaxNode>)> {
        let callee = super::syntax::unwrap(callee);
        if callee.kind != "Identifier" {
            return None;
        }
        let binding = self.binding(callee)?;
        let declared = binding.declaration.start_offset();
        if self.index.reassigned.contains(&declared) || self.index.declarations_of(binding) != 1 || self.index.is_overloaded(declared) {
            return None;
        }
        match binding.kind {
            BindingKind::Function => self.index.functions.get(&declared).map(|visit| (visit.node, None)),
            BindingKind::Variable | BindingKind::Constant => {
                self.index.declarations.get(&declared).and_then(held_function)
            }
            _ => None,
        }
    }

    pub(super) fn signature(&self, node: &SyntaxNode, outer: Option<&SyntaxNode>) -> Signature {
        let head = child(node, "callSignature").unwrap_or(node);
        let mut type_parameters = type_parameter_names(head);
        type_parameters.extend(outer.map(type_parameter_names).unwrap_or_default());
        let parameters = parameter_nodes(node, head).into_iter().filter_map(|part| self.parameter(part)).collect();
        let returns = self.result_of(node, head, &type_parameters);
        Signature { parameters, type_parameters, returns }
    }

    fn parameter(&self, part: &SyntaxNode) -> Option<WrittenParameter> {
        let part = if part.kind == "parameter" { part.children.first()? } else { part };
        if leaves(part).first().is_some_and(|leaf| leaf_text(leaf) == "this") {
            return None;
        }
        let rest = matches!(part.kind.as_str(), "restParameter" | "lastFormalParameterArg");
        let optional = ["'?'", "'='", "initializer"].iter().any(|kind| child(part, kind).is_some());
        let type_text = annotation(part).map(|ty| self.expanded(&written_text(ty)));
        Some(WrittenParameter { type_text, rest, optional })
    }

    fn result_of(&self, node: &SyntaxNode, head: &SyntaxNode, type_parameters: &[String]) -> Option<String> {
        let written = if node.kind == "functionType" { child(node, "type_") } else { annotation(head) };
        let Some(written) = written else {
            let words = child(node, "propertyMemberBase").unwrap_or(node);
            let is_async = child(words, "'async'").is_some();
            let generator = child(node, "'*'").is_some();
            return (is_async && !generator).then(|| "Promise<unknown>".to_owned());
        };
        let text = written_text(written);
        if text.starts_with("asserts ") {
            return None;
        }
        if text.contains(" is ") {
            return Some("boolean".to_owned());
        }
        let text = self.expanded(&text);
        (!names_a_parameter(&text, type_parameters)).then_some(text)
    }
}

/// Whether a member of the type is one of the type parameters.
pub(super) fn names_a_parameter(ty: &str, type_parameters: &[String]) -> bool {
    members(ty).iter().any(|member| type_parameters.iter().any(|name| name == member))
}

/// The names of the type parameters a node declares.
pub(crate) fn type_parameter_names(node: &SyntaxNode) -> Vec<String> {
    let head = child(node, "callSignature").unwrap_or(node);
    child(head, "typeParameters")
        .and_then(|parameters| child(parameters, "typeParameterList"))
        .map(|list| {
            list.children
                .iter()
                .filter(|part| part.kind == "typeParameter")
                .filter_map(|part| leaves(part).into_iter().map(leaf_text).find(|word| *word != "const"))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The type a node is annotated with.
pub(super) fn annotation(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, "typeAnnotation").and_then(|annotation| annotation.children.last())
}

/// The function of a variable: the function type it is annotated with, or else its value.
fn held_function<'u>(declaration: &Visit<'u>) -> Option<(&'u SyntaxNode, Option<&'u SyntaxNode>)> {
    let node = declaration.node;
    if let Some(written) = annotation(node) {
        let written = only_child_chain(written);
        return (written.kind == "functionType").then_some((written, None));
    }
    let value = super::syntax::unwrap(initial_value(node)?);
    is_function(value).then_some((value, Some(node)))
}

fn parameter_nodes<'a>(node: &'a SyntaxNode, head: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    let arrow = child(node, "arrowFunctionParameters");
    let owner = arrow.unwrap_or(head);
    let list = child(owner, "parameterList").or_else(|| child(owner, "formalParameterList"));
    let Some(list) = list else {
        // `x => x` has a bare name, which is a parameter
        return arrow.and_then(|arrow| child(arrow, "propertyName")).into_iter().collect();
    };
    list.children.iter().filter(|part| !part.children.is_empty()).collect()
}
