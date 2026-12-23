//! Reads the classes a Java source declares: their members, supertypes and annotations, and the
//! scope inside each, so the typer can walk the bodies.
use super::own_data;
use super::jtype::JType;
use super::members::{Entry, Member, MemberReader, body_entries, is_type, top_level};
use super::model::{FINAL, JvmClass, Kind};
use super::modifiers;
use super::scope::{Exists, Imports, TypeScope, qualified};
use super::syntax::{child, children, text, token};
use super::written::Written;
use std::collections::HashMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// A class declaration with its nodes, its inner scope, its members and its member classes.
pub(super) struct ClassDecl<'a> {
    pub class: JvmClass,
    pub node: &'a SyntaxNode,
    pub outer: &'a SyntaxNode,
    pub scope: TypeScope,
    pub members: Vec<Member<'a>>,
    pub nested: Vec<ClassDecl<'a>>,
}

impl ClassDecl<'_> {
    fn flatten(&self, into: &mut HashMap<String, Arc<JvmClass>>) {
        into.insert(self.class.name.clone(), Arc::new(self.class.clone()));
        self.nested.iter().for_each(|inner| inner.flatten(into));
    }
}

/// A unit read as classes.
pub(super) struct UnitModel<'a> {
    pub scope: TypeScope,
    pub classes: Vec<ClassDecl<'a>>,
}

impl UnitModel<'_> {
    /// Every class the unit declares, nested ones too, by binary name.
    pub(super) fn declared(&self) -> HashMap<String, Arc<JvmClass>> {
        let mut all = HashMap::new();
        self.classes.iter().for_each(|class| class.flatten(&mut all));
        all
    }
}

/// The binary names of every type the unit declares.
pub(super) fn declared_names(tree: &SyntaxNode) -> Vec<String> {
    let package = Imports::of(tree).package;
    let prefix = if package.is_empty() { String::new() } else { format!("{package}.") };
    let mut names = Vec::new();
    for holder in tree.children.iter().filter(|c| c.kind == "typeDeclaration") {
        if let Some(entry) = top_level(holder) {
            collect_names(&entry, &prefix, &mut names);
        }
    }
    names
}

fn collect_names(entry: &Entry<'_>, prefix: &str, names: &mut Vec<String>) {
    let binary = format!("{prefix}{}", entry.name());
    for inner in body_entries(entry.declaration).iter().filter(|inner| is_type(inner.declaration)) {
        collect_names(inner, &format!("{binary}$"), names);
    }
    names.push(binary);
}

/// The declaration kinds of a method or constructor, whose member has no method when a type it
/// names is unknown.
const DECLARED_METHODS: [&str; 3] = ["methodDeclaration", "constructorDeclaration", "interfaceCommonBodyDeclaration"];

/// Reads the unit `tree`; `exists` tells what classes the rest of the world has.
pub(super) fn read_unit<'a>(tree: &'a SyntaxNode, exists: Exists<'_>) -> UnitModel<'a> {
    let imports = Imports::of(tree);
    let package = imports.package.clone();
    let scope = TypeScope::new(imports);
    let top: Vec<Entry<'a>> = tree.children.iter().filter(|c| c.kind == "typeDeclaration").filter_map(top_level).collect();
    let classes = top.iter().map(|entry| read_class(entry, &qualified(&package, ""), &scope, exists)).collect();
    UnitModel { scope, classes }
}

fn read_class<'a>(entry: &Entry<'a>, prefix: &str, outer: &TypeScope, exists: Exists<'_>) -> ClassDecl<'a> {
    let declaration = entry.declaration;
    let binary = format!("{prefix}{}", entry.name());
    let params = Written { scope: &outer.in_class(&binary, &[]), exists }.type_params(declaration);
    let scope = outer.in_class(&binary, &params);
    let kind = kind_of(declaration);
    let written = Written { scope: &scope, exists };
    let (superclass, interfaces, unresolved_supertypes) = supers(declaration, kind, &binary, &written);
    let reader = MemberReader { scope: &scope, exists, owner: &binary, kind };
    let members = reader.read(declaration);
    let nested: Vec<ClassDecl<'a>> = body_entries(declaration)
        .iter()
        .filter(|inner| is_type(inner.declaration))
        .map(|inner| read_class(inner, &format!("{binary}$"), &scope, exists))
        .collect();
    let mut flags = modifiers::flags(&entry.modifiers);
    if kind == Kind::Record {
        flags |= FINAL;
    }
    let mut class = JvmClass {
        name: binary.clone(),
        kind,
        access: flags,
        superclass,
        interfaces,
        unresolved_supertypes,
        type_params: params,
        fields: members.iter().flat_map(|member| member.fields.clone()).collect(),
        methods: reader.methods(&members, kind == Kind::Class),
        unresolved_methods: members.iter().filter(|member| member.method.is_none() && DECLARED_METHODS.contains(&member.node.kind.as_str())).count(),
        annotations: modifiers::annotations(&entry.modifiers, &scope, exists),
        annotation_values: modifiers::annotation_values(&entry.modifiers, &scope, exists),
        member_classes: nested.iter().map(|inner| inner.class.name.clone()).collect(),
        sealed: modifiers::has(&entry.modifiers, "sealed"),
        unresolved_supertype: unresolved_supertype(declaration, &written),
    };
    let bodies: Vec<own_data::Body<'_>> = members
        .iter()
        .filter_map(|member| member.method.as_ref().zip(member.body).map(|(method, block)| own_data::Body { name: method.name.clone(), parameters: method.params.len(), block }))
        .collect();
    own_data::mark(&mut class, &bodies, &|name| scope.resolve(exists, &name.split('.').collect::<Vec<_>>()).is_some());
    ClassDecl { class, node: declaration, outer: entry.outer, scope, members, nested }
}

fn kind_of(declaration: &SyntaxNode) -> Kind {
    match declaration.kind.as_str() {
        "interfaceDeclaration" => Kind::Interface,
        "enumDeclaration" => Kind::Enum,
        "recordDeclaration" => Kind::Record,
        "annotationTypeDeclaration" => Kind::Annotation,
        _ => Kind::Class,
    }
}

/// The superclass, the interfaces and how many of the written ones did not resolve.
fn supers(declaration: &SyntaxNode, kind: Kind, binary: &str, written: &Written<'_>) -> (Option<JType>, Vec<JType>, usize) {
    let mut superclass = None;
    let mut interfaces = Vec::new();
    let mut unresolved = 0;
    let mut keyword = "";
    for part in &declaration.children {
        let word = token(part);
        if !word.is_empty() {
            keyword = word;
        } else if part.kind == "typeType" && keyword == "extends" {
            superclass = written.ty(part).filter(|found| matches!(found, JType::Class { .. }));
            unresolved += usize::from(superclass.is_none());
        } else if part.kind == "typeList" && keyword != "permits" {
            let found = written.type_list(part).into_iter().filter(|found| matches!(found, JType::Class { .. }));
            let before = interfaces.len();
            interfaces.extend(found);
            unresolved += children(part, "typeType").len().saturating_sub(interfaces.len() - before);
        }
    }
    if kind == Kind::Annotation {
        interfaces.push(JType::class("java.lang.annotation.Annotation"));
    }
    let implicit = match kind {
        Kind::Class => Some(superclass.unwrap_or_else(JType::object)),
        Kind::Enum => Some(JType::Class { name: "java.lang.Enum".to_owned(), args: vec![JType::class(binary)] }),
        Kind::Record => Some(JType::class("java.lang.Record")),
        Kind::Interface | Kind::Annotation => None,
    };
    (implicit, interfaces, unresolved)
}

/// Whether a class the declaration extends or implements does not resolve.
fn unresolved_supertype(declaration: &SyntaxNode, written: &Written<'_>) -> bool {
    let mut keyword = "";
    declaration.children.iter().any(|part| {
        let word = token(part);
        if !word.is_empty() {
            keyword = word;
        }
        match part.kind.as_str() {
            "typeType" if keyword == "extends" => written.ty(part).is_none(),
            "typeList" if keyword != "permits" => written.type_list(part).len() < children(part, "typeType").len(),
            _ => false,
        }
    })
}

const NULLNESS_SCOPES: [&str; 2] = ["org.jspecify.annotations.NullMarked", "org.jspecify.annotations.NullUnmarked"];

/// The annotations the `package` declaration of a unit carries, such as in a `package-info.java`.
pub(super) fn package_annotations(tree: &SyntaxNode) -> Vec<String> {
    let imports = Imports::of(tree);
    let Some(declaration) = tree.children.iter().find(|c| c.kind == "packageDeclaration") else { return Vec::new() };
    children(declaration, "annotation")
        .into_iter()
        .filter_map(|annotation| child(annotation, "qualifiedName"))
        .map(|name| {
            let written = text(name);
            imports.single_import(&written).unwrap_or(written)
        })
        .collect()
}

/// The class with the nullness scopes of its package added, unless it declares one of its own.
pub(super) fn with_package_scopes(class: &JvmClass, annotations: &[String]) -> JvmClass {
    let scopes: Vec<&String> = annotations.iter().filter(|name| NULLNESS_SCOPES.contains(&name.as_str())).collect();
    let own = class.annotations.iter().any(|name| NULLNESS_SCOPES.contains(&name.as_str()));
    let mut marked = class.clone();
    if !scopes.is_empty() && !own {
        marked.annotations.extend(scopes.into_iter().cloned());
    }
    marked
}
