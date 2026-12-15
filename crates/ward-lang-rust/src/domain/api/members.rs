//! The functions, fields, constants and variants of one Rust file as API members.

use super::refs::{TypeRefs, identifier, parameters, variables};
use crate::domain::trees::{child, children, find, leaf, text};
use ward_analysis_api::domain::api::{
    ApiModifier, ApiModifiers,
    ApiLocation, ApiMember, ApiMemberKind, ApiParameter, ApiTypeRef, ApiVisibility,
};
use ward_analysis_api::domain::ir::SyntaxNode;

const GENERICS: &str = "genericParams";
const TYPE: &str = "type_";
const UNIT: &str = "()";
const SIGNATURE_QUALIFIERS: [&str; 2] = ["async", "unsafe"];

/// Reads members of the file at `path`.
#[derive(Debug, Clone)]
pub(super) struct Members<'a> {
    pub path: &'a str,
    pub refs: TypeRefs<'a>,
}

impl Members<'_> {
    /// The function of a `function_` node; in a trait, one without a body is abstract.
    pub(super) fn function(&self, node: &SyntaxNode, public: bool, in_trait: bool) -> ApiMember {
        let generics = child(node, GENERICS);
        let own = Members { path: self.path, refs: self.refs.with(variables(generics)) };
        let params = child(node, "functionParameters");
        let method = params.is_some_and(|p| child(p, "selfParam").is_some());
        let has_body = child(node, "blockExpression").is_some();
        ApiMember {
            kind: ApiMemberKind::Method,
            name: identifier(node),
            visibility: visibility(public),
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Static, !method)
                .with(ApiModifier::Abstract, in_trait && !has_body)
                .with(ApiModifier::Default, in_trait && has_body),
            type_parameters: parameters(&self.refs, generics),
            parameters: own.parameters(params),
            type_ref: own.returned(node),
            location: self.at(child(node, "identifier").unwrap_or(node)),
        }
    }

    fn parameters(&self, params: Option<&SyntaxNode>) -> Vec<ApiParameter> {
        params.map_or_else(Vec::new, |node| {
            children(node, "functionParam")
                .filter_map(|param| find(param, TYPE))
                .map(|written| ApiParameter { type_ref: self.refs.of(written), has_default: false })
                .collect()
        })
    }

    fn returned(&self, function: &SyntaxNode) -> ApiTypeRef {
        let written = child(function, "functionReturnType")
            .and_then(|result| child(result, TYPE))
            .map_or_else(|| UNIT.to_owned(), |node| self.refs.text(node));
        let prefix: String = child(function, "functionQualifiers").map_or_else(String::new, |qualifiers| {
            SIGNATURE_QUALIFIERS
                .iter()
                .filter(|word| leaf(qualifiers, &format!("'{word}'")).is_some())
                .map(|word| format!("{word} "))
                .collect()
        });
        let plain = self.refs.reference(&written);
        ApiTypeRef { key: prefix + &plain.key, ..plain }
    }

    /// A field called `name` of the type written in `written`.
    pub(super) fn field(&self, name: String, written: &SyntaxNode, public: bool, is_static: bool, at: &SyntaxNode) -> ApiMember {
        self.value(name, self.refs.of(written), public, is_static, at)
    }

    /// An enum variant as a static field whose type is its payload.
    pub(super) fn variant(&self, item: &SyntaxNode) -> ApiMember {
        let payload = item.children.iter().find(|c| c.kind.starts_with("enumItem"));
        let written = payload.map_or_else(|| UNIT.to_owned(), |node| self.refs.text(node));
        let at = child(item, "identifier").unwrap_or(item);
        self.value(identifier(item), self.refs.reference(&written), true, true, at)
    }

    fn value(&self, name: String, type_ref: ApiTypeRef, public: bool, is_static: bool, at: &SyntaxNode) -> ApiMember {
        ApiMember {
            kind: ApiMemberKind::Field,
            name,
            visibility: visibility(public),
            modifiers: ApiModifiers::default().with(ApiModifier::Static, is_static),
            type_parameters: Vec::new(),
            parameters: Vec::new(),
            type_ref,
            location: self.at(at),
        }
    }

    /// Where `node` starts in the file.
    pub(super) fn at(&self, node: &SyntaxNode) -> ApiLocation {
        ApiLocation { path: self.path.to_owned(), line: node.span.start_line(), column: node.span.start_column() }
    }
}

/// Whether a `visibility` node is a plain `pub`.
pub(super) fn is_pub(visibility: Option<&SyntaxNode>) -> bool {
    visibility.is_some_and(|node| text(node) == "pub")
}

const fn visibility(public: bool) -> ApiVisibility {
    if public { ApiVisibility::Public } else { ApiVisibility::Package }
}
