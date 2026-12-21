//! The fields, methods and constructors of one Java type declaration, as API members.

use super::classes::{Entry, body_entries, is_type};
use super::jtype::{JType, TypeParameter, TypeRefs};
use super::scope::TypeScope;
use super::syntax::{child, children, find, has_token, name_of};
use super::types::{dimensions, type_of, type_or_void, type_parameters};
use ward_analysis_api::domain::api::{
    ApiModifier, ApiModifiers,
    ApiLocation, ApiMember, ApiMemberKind, ApiParameter, ApiVisibility,
};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) const PUBLIC: u32 = 0x1;
pub(super) const PRIVATE: u32 = 0x2;
pub(super) const PROTECTED: u32 = 0x4;
pub(super) const STATIC: u32 = 0x8;
pub(super) const FINAL: u32 = 0x10;
pub(super) const ABSTRACT: u32 = 0x400;
const VARARGS: u32 = 0x80;
const STRING: &str = "java.lang.String";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

impl Kind {
    pub(super) fn in_interface(self) -> bool {
        matches!(self, Self::Interface | Self::Annotation)
    }
}

pub(super) fn flags(modifiers: &[&SyntaxNode]) -> u32 {
    modifiers
        .iter()
        .filter(|m| find(m, "annotation").is_none())
        .map(|m| match super::syntax::text(m).as_str() {
            "public" => PUBLIC,
            "private" => PRIVATE,
            "protected" => PROTECTED,
            "static" => STATIC,
            "final" => FINAL,
            "abstract" => ABSTRACT,
            _ => 0,
        })
        .fold(0, |all, one| all | one)
}

pub(super) fn visibility(access: u32, top_level: bool, in_interface: bool) -> ApiVisibility {
    let private = access & PRIVATE != 0;
    if access & PUBLIC != 0 || !top_level && in_interface {
        return if private {
            ApiVisibility::Private
        } else {
            ApiVisibility::Public
        };
    }
    if access & PROTECTED != 0 {
        return ApiVisibility::Protected;
    }
    if private {
        ApiVisibility::Private
    } else {
        ApiVisibility::Package
    }
}

/// Reads the members of one class: its scope and refs, and where it is.
pub(super) struct MemberReader<'s, 'a> {
    pub path: &'s str,
    pub scope: &'s TypeScope<'a>,
    pub refs: &'s TypeRefs,
    pub owner: &'s str,
    pub kind: Kind,
    pub type_visibility: ApiVisibility,
    pub type_location: &'s ApiLocation,
}

struct Constants {
    fields: Vec<ApiMember>,
    methods: Vec<ApiMember>,
    components: Vec<(String, JType)>,
}

/// Reading the members of a type declaration.
impl MemberReader<'_, '_> {
    /// Every member, whatever its visibility, fields first.
    pub(super) fn members(&self, type_node: &SyntaxNode) -> Vec<ApiMember> {
        let entries = body_entries(type_node);
        let mut found = Constants {
            fields: Vec::new(),
            methods: Vec::new(),
            components: Vec::new(),
        };
        self.enum_constants(type_node, &mut found);
        self.record_components(type_node, &mut found);
        for entry in &entries {
            self.declared(entry, &mut found.fields, &mut found.methods);
        }
        self.implicit(&mut found);
        found.fields.extend(found.methods);
        found.fields
    }

    fn location(&self, node: &SyntaxNode) -> ApiLocation {
        ApiLocation {
            path: self.path.to_owned(),
            line: node.span.start_line(),
            column: node.span.start_column(),
        }
    }

    fn field(&self, name: &str, access: u32, type_: &JType, at: &SyntaxNode) -> ApiMember {
        ApiMember {
            kind: ApiMemberKind::Field,
            name: name.to_owned(),
            visibility: visibility(access, false, self.kind.in_interface()),
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Static, access & STATIC != 0)
                .with(ApiModifier::Final, access & FINAL != 0),
            type_parameters: Vec::new(),
            parameters: Vec::new(),
            type_ref: self.refs.of(type_),
            location: self.location(at),
        }
    }

    fn enum_constants(&self, type_node: &SyntaxNode, found: &mut Constants) {
        if self.kind != Kind::Enum {
            return;
        }
        let self_type = JType::class(self.owner);
        let access = PUBLIC | STATIC | FINAL;
        let listed = child(type_node, "enumConstants")
            .map(|list| children(list, "enumConstant"))
            .unwrap_or_default();
        for constant in listed {
            let name = name_of(constant);
            found
                .fields
                .push(self.field(&name, access, &self_type, constant));
        }
    }

    fn record_components(&self, type_node: &SyntaxNode, found: &mut Constants) {
        if self.kind != Kind::Record {
            return;
        }
        let list = child(type_node, "recordHeader").and_then(|h| child(h, "recordComponentList"));
        for component in list
            .map(|l| children(l, "recordComponent"))
            .unwrap_or_default()
        {
            let Some(type_) = child(component, "typeType").and_then(|t| type_of(t, self.scope))
            else {
                continue;
            };
            let name = name_of(component);
            found
                .fields
                .push(self.field(&name, PRIVATE | FINAL, &type_, component));
            found.components.push((name, type_));
        }
    }

    fn declared(&self, entry: &Entry, fields: &mut Vec<ApiMember>, methods: &mut Vec<ApiMember>) {
        let node = entry.declaration;
        match node.kind.as_str() {
            "fieldDeclaration" | "constDeclaration" => self.fields(entry, fields),
            "block" | "compactConstructorDeclaration" => {}
            _ if is_type(node) => {}
            _ => methods.extend(self.method(entry)),
        }
    }

    fn fields(&self, entry: &Entry, out: &mut Vec<ApiMember>) {
        let node = entry.declaration;
        let Some(base) = child(node, "typeType").and_then(|t| type_of(t, self.scope)) else {
            return;
        };
        let mut access = flags(&entry.modifiers);
        if self.kind.in_interface() {
            access |= PUBLIC | STATIC | FINAL;
        }
        for declarator in declarators(node) {
            let id = child(declarator, "variableDeclaratorId").unwrap_or(declarator);
            let type_ = JType::array_of(base.clone(), dimensions(id));
            out.push(self.field(&name_of(id), access, &type_, entry.outer));
        }
    }

    fn record_members(&self, found: &mut Constants, void: &JType) {
        for (name, type_) in &found.components {
            let declared = found
                .methods
                .iter()
                .any(|m| &m.name == name && m.parameters.is_empty());
            if !declared {
                found
                    .methods
                    .push(self.implicit_method(name, 0, &[], type_));
            }
        }
        let types: Vec<JType> = found.components.iter().map(|(_, t)| t.clone()).collect();
        let keys: Vec<String> = types.iter().map(|t| self.refs.of(t).key).collect();
        let canonical = found.methods.iter().any(|m| {
            m.kind == ApiMemberKind::Constructor
                && m.parameters.iter().map(|p| &p.type_ref.key).eq(keys.iter())
        });
        if !canonical {
            found
                .methods
                .push(self.implicit_method(ApiMember::CONSTRUCTOR, 0, &types, void));
        }
    }
}

/// Reading methods, including the implicit ones.
impl MemberReader<'_, '_> {
    fn method(&self, entry: &Entry) -> Option<ApiMember> {
        let core = unwrap(entry.declaration)?;
        let node = entry.declaration;
        let declared: Vec<TypeParameter> = if node.kind.starts_with("generic") {
            type_parameters(node, self.scope)
        } else {
            Vec::new()
        };
        let names: Vec<String> = declared.iter().map(|p| p.name.clone()).collect();
        let inner = self.scope.with_variables(&names);
        let refs = self.refs.with("M", &declared);
        let constructor = core.kind == "constructorDeclaration";
        let (parameters, resolved, varargs) = self.parameters(core, &inner, &refs);
        let returns = if constructor {
            Some(JType::Primitive("void".to_owned()))
        } else {
            child(core, "typeTypeOrVoid").and_then(|w| type_or_void(w, &inner))
        };
        if !resolved {
            return None;
        }
        let mut modifiers = entry.modifiers.clone();
        modifiers.extend(children(node, "interfaceMethodModifier"));
        modifiers.extend(children(core, "interfaceMethodModifier"));
        let has_body = if constructor {
            child(core, "block").is_some()
        } else {
            child(core, "methodBody")
                .and_then(|b| child(b, "block"))
                .is_some()
        };
        let access = method_flags(flags(&modifiers), self.kind, has_body, varargs);
        let name = if constructor {
            ApiMember::CONSTRUCTOR.to_owned()
        } else {
            name_of(core)
        };
        Some(ApiMember {
            kind: if constructor {
                ApiMemberKind::Constructor
            } else {
                ApiMemberKind::Method
            },
            visibility: self.method_visibility(constructor, access),
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Static, access & STATIC != 0)
                .with(ApiModifier::Final, access & FINAL != 0)
                .with(ApiModifier::Abstract, access & ABSTRACT != 0)
                .with(ApiModifier::Default, self.kind.in_interface() && access & (ABSTRACT | STATIC | PRIVATE) == 0)
                .with(ApiModifier::Varargs, access & VARARGS != 0),
            type_parameters: refs.parameters_of(&declared),
            parameters,
            type_ref: refs.of(&returns?),
            name,
            location: self.location(entry.outer),
        })
    }

    fn method_visibility(&self, constructor: bool, access: u32) -> ApiVisibility {
        if constructor && self.kind == Kind::Enum {
            return ApiVisibility::Private;
        }
        visibility(access, false, self.kind.in_interface())
    }

    fn parameters(
        &self,
        core: &SyntaxNode,
        scope: &TypeScope,
        refs: &TypeRefs,
    ) -> (Vec<ApiParameter>, bool, bool) {
        let mut found = Vec::new();
        let mut resolved = true;
        let mut varargs = false;
        for parameter in formal_parameters(core) {
            let id = child(parameter, "variableDeclaratorId").unwrap_or(parameter);
            let variadic = has_token(parameter, "...");
            varargs = variadic;
            let extra = dimensions(id) + usize::from(variadic);
            let type_ = child(parameter, "typeType")
                .and_then(|t| type_of(t, scope))
                .map(|t| JType::array_of(t, extra));
            match type_ {
                Some(type_) => found.push(ApiParameter {
                    type_ref: refs.of(&type_),
                    has_default: false,
                }),
                None => resolved = false,
            }
        }
        (found, resolved, varargs)
    }

    fn implicit_method(
        &self,
        name: &str,
        extra: u32,
        parameters: &[JType],
        returns: &JType,
    ) -> ApiMember {
        let constructor = name == ApiMember::CONSTRUCTOR;
        ApiMember {
            kind: if constructor {
                ApiMemberKind::Constructor
            } else {
                ApiMemberKind::Method
            },
            name: name.to_owned(),
            visibility: if constructor {
                self.type_visibility
            } else {
                ApiVisibility::Public
            },
            modifiers: ApiModifiers::default()
                .with(ApiModifier::Static, extra & STATIC != 0),
            type_parameters: Vec::new(),
            parameters: parameters
                .iter()
                .map(|p| ApiParameter {
                    type_ref: self.refs.of(p),
                    has_default: false,
                })
                .collect(),
            type_ref: self.refs.of(returns),
            location: self.type_location.clone(),
        }
    }

    fn implicit(&self, found: &mut Constants) {
        let void = JType::Primitive("void".to_owned());
        let has_constructor = found
            .methods
            .iter()
            .any(|m| m.kind == ApiMemberKind::Constructor);
        if self.kind == Kind::Class && !has_constructor {
            found
                .methods
                .push(self.implicit_method(ApiMember::CONSTRUCTOR, 0, &[], &void));
        }
        if self.kind == Kind::Enum {
            let own = JType::class(self.owner);
            let values = JType::Array(Box::new(own.clone()));
            found
                .methods
                .push(self.implicit_method("values", STATIC, &[], &values));
            let string = [JType::class(STRING)];
            found
                .methods
                .push(self.implicit_method("valueOf", STATIC, &string, &own));
        }
        if self.kind == Kind::Record {
            self.record_members(found, &void);
        }
    }
}

fn method_flags(mut access: u32, kind: Kind, has_body: bool, varargs: bool) -> u32 {
    if kind.in_interface() && access & PRIVATE == 0 {
        access |= PUBLIC;
    }
    if kind.in_interface() && !has_body && access & STATIC == 0 {
        access |= ABSTRACT;
    }
    if varargs { access | VARARGS } else { access }
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .flat_map(|c| match c.kind.as_str() {
            "variableDeclarators" => children(c, "variableDeclarator"),
            "constantDeclarator" => vec![c],
            _ => Vec::new(),
        })
        .collect()
}

fn unwrap(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "methodDeclaration" | "constructorDeclaration" | "interfaceCommonBodyDeclaration" => {
            Some(node)
        }
        "genericMethodDeclaration" | "genericConstructorDeclaration" => node
            .children
            .iter()
            .find(|c| c.kind.ends_with("Declaration")),
        "interfaceMethodDeclaration" | "genericInterfaceMethodDeclaration" => {
            child(node, "interfaceCommonBodyDeclaration")
        }
        _ => None,
    }
}

fn formal_parameters(core: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(list) = child(core, "formalParameters") else {
        return Vec::new();
    };
    let mut found = children(list, "formalParameter");
    for more in children(list, "formalParameterList") {
        found.extend(children(more, "formalParameter"));
    }
    found
}
