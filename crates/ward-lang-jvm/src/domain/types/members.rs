//! Reads the fields and methods a Java type declares, and the members the language adds: the
//! default constructor, enum constants, `values`, `valueOf` and what a record declares.
use super::equality;
use super::holds::{self, Declared};
use super::jtype::{JType, STRING};
use super::literals;
use super::model::{ABSTRACT, JvmField, JvmMethod, Kind, PRIVATE, PUBLIC, STATIC, VARARGS, FINAL, CONSTRUCTOR, NEVER_RETURNS, Arity, Unresolved};
use super::modifiers;
use super::scope::{Exists, TypeScope};
use super::syntax::{child, children, dimensions, find, has_token, name_of, text, token};
use super::written::Written;
use ward_analysis_api::domain::ir::SyntaxNode;
use std::sync::Arc;
use ward_analysis_api::domain::types::ConstantValue;

const ENUM_CONSTANT: u16 = 0x4000;
const BODIES: [&str; 4] = ["classBody", "interfaceBody", "recordBody", "enumBodyDeclarations"];
const TYPE_KINDS: [&str; 5] = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "annotationTypeDeclaration"];

/// A declaration with its modifiers: `outer` is the node whose span includes the modifiers.
#[derive(Clone)]
pub(crate) struct Entry<'a> {
    pub outer: &'a SyntaxNode,
    pub modifiers: Vec<&'a SyntaxNode>,
    pub declaration: &'a SyntaxNode,
}

impl Entry<'_> {
    pub(crate) fn name(&self) -> String {
        child(self.declaration, "identifier").map(text).unwrap_or_default()
    }

    /// Whether the modifiers hold the keyword `word` (an annotation is not a keyword).
    pub(crate) fn has(&self, word: &str) -> bool {
        self.modifiers
            .iter()
            .filter(|m| find(m, "annotation").is_none())
            .any(|m| text(m) == word)
    }
}

pub(crate) fn is_type(node: &SyntaxNode) -> bool {
    TYPE_KINDS.contains(&node.kind.as_str())
}

/// The entry of a top-level `typeDeclaration`.
pub(crate) fn top_level(holder: &SyntaxNode) -> Option<Entry<'_>> {
    let declaration = holder.children.iter().find(|c| is_type(c))?;
    Some(Entry { outer: holder, modifiers: children(holder, "classOrInterfaceModifier"), declaration })
}

/// The entries of the body of a type declaration.
pub(crate) fn body_entries(type_node: &SyntaxNode) -> Vec<Entry<'_>> {
    type_node
        .children
        .iter()
        .filter(|c| BODIES.contains(&c.kind.as_str()))
        .flat_map(|body| body.children.iter())
        .filter_map(entry_of)
        .collect()
}

fn entry_of(member: &SyntaxNode) -> Option<Entry<'_>> {
    let modifiers = children(member, "modifier");
    if member.kind == "compactConstructorDeclaration" {
        return Some(Entry { outer: member, modifiers, declaration: member });
    }
    if let Some(block) = child(member, "block") {
        return Some(Entry { outer: member, modifiers, declaration: block });
    }
    let inner = member.children.iter().find(|c| c.kind.ends_with("MemberDeclaration") || c.kind == "memberDeclaration")?;
    Some(Entry { outer: member, modifiers, declaration: inner.children.first()? })
}

/// Whether nothing can override a method with these flags. A constant of an enum can, in its body.
fn closed(kind: Kind, flags: u16) -> bool {
    flags & (STATIC | PRIVATE | FINAL) != 0 || kind == Kind::Record
}

/// Whether the last statement of the body is a `throw` and none of its statements returns.
fn always_throws(body: &SyntaxNode) -> bool {
    let last = body.children.iter().rfind(|child| child.kind == "blockStatement");
    last.and_then(|statement| child(statement, "statement")).is_some_and(|statement| has_token(statement, "throw"))
        && !returns(body)
}

/// Whether a statement below `node` returns, outside lambdas and local classes.
fn returns(node: &SyntaxNode) -> bool {
    (node.kind == "statement" && has_token(node, "return"))
        || node
            .children
            .iter()
            .filter(|child| !matches!(child.kind.as_str(), "lambdaExpression" | "classBody"))
            .any(returns)
}

/// A parameter or field name with its type, when it resolves.
pub(super) struct Variable {
    pub name: String,
    pub ty: Option<JType>,
}

/// A member of a type with what typing its body needs.
pub(super) struct Member<'a> {
    pub node: &'a SyntaxNode,
    /// The declaration node a method sits in when it is not `node` (a generic or interface method).
    pub wrapper: Option<&'a SyntaxNode>,
    pub outer: &'a SyntaxNode,
    pub scope: TypeScope,
    pub method: Option<JvmMethod>,
    pub fields: Vec<JvmField>,
    pub params: Vec<Variable>,
    pub body: Option<&'a SyntaxNode>,
}

/// What is known of a method or constructor whose signature did not resolve: what it is called and
/// how many arguments it takes.
pub(super) fn unresolved_of(member: &Member<'_>) -> Unresolved {
    let core = member.node;
    let name = if core.kind == "constructorDeclaration" { CONSTRUCTOR.to_owned() } else { name_of(core) };
    let formals = formal_parameters(core);
    let varargs = formals.last().is_some_and(|formal| has_token(formal, "..."));
    let least = formals.len() - usize::from(varargs);
    Unresolved { name, arity: Arity { least, most: (!varargs).then_some(formals.len()) } }
}

/// Reads the members of one type.
pub(super) struct MemberReader<'a> {
    pub scope: &'a TypeScope,
    pub exists: Exists<'a>,
    pub owner: &'a str,
    pub kind: Kind,
    /// Whether the type is `final`, so no subclass overrides a method of it.
    pub final_type: bool,
}

impl MemberReader<'_> {
    fn written<'s>(&'s self, scope: &'s TypeScope) -> Written<'s> {
        Written { scope, exists: self.exists }
    }

    fn in_interface(&self) -> bool {
        matches!(self.kind, Kind::Interface | Kind::Annotation)
    }

    pub(super) fn read<'n>(&self, type_node: &'n SyntaxNode) -> Vec<Member<'n>> {
        let mut members = self.enum_constants(type_node);
        members.extend(self.record_components(type_node));
        members.extend(body_entries(type_node).iter().filter_map(|entry| self.declared(entry)));
        members
    }

    fn declared<'n>(&self, entry: &Entry<'n>) -> Option<Member<'n>> {
        let node = entry.declaration;
        match node.kind.as_str() {
            "fieldDeclaration" | "constDeclaration" => Some(self.fields(entry)),
            "block" => Some(self.plain(entry, Some(node))),
            "compactConstructorDeclaration" => Some(self.plain(entry, child(node, "block"))),
            _ if is_type(node) => None,
            _ => self.method(entry),
        }
    }

    fn plain<'n>(&self, entry: &Entry<'n>, body: Option<&'n SyntaxNode>) -> Member<'n> {
        Member { node: entry.declaration, wrapper: None, outer: entry.outer, scope: self.scope.clone(), method: None, fields: Vec::new(), params: Vec::new(), body }
    }

    fn fields<'n>(&self, entry: &Entry<'n>) -> Member<'n> {
        let node = entry.declaration;
        let reader = self.written(self.scope);
        let base = child(node, "typeType").and_then(|written| reader.ty(written));
        let mut flags = modifiers::flags(&entry.modifiers);
        if self.in_interface() {
            flags |= PUBLIC | STATIC | FINAL;
        }
        let annotations = modifiers::annotations(&entry.modifiers, self.scope, self.exists);
        let mut member = self.plain(entry, Some(node));
        for declarator in declarators(node) {
            let id = child(declarator, "variableDeclaratorId").unwrap_or(declarator);
            let ty = base.clone().map(|found| JType::array_of(found, dimensions(id)));
            let name = name_of(id);
            let constant = (flags & FINAL != 0).then(|| find(declarator, "expression").and_then(constant_of)).flatten();
            if let Some(ty) = ty.clone() {
                member.fields.push(JvmField { name: name.clone(), access: flags, ty, constant, annotations: annotations.clone() });
            }
            member.params.push(Variable { name, ty });
        }
        member
    }

    fn method<'n>(&self, entry: &Entry<'n>) -> Option<Member<'n>> {
        let node = entry.declaration;
        let core = unwrap(node)?;
        let params_of = if node.kind.starts_with("generic") { self.written(self.scope).type_params(node) } else { Vec::new() };
        let outer = self.scope.with_type_params(&params_of);
        let admitting = modifiers::null_admitting(node, &outer);
        let inner = outer.admitting_null(admitting);
        let reader = self.written(&inner);
        let constructor = core.kind == "constructorDeclaration";
        let formals = formal_parameters(core);
        let mut variables = Vec::new();
        let mut compatible_with = Vec::new();
        let mut param_annotations = Vec::new();
        let mut varargs = false;
        for formal in formals {
            compatible_with.push(modifiers::compatible_with(&children(formal, "variableModifier"), &inner, self.exists));
            let id = child(formal, "variableDeclaratorId").unwrap_or(formal);
            varargs = has_token(formal, "...");
            let extra = dimensions(id) + usize::from(varargs);
            let ty = child(formal, "typeType").and_then(|written| reader.ty(written)).map(|found| JType::array_of(found, extra));
            param_annotations.push(modifiers::parameter_annotations(formal, ty.as_ref(), &inner, self.exists));
            variables.push(Variable { name: name_of(id), ty });
        }
        let returns = if constructor {
            Some(JType::primitive("void"))
        } else {
            child(core, "typeTypeOrVoid").and_then(|written| reader.type_or_void(written))
        };
        let body = if constructor { child(core, "block") } else { child(core, "methodBody").and_then(|b| child(b, "block")) };
        let mut mods = entry.modifiers.clone();
        mods.extend(children(node, "interfaceMethodModifier"));
        mods.extend(children(core, "interfaceMethodModifier"));
        let mut flags = modifiers::flags(&mods);
        if self.in_interface() && flags & PRIVATE == 0 {
            flags |= PUBLIC;
        }
        if self.in_interface() && body.is_none() && flags & STATIC == 0 {
            flags |= ABSTRACT;
        }
        if varargs {
            flags |= VARARGS;
        }
        if (self.final_type || closed(self.kind, flags)) && body.is_some_and(always_throws) {
            flags |= NEVER_RETURNS;
        }
        let types: Option<Vec<JType>> = variables.iter().map(|v| v.ty.clone()).collect();
        let param_names = variables.iter().map(|v| v.name.clone()).collect();
        let thrown = child(core, "qualifiedNameList")
            .map(|list| children(list, "qualifiedName"))
            .unwrap_or_default()
            .into_iter()
            .map(|name| {
                let written = text(name);
                // A name that does not resolve stays as a type variable, so `thrown` shows the list is incomplete.
                inner.resolve(self.exists, &written.split('.').collect::<Vec<_>>()).map_or_else(|| JType::Var(written), |n| JType::class(&n))
            })
            .collect();
        let name = if constructor { CONSTRUCTOR.to_owned() } else { name_of(core) };
        let holds = body
            .map(|body| Declared { body, params: &variables, scope: &inner, exists: self.exists, owner: self.owner })
            .and_then(|declared| holds::summary(&declared, returns.as_ref().filter(|_| !constructor)))
            .map(Arc::new);
        let method = types.zip(returns).map(|(params, returns)| JvmMethod {
            name,
            access: flags,
            type_params: params_of,
            params,
            returns,
            thrown,
            annotations: modifiers::annotations(&mods, &inner, self.exists),
            param_annotations,
            compatible_with,
            annotation_values: modifiers::annotation_values(&mods, &inner, self.exists),
            param_names,
            equals: None,
            holds,
        });
        Some(Member { node: core, wrapper: (node.span != core.span).then_some(node), outer: entry.outer, scope: inner, method, fields: Vec::new(), params: variables, body })
    }

    fn enum_constants<'n>(&self, type_node: &'n SyntaxNode) -> Vec<Member<'n>> {
        if self.kind != Kind::Enum {
            return Vec::new();
        }
        let own = JType::class(self.owner);
        let list = child(type_node, "enumConstants").map(|found| children(found, "enumConstant")).unwrap_or_default();
        list.into_iter()
            .map(|constant| {
                let name = name_of(constant);
                let field = JvmField { name: name.clone(), access: PUBLIC | STATIC | FINAL | ENUM_CONSTANT, ty: own.clone(), constant: None, annotations: Vec::new() };
                Member { node: constant, wrapper: None, outer: constant, scope: self.scope.clone(), method: None, fields: vec![field], params: vec![Variable { name, ty: Some(own.clone()) }], body: Some(constant) }
            })
            .collect()
    }

    fn record_components<'n>(&self, type_node: &'n SyntaxNode) -> Vec<Member<'n>> {
        if self.kind != Kind::Record {
            return Vec::new();
        }
        let reader = self.written(self.scope);
        let list = child(type_node, "recordHeader")
            .and_then(|header| child(header, "recordComponentList"))
            .map(|found| children(found, "recordComponent"))
            .unwrap_or_default();
        list.into_iter()
            .map(|component| {
                let name = name_of(component);
                let ty = child(component, "typeType").and_then(|written| reader.ty(written));
                let fields = ty.iter().map(|found| JvmField { name: name.clone(), access: PRIVATE | FINAL, ty: found.clone(), constant: None, annotations: Vec::new() }).collect();
                Member { node: component, wrapper: None, outer: component, scope: self.scope.clone(), method: None, fields, params: vec![Variable { name, ty }], body: None }
            })
            .collect()
    }

    /// The methods of the members and those the language adds.
    pub(super) fn methods(&self, members: &[Member<'_>], default_constructor: bool) -> Vec<JvmMethod> {
        let mut methods: Vec<JvmMethod> = members.iter().filter_map(|member| member.method.clone()).collect();
        equality::read_bodies(members, &mut methods, self.exists);
        if default_constructor && methods.iter().all(|m| !m.is_constructor()) {
            methods.push(implicit(CONSTRUCTOR, 0, Vec::new(), JType::primitive("void")));
        }
        let own = JType::class(self.owner);
        if self.kind == Kind::Enum {
            methods.push(implicit("values", STATIC, Vec::new(), JType::Array(Box::new(own.clone()))));
            methods.push(implicit("valueOf", STATIC, vec![JType::class(STRING)], own));
        }
        if self.kind == Kind::Record {
            add_record_members(members, &mut methods);
        }
        methods
    }
}

fn implicit(name: &str, extra: u16, params: Vec<JType>, returns: JType) -> JvmMethod {
    JvmMethod { name: name.to_owned(), access: PUBLIC | extra, type_params: Vec::new(), params, returns, thrown: Vec::new(), annotations: Vec::new(), param_annotations: Vec::new(), compatible_with: Vec::new(), annotation_values: Default::default(), param_names: Vec::new(), equals: None, holds: None }
}

fn add_record_members(members: &[Member<'_>], methods: &mut Vec<JvmMethod>) {
    let components: Vec<&JvmField> = members.iter().filter(|m| m.node.kind == "recordComponent").flat_map(|m| m.fields.iter()).collect();
    for component in &components {
        if methods.iter().all(|m| m.name != component.name || !m.params.is_empty()) {
            methods.push(implicit(&component.name, 0, Vec::new(), component.ty.clone()));
        }
    }
    let types: Vec<JType> = components.iter().map(|c| c.ty.clone()).collect();
    if methods.iter().all(|m| !(m.is_constructor() && m.params == types)) {
        methods.push(implicit(CONSTRUCTOR, 0, types, JType::primitive("void")));
    }
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .flat_map(|part| match part.kind.as_str() {
            "variableDeclarators" => children(part, "variableDeclarator"),
            "constantDeclarator" => vec![part],
            _ => Vec::new(),
        })
        .collect()
}

fn unwrap(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "methodDeclaration" | "constructorDeclaration" | "interfaceCommonBodyDeclaration" => Some(node),
        "genericMethodDeclaration" | "genericConstructorDeclaration" => node.children.iter().find(|c| c.kind.ends_with("Declaration")),
        "interfaceMethodDeclaration" | "genericInterfaceMethodDeclaration" => child(node, "interfaceCommonBodyDeclaration"),
        _ => None,
    }
}

fn formal_parameters(core: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(list) = child(core, "formalParameters") else { return Vec::new() };
    let mut found = children(list, "formalParameter");
    for more in children(list, "formalParameterList") {
        found.extend(children(more, "formalParameter"));
    }
    found
}

/// The constant value of an initializer that is a literal, a signed literal or a parenthesized one.
pub(super) fn constant_of(expression: &SyntaxNode) -> Option<ConstantValue> {
    let parts = &expression.children;
    match parts.as_slice() {
        [only] if only.kind == "primary" => primary_constant(only),
        [sign, rest] if token(sign) == "-" => negate(constant_of(rest)?),
        [open, inner, _] if token(open) == "(" => constant_of(inner),
        _ => None,
    }
}

fn primary_constant(primary: &SyntaxNode) -> Option<ConstantValue> {
    match primary.children.as_slice() {
        [literal] if literal.kind == "literal" => literals::of(literal)?.value,
        [open, inner, _] if token(open) == "(" => constant_of(inner),
        _ => None,
    }
}

/// The negation of a number, none for any other constant.
pub(super) fn negate(value: ConstantValue) -> Option<ConstantValue> {
    match value {
        ConstantValue::Long(number) => Some(ConstantValue::Long(number.wrapping_neg())),
        ConstantValue::Double(number) => Some(ConstantValue::Double(-number)),
        _ => None,
    }
}
