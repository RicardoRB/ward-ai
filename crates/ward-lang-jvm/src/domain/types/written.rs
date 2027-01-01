//! Reads the types a Java source writes: `typeType` nodes, their arguments and the type
//! parameters a declaration declares.
use super::jtype::JType;
use super::model::TypeParam;
use super::scope::{Exists, TypeScope};
use super::syntax::{child, children, dimensions, has_token, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Reads written types in a scope.
#[derive(Clone, Copy)]
pub(super) struct Written<'a> {
    pub scope: &'a TypeScope,
    pub exists: Exists<'a>,
}

impl Written<'_> {
    /// The type a `typeType` node writes, none when a name does not resolve.
    pub(super) fn ty(&self, node: &SyntaxNode) -> Option<JType> {
        let base = node.children.iter().find_map(|part| match part.kind.as_str() {
            "primitiveType" => Some(JType::Primitive(text(part))),
            "classOrInterfaceType" => child(part, "classType").and_then(|found| self.class_type(found)),
            _ => None,
        })?;
        Some(JType::array_of(base, dimensions(node)))
    }

    /// The type of a `typeTypeOrVoid` node.
    pub(super) fn type_or_void(&self, node: &SyntaxNode) -> Option<JType> {
        Some(child(node, "typeType").and_then(|written| self.ty(written)).unwrap_or_else(|| JType::primitive("void")))
    }

    /// The names a `classType` node writes, such as `java`, `util` and `List`.
    pub(super) fn segments(&self, node: &SyntaxNode) -> Vec<String> {
        node.children.iter().flat_map(segments_of).collect()
    }

    /// The type a `classType` node writes.
    pub(super) fn class_type(&self, node: &SyntaxNode) -> Option<JType> {
        let segments = self.segments(node);
        let names: Vec<&str> = segments.iter().map(String::as_str).collect();
        if matches!(names.as_slice(), [only] if self.scope.is_variable(only)) {
            return Some(JType::Var(names[0].to_owned()));
        }
        let last = node.children.iter().rposition(|c| c.kind == "typeIdentifier").map_or(0, |at| at + 1);
        let args = node.children[last..]
            .iter()
            .find(|c| c.kind == "typeArguments")
            .map(|arguments| self.type_arguments(arguments))
            .unwrap_or_default();
        self.scope.resolve(self.exists, &names).map(|name| JType::Class { name, args })
    }

    /// The arguments; none when any one does not resolve, so the type is left raw.
    pub(super) fn type_arguments(&self, node: &SyntaxNode) -> Vec<JType> {
        children(node, "typeArgument").into_iter().map(|argument| self.argument(argument)).collect::<Option<Vec<_>>>().unwrap_or_default()
    }

    fn argument(&self, node: &SyntaxNode) -> Option<JType> {
        let written = child(node, "typeType");
        if !has_token(node, "?") {
            return written.and_then(|found| self.ty(found));
        }
        let Some(bound) = written else { return Some(JType::Wildcard { bound: None, upper: true }) };
        let upper = has_token(node, "extends");
        self.ty(bound).map(|found| JType::Wildcard { bound: Some(Box::new(found)), upper })
    }

    /// The types of a `typeList`; one that does not resolve is left out.
    pub(super) fn type_list(&self, node: &SyntaxNode) -> Vec<JType> {
        children(node, "typeType").into_iter().filter_map(|found| self.ty(found)).collect()
    }

    /// The type parameters the `typeParameters` child of `node` declares.
    pub(super) fn type_params(&self, node: &SyntaxNode) -> Vec<TypeParam> {
        let declared: Vec<&SyntaxNode> = child(node, "typeParameters").map(|found| children(found, "typeParameter")).unwrap_or_default();
        let named: Vec<TypeParam> = declared.iter().map(|each| TypeParam { name: super::syntax::name_of(each), bounds: Vec::new() }).collect();
        let inner = self.scope.with_type_params(&named);
        let reader = Written { scope: &inner, exists: self.exists };
        declared
            .iter()
            .map(|each| TypeParam {
                name: super::syntax::name_of(each),
                bounds: child(each, "typeBound").map(|bound| reader.type_list(bound)).unwrap_or_default(),
            })
            .collect()
    }
}

fn segments_of(part: &SyntaxNode) -> Vec<String> {
    match part.kind.as_str() {
        "packageName" => children(part, "identifier").into_iter().map(text).collect(),
        "typeIdentifier" => vec![text(part)],
        _ => Vec::new(),
    }
}
