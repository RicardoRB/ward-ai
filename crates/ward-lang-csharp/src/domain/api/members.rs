//! The members of a C# type: methods, constructors, fields and constants, and the members that
//! compile to methods (`get_X`, `set_X`, `add_X`, `remove_X`, operators), as in the assembly.

use super::refs::{Modifiers, Refs, is_varargs, names, void};
use crate::domain::syntax::{IDENTIFIER, child, children, name, text};
use ward_analysis_api::domain::api::{
    ApiLocation, ApiMember, ApiMemberKind, ApiModifier, ApiModifiers, ApiParameter, ApiTypeParameter, ApiTypeRef, ApiVisibility,
};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE: &str = "type_";
const PARAMETERS: &str = "parameter_list";
const MEMBER_NAME: &str = "member_name";

/// The type whose members are read.
pub struct Owner {
    pub path: String,
    /// Members of an interface are public unless stated.
    pub is_interface: bool,
    /// No member of a struct can be overridden.
    pub is_struct: bool,
    pub refs: Refs,
}

impl Owner {
    fn default_visibility(&self) -> ApiVisibility {
        if self.is_interface { ApiVisibility::Public } else { ApiVisibility::Private }
    }
}

/// A member being read: collects what the declaration says, then maps it to an [`ApiMember`].
pub struct Draft<'o> {
    kind: ApiMemberKind,
    name: String,
    mods: Modifiers,
    owner: &'o Owner,
    location: ApiLocation,
    type_parameters: Vec<ApiTypeParameter>,
    parameters: Vec<ApiParameter>,
    type_ref: ApiTypeRef,
    varargs: bool,
    bodyless: bool,
    constant: bool,
}

impl<'o> Draft<'o> {
    pub fn new(kind: ApiMemberKind, name: String, mods: Modifiers, owner: &'o Owner, at: &SyntaxNode) -> Self {
        let location = ApiLocation { path: owner.path.clone(), line: at.span.start_line(), column: at.span.start_column() };
        Self {
            kind,
            name,
            mods,
            owner,
            location,
            type_parameters: Vec::new(),
            parameters: Vec::new(),
            type_ref: void(),
            varargs: false,
            bodyless: false,
            constant: false,
        }
    }

    #[must_use]
    pub fn signature(mut self, type_parameters: Vec<ApiTypeParameter>, parameters: Vec<ApiParameter>, type_ref: ApiTypeRef) -> Self {
        self.type_parameters = type_parameters;
        self.parameters = parameters;
        self.type_ref = type_ref;
        self
    }

    #[must_use]
    pub fn varargs(mut self, value: bool) -> Self {
        self.varargs = value;
        self
    }

    /// Marks a member that has no body, so an interface member of it is abstract.
    #[must_use]
    pub fn bodyless(mut self, value: bool) -> Self {
        self.bodyless = value;
        self
    }

    /// Marks a constant: a static field that cannot be reassigned.
    #[must_use]
    pub fn constant(mut self) -> Self {
        self.constant = true;
        self
    }

    pub fn build(self) -> ApiMember {
        let is_static = self.constant || self.mods.has("static");
        let interface_body = self.owner.is_interface && self.kind == ApiMemberKind::Method && !is_static;
        ApiMember {
            kind: self.kind,
            visibility: self.mods.visibility(self.owner.default_visibility()),
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Static, is_static)
                .with(ApiModifier::Final, self.is_final(is_static))
                .with(ApiModifier::Abstract, self.mods.has("abstract") || interface_body && self.bodyless)
                .with(ApiModifier::Default, interface_body && !self.bodyless)
                .with(ApiModifier::Varargs, self.varargs),
            name: self.name,
            type_parameters: self.type_parameters,
            parameters: self.parameters,
            type_ref: self.type_ref,
            location: self.location,
        }
    }

    fn is_final(&self, is_static: bool) -> bool {
        let mods = &self.mods;
        if self.kind == ApiMemberKind::Field {
            return self.constant || mods.has("readonly");
        }
        if self.kind != ApiMemberKind::Method || is_static || self.owner.is_interface {
            return false;
        }
        self.owner.is_struct || mods.has("sealed") || !(mods.has("virtual") || mods.has("abstract") || mods.has("override"))
    }
}

/// The API members `declaration`, a `member_declaration` whose body is `body`, declares.
pub fn read(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode) -> Vec<ApiMember> {
    let mods = Modifiers::of(declaration);
    match body.kind.as_str() {
        "method_declaration" => method(owner, declaration, body, mods),
        "constructor_declaration" => constructor(owner, declaration, body, mods),
        "field_declaration" => fields(owner, declaration, body, &mods, false),
        "constant_declaration" => fields(owner, declaration, body, &mods, true),
        "property_declaration" => property(owner, declaration, body, &mods),
        "indexer_declaration" => indexer(owner, declaration, body, &mods),
        "event_declaration" => event(owner, declaration, body, &mods),
        "operator_declaration" => operator(owner, declaration, body, mods),
        _ => Vec::new(),
    }
}

/// An explicit interface implementation (`IFoo.Bar`) is reached through the interface.
fn is_qualified(member_name: &SyntaxNode) -> bool {
    children(member_name, IDENTIFIER).count() > 1
}

fn method(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: Modifiers) -> Vec<ApiMember> {
    let (Some(member_name), Some(returned)) = (child(body, MEMBER_NAME), child(body, "return_type")) else {
        return Vec::new();
    };
    if is_qualified(member_name) {
        return Vec::new();
    }
    let type_names = type_names(body, member_name);
    let refs = owner.refs.with_method_variables(&type_names);
    let parameters = child(body, PARAMETERS);
    let bodyless = child(body, "method_body").is_none_or(|b| text(b) == ";");
    let clauses: Vec<&SyntaxNode> = children(body, "type_parameter_constraints_clause").collect();
    vec![
        Draft::new(ApiMemberKind::Method, name(member_name).map(text).unwrap_or_default(), mods, owner, declaration)
            .signature(refs.type_parameters(&type_names, &clauses), refs.parameters(parameters), refs.type_of(returned))
            .varargs(is_varargs(parameters))
            .bodyless(bodyless)
            .build(),
    ]
}

/// The grammar reads `M<T>` as a member name with type arguments, so look there too.
fn type_names(body: &SyntaxNode, member_name: &SyntaxNode) -> Vec<String> {
    let declared = names(child(body, "type_parameter_list"));
    if !declared.is_empty() {
        return declared;
    }
    child(member_name, "type_argument_list")
        .map(|list| children(list, "type_argument").map(text).collect())
        .unwrap_or_default()
}

fn constructor(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: Modifiers) -> Vec<ApiMember> {
    if mods.has("static") {
        return Vec::new();
    }
    let parameters = child(body, PARAMETERS);
    vec![
        Draft::new(ApiMemberKind::Constructor, ApiMember::CONSTRUCTOR.to_owned(), mods, owner, declaration)
            .signature(Vec::new(), owner.refs.parameters(parameters), void())
            .varargs(is_varargs(parameters))
            .build(),
    ]
}

fn fields(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: &Modifiers, constant: bool) -> Vec<ApiMember> {
    let Some(declared) = child(body, TYPE) else {
        return Vec::new();
    };
    let type_ref = owner.refs.type_of(declared);
    declared_names(body)
        .into_iter()
        .map(|field| {
            let draft = Draft::new(ApiMemberKind::Field, field, mods.clone(), owner, declaration)
                .signature(Vec::new(), Vec::new(), type_ref.clone());
            if constant { draft.constant() } else { draft }.build()
        })
        .collect()
}

/// The declared names of a field, constant or event declaration.
fn declared_names(declaration: &SyntaxNode) -> Vec<String> {
    declaration
        .children
        .iter()
        .filter(|list| list.kind.ends_with("_declarators"))
        .flat_map(|list| list.children.iter().filter_map(|declarator| name(declarator).map(text)))
        .collect()
}

/// What a property or indexer is called, indexes by and has as type.
struct Shape {
    name: String,
    indexes: Vec<ApiParameter>,
    type_ref: ApiTypeRef,
}

fn property(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: &Modifiers) -> Vec<ApiMember> {
    let (Some(member_name), Some(declared)) = (child(body, MEMBER_NAME), child(body, TYPE)) else {
        return Vec::new();
    };
    if is_qualified(member_name) {
        return Vec::new();
    }
    let shape = Shape { name: text(member_name), indexes: Vec::new(), type_ref: owner.refs.type_of(declared) };
    accessors(owner, declaration, body, mods, &shape)
}

fn indexer(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: &Modifiers) -> Vec<ApiMember> {
    let Some(declared) = child(body, TYPE) else {
        return Vec::new();
    };
    let shape = Shape {
        name: "Item".to_owned(),
        indexes: owner.refs.parameters(child(body, PARAMETERS)),
        type_ref: owner.refs.type_of(declared),
    };
    accessors(owner, declaration, body, mods, &shape)
}

fn accessors(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: &Modifiers, shape: &Shape) -> Vec<ApiMember> {
    let Some(property_body) = child(body, "property_body") else {
        return Vec::new();
    };
    let declared: Vec<&SyntaxNode> = children(property_body, "accessor_declaration").collect();
    if declared.is_empty() {
        return vec![accessor(owner, declaration, mods.clone(), shape, "get", false)];
    }
    declared
        .into_iter()
        .map(|node| {
            let keyword = child(node, "accessor_keyword").map(text).unwrap_or_default();
            let bodyless = child(node, "accessor_body").is_none_or(|b| text(b) == ";");
            accessor(owner, declaration, mods.with_accessor(node), shape, &keyword, bodyless)
        })
        .collect()
}

fn accessor(owner: &Owner, declaration: &SyntaxNode, mods: Modifiers, shape: &Shape, keyword: &str, bodyless: bool) -> ApiMember {
    let getter = keyword == "get";
    let mut parameters = shape.indexes.clone();
    if !getter {
        parameters.push(ApiParameter { type_ref: shape.type_ref.clone(), has_default: false });
    }
    let prefix = if getter { "get_" } else { "set_" };
    let returned = if getter { shape.type_ref.clone() } else { void() };
    Draft::new(ApiMemberKind::Method, format!("{prefix}{}", shape.name), mods, owner, declaration)
        .signature(Vec::new(), parameters, returned)
        .bodyless(bodyless)
        .build()
}

fn event(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: &Modifiers) -> Vec<ApiMember> {
    let Some(declared) = child(body, TYPE) else {
        return Vec::new();
    };
    let type_ref = owner.refs.type_of(declared);
    let member_name = child(body, MEMBER_NAME);
    let events = member_name.map_or_else(|| declared_names(body), |n| vec![text(n)]);
    let mut found = Vec::new();
    for event in &events {
        for prefix in ["add_", "remove_"] {
            found.push(
                Draft::new(ApiMemberKind::Method, format!("{prefix}{event}"), mods.clone(), owner, declaration)
                    .signature(Vec::new(), vec![ApiParameter { type_ref: type_ref.clone(), has_default: false }], void())
                    .bodyless(member_name.is_none())
                    .build(),
            );
        }
    }
    found
}

fn operator(owner: &Owner, declaration: &SyntaxNode, body: &SyntaxNode, mods: Modifiers) -> Vec<ApiMember> {
    let Some(returned) = child(body, TYPE) else {
        return Vec::new();
    };
    let operator_name = match child(body, "overloadable_operator") {
        Some(symbol) => format!("operator {}", text(symbol)),
        None => format!("{} operator", body.children.first().map(text).unwrap_or_default()),
    };
    vec![
        Draft::new(ApiMemberKind::Method, operator_name, mods, owner, declaration)
            .signature(Vec::new(), owner.refs.parameters(child(body, PARAMETERS)), owner.refs.type_of(returned))
            .build(),
    ]
}
