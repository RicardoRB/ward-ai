//! The functions and properties of a Kotlin class, object or file as API members. A property is
//! its accessors: a getter, and a setter for a `var`, so a `var` that becomes a `val` loses one.

use super::super::syntax::{child, children, find, has_token, text};
use super::types::{Modifiers, Refs, array, declare, inferred, type_parameter_names, unit};
use ward_analysis_api::domain::api::{
    ApiModifier, ApiModifiers,
    ApiLocation, ApiMember, ApiMemberKind, ApiParameter, ApiTypeParameter, ApiTypeRef,
    ApiVisibility,
};
use ward_analysis_api::domain::ir::SyntaxNode;

const PARAMETER_LIST: &str = "functionValueParameters";
const PARAMETER: &str = "functionValueParameter";
const TYPE: &str = "type";
const BODY: &str = "functionBody";
const NAME: &str = "simpleIdentifier";
const IS: &str = "is";

/// Where a declaration starts.
pub(super) fn location(path: &str, node: &SyntaxNode) -> ApiLocation {
    ApiLocation {
        path: path.to_owned(),
        line: node.span.start_line(),
        column: node.span.start_column(),
    }
}

/// The parameters of a function or secondary constructor, in order.
pub(super) fn parameters_of(function: &SyntaxNode, inner: &Refs<'_>) -> Vec<ApiParameter> {
    holders(function).into_iter().map(|holder| parameter(holder, inner)).collect()
}

fn holders(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    children(function, PARAMETER_LIST)
        .into_iter()
        .flat_map(|list| children(list, PARAMETER))
        .collect()
}

/// A parameter; the type of a `vararg` is the array of its element type.
pub(super) fn parameter(holder: &SyntaxNode, inner: &Refs<'_>) -> ApiParameter {
    let type_ref = find(holder, TYPE).map_or_else(inferred, |written| inner.of(written));
    let vararg = Modifiers::of(holder).has("vararg");
    ApiParameter {
        type_ref: if vararg { array(&type_ref) } else { type_ref },
        has_default: has_token(holder, "="),
    }
}

/// What the modifiers of a member say about overriding: members of a class are closed unless
/// `open`, `abstract` or `override`, and members of an interface are open.
#[derive(Clone, Copy)]
struct Modality {
    in_interface: bool,
}

impl Modality {
    fn is_final(self, modifiers: &Modifiers) -> bool {
        if self.in_interface {
            return false;
        }
        let open = modifiers.has("open") || modifiers.has("abstract") || modifiers.has("override");
        modifiers.has("final") || !open
    }

    fn is_abstract(self, modifiers: &Modifiers, body: bool) -> bool {
        modifiers.has("abstract") || self.in_interface && !body
    }

    fn is_default(self, modifiers: &Modifiers, body: bool) -> bool {
        self.in_interface && body && !modifiers.has("private")
    }
}

/// Reads the members of one class, object or file.
pub(super) struct Members<'p, 'a> {
    path: &'p str,
    refs: Refs<'a>,
    modality: Modality,
}

/// A property with what its accessors need.
struct Property {
    name: String,
    type_ref: ApiTypeRef,
    mutable: bool,
    modifiers: Modifiers,
    setter_visibility: ApiVisibility,
    type_parameters: Vec<ApiTypeParameter>,
    getter_body: bool,
    setter_body: bool,
}

/// One accessor of a property: a getter or a setter.
struct Accessor {
    name: String,
    parameters: Vec<ApiParameter>,
    type_ref: ApiTypeRef,
    body: bool,
    visibility: ApiVisibility,
}

impl<'p, 'a> Members<'p, 'a> {
    pub(super) const fn new(path: &'p str, refs: Refs<'a>, in_interface: bool) -> Self {
        Self {
            path,
            refs,
            modality: Modality { in_interface },
        }
    }

    /// The members a function or property declaration introduces; none for other nodes.
    pub(super) fn of(&self, declaration: &SyntaxNode) -> Vec<ApiMember> {
        match declaration.kind.as_str() {
            "functionDeclaration" => self.function(declaration).into_iter().collect(),
            "propertyDeclaration" => self.property(declaration),
            _ => Vec::new(),
        }
    }

    /// The accessors of a `val` or `var` constructor parameter.
    pub(super) fn constructor_property(&self, parameter: &SyntaxNode) -> Vec<ApiMember> {
        let modifiers = Modifiers::of(parameter);
        let type_ref = child(parameter, TYPE).map_or_else(inferred, |written| self.refs.of(written));
        let visibility = modifiers.visibility();
        let property = Property {
            name: child(parameter, NAME).map(text).unwrap_or_default(),
            type_ref,
            mutable: has_token(parameter, "var"),
            modifiers,
            setter_visibility: visibility,
            type_parameters: Vec::new(),
            getter_body: false,
            setter_body: false,
        };
        self.accessors(&property, &[], &location(self.path, parameter))
    }

    fn declared(&self, owner: &SyntaxNode) -> (Refs<'a>, Vec<ApiTypeParameter>) {
        let scoped = self
            .refs
            .with_scope(self.refs.scope.with_variables(&type_parameter_names(owner)));
        declare(owner, "M", &scoped)
    }

    fn function(&self, function: &SyntaxNode) -> Option<ApiMember> {
        let name = child(function, "identifier").map(text).unwrap_or_default();
        if name.is_empty() {
            return None;
        }
        let modifiers = Modifiers::of(function);
        let (inner, type_parameters) = self.declared(function);
        let body = child(function, BODY).is_some();
        let mut parameters: Vec<ApiParameter> = receiver(function)
            .map(|written| ApiParameter {
                type_ref: inner.of(written),
                has_default: false,
            })
            .into_iter()
            .collect();
        parameters.extend(parameters_of(function, &inner));
        Some(ApiMember {
            kind: ApiMemberKind::Method,
            name,
            visibility: modifiers.visibility(),
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Final, self.modality.is_final(&modifiers))
                .with(ApiModifier::Abstract, self.modality.is_abstract(&modifiers, body))
                .with(ApiModifier::Default, self.modality.is_default(&modifiers, body))
                .with(ApiModifier::Varargs, holders(function).into_iter().any(|holder| Modifiers::of(holder).has("vararg"))),
            type_parameters,
            parameters,
            type_ref: returns(function, &inner),
            location: location(self.path, function),
        })
    }

    fn property(&self, property: &SyntaxNode) -> Vec<ApiMember> {
        let Some(variable) = child(property, "variableDeclaration") else {
            return Vec::new();
        };
        let (inner, type_parameters) = self.declared(property);
        let getter = child(property, "getter");
        let setter = child(property, "setter");
        let modifiers = Modifiers::of(property);
        let type_ref = child(variable, TYPE)
            .or_else(|| getter.and_then(|found| child(found, TYPE)))
            .map_or_else(inferred, |written| inner.of(written));
        let visibility = modifiers.visibility();
        let receiver: Vec<ApiParameter> = receiver(property)
            .map(|written| ApiParameter {
                type_ref: inner.of(written),
                has_default: false,
            })
            .into_iter()
            .collect();
        let found = Property {
            name: child(variable, NAME).map(text).unwrap_or_default(),
            type_ref,
            mutable: has_token(property, "var"),
            setter_visibility: setter.map_or(visibility, |found| {
                Modifiers::of(found).visibility_or(visibility)
            }),
            modifiers,
            type_parameters,
            getter_body: getter.is_some_and(has_body),
            setter_body: setter.is_some_and(has_body),
        };
        self.accessors(&found, &receiver, &location(self.path, property))
    }

    fn accessors(
        &self,
        property: &Property,
        receiver: &[ApiParameter],
        at: &ApiLocation,
    ) -> Vec<ApiMember> {
        if property.name.is_empty() {
            return Vec::new();
        }
        let getter = Accessor {
            name: getter_name(&property.name),
            parameters: receiver.to_vec(),
            type_ref: property.type_ref.clone(),
            body: property.getter_body,
            visibility: property.modifiers.visibility(),
        };
        let mut found = vec![self.member(property, getter, at)];
        if property.mutable {
            let mut parameters = receiver.to_vec();
            parameters.push(ApiParameter {
                type_ref: property.type_ref.clone(),
                has_default: false,
            });
            let setter = Accessor {
                name: setter_name(&property.name),
                parameters,
                type_ref: unit(),
                body: property.setter_body,
                visibility: property.setter_visibility,
            };
            found.push(self.member(property, setter, at));
        }
        found
    }

    fn member(&self, property: &Property, accessor: Accessor, at: &ApiLocation) -> ApiMember {
        ApiMember {
            kind: ApiMemberKind::Method,
            name: accessor.name,
            visibility: accessor.visibility,
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Final, self.modality.is_final(&property.modifiers))
                .with(ApiModifier::Abstract, self.modality.is_abstract(&property.modifiers, accessor.body))
                .with(ApiModifier::Default, self.modality.is_default(&property.modifiers, accessor.body)),
            type_parameters: property.type_parameters.clone(),
            parameters: accessor.parameters,
            type_ref: accessor.type_ref,
            location: at.clone(),
        }
    }
}

/// The receiver type of an extension, written before the parameter list.
fn receiver(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    for node in &declaration.children {
        if node.kind == PARAMETER_LIST {
            return None;
        }
        if node.kind == TYPE || node.kind == "receiverType" {
            return Some(node);
        }
    }
    None
}

/// The declared return type; `Unit` for a block or no body, unknown for `= expr`.
fn returns(function: &SyntaxNode, inner: &Refs<'_>) -> ApiTypeRef {
    let mut after_parameters = false;
    for node in &function.children {
        if node.kind == PARAMETER_LIST {
            after_parameters = true;
        } else if after_parameters && node.kind == TYPE {
            return inner.of(node);
        }
    }
    let expression = child(function, BODY).is_some_and(|body| child(body, "block").is_none());
    if expression { inferred() } else { unit() }
}

fn has_body(accessor: &SyntaxNode) -> bool {
    child(accessor, "block").is_some() || has_token(accessor, "=")
}

/// A property named `isX` has the getter `isX`; any other has `getX`.
fn getter_name(name: &str) -> String {
    if is_boolean_name(name) {
        name.to_owned()
    } else {
        format!("get{}", capitalized(name))
    }
}

fn setter_name(name: &str) -> String {
    if is_boolean_name(name) {
        format!("set{}", &name[IS.len()..])
    } else {
        format!("set{}", capitalized(name))
    }
}

fn is_boolean_name(name: &str) -> bool {
    name.strip_prefix(IS)
        .and_then(|rest| rest.chars().next())
        .is_some_and(char::is_uppercase)
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessor_names_follow_the_jvm_names_of_kotlin_properties() {
        assert_eq!(getter_name("name"), "getName");
        assert_eq!(setter_name("name"), "setName");
        assert_eq!(getter_name("isOpen"), "isOpen");
        assert_eq!(setter_name("isOpen"), "setOpen");
        assert_eq!(getter_name("island"), "getIsland");
    }
}
