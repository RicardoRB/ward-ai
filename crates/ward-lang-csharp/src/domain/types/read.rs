//! Reads the declarations of the C# files of a project: namespaces (block and file scoped),
//! usings, types with their base lists and members. A file is read on its own, from its tree and
//! text alone, so that what it declares can be kept between runs; the files are then joined in the
//! order of the project.

use super::assembly;
use super::consts;
use super::expr::TypeExpr;
use super::usage::Usage;
use super::model::{Conversion, Decl, Level, Library, Member, MemberKind, Param, Part, Using, join, key};
use crate::domain::syntax::{attribute_names, child, children, has_token, name, name_text, text};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{ParameterModifier, TypeKind};

const BODY: &str = "type_declaration_body";
const ACCESS: [&str; 4] = ["public", "protected", "internal", "private"];

/// What one file declares, without anything its project adds: no implicit usings, and parts that
/// name no file yet.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct FileDeclarations {
    /// The type declarations, each before the ones nested in it.
    pub types: Vec<FileType>,
    pub namespaces: BTreeSet<String>,
    pub global_usings: Vec<Using>,
    pub usage: Usage,
    /// The names of the assembly attributes the file writes.
    pub attributes: Vec<String>,
    /// Whether the file adds an antiforgery validation filter to the whole application.
    pub antiforgery: super::filters::Filters,
}

/// One type declaration of a file.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FileType {
    pub key: String,
    /// The dotted name without the arity.
    pub name: String,
    pub arity: usize,
    pub kind: TypeKind,
    pub mods: BTreeSet<String>,
    pub part: Part,
    /// The start offset of the declaration in the file.
    pub start: usize,
}

/// What the files declare, before the bases are resolved.
#[derive(Default)]
pub(super) struct Declared {
    pub types: BTreeMap<String, Decl>,
    pub namespaces: BTreeSet<String>,
    pub global_usings: Vec<Using>,
    /// The start offset of each type declaration of a file, to its type and part.
    pub sites: BTreeMap<(String, usize), (String, usize)>,
    pub usage: Usage,
}

impl Declared {
    /// Adds what the file `path` declares, after the files added before it. `implicit` are the
    /// namespaces its project imports without a `using`. Gives back the assembly attributes the
    /// file writes.
    pub fn add(&mut self, path: &str, file: FileDeclarations, implicit: &[String]) -> Vec<String> {
        let FileDeclarations { types, namespaces, global_usings, usage, attributes, .. } = file;
        self.usage.merge(usage);
        self.namespaces.extend(namespaces);
        self.global_usings.extend(global_usings);
        let mut chains = BTreeMap::new();
        for FileType { key, name, arity, kind, mods, mut part, start } in types {
            path.clone_into(&mut part.file);
            // Parts that share a chain of levels share the one with the implicit usings too.
            let chain = chains.entry(Arc::as_ptr(&part.levels).cast::<Level>()).or_insert_with(|| (Arc::clone(&part.levels), with_implicit(&part.levels, implicit)));
            part.levels = Arc::clone(&chain.1);
            let decl = self.types.entry(key.clone()).or_insert_with(|| Decl { name, arity, kind, mods: BTreeSet::new(), parts: Vec::new(), library: Library::Project, bases: Vec::new() });
            decl.mods.extend(mods);
            decl.parts.push(part);
            self.sites.insert((path.to_owned(), start), (key, decl.parts.len() - 1));
        }
        attributes
    }
}

/// `levels` with the `implicit` namespaces in front of the usings of the outermost level.
fn with_implicit(levels: &Arc<[Level]>, implicit: &[String]) -> Arc<[Level]> {
    if implicit.is_empty() {
        return Arc::clone(levels);
    }
    let mut all = levels.to_vec();
    if let Some(outermost) = all.first_mut() {
        let own = std::mem::take(&mut outermost.usings);
        outermost.usings = implicit.iter().map(|namespace| Using::Namespace(namespace.clone())).chain(own).collect();
    }
    all.into()
}

impl FileDeclarations {
    /// Reads the compilation unit of a file that holds `text`.
    pub fn read(tree: &SyntaxNode, text: &str) -> Self {
        let mut found = Self { attributes: assembly::written(tree, text), antiforgery: super::filters::Filters::of(tree), ..Self::default() };
        found.usage.read_file(tree);
        if let Some(unit) = child(tree, "compilation_unit") {
            let mut levels = Arc::from([Level::default()]);
            found.container(unit, &mut levels);
        }
        found
    }

    fn container(&mut self, node: &SyntaxNode, levels: &mut Arc<[Level]>) {
        for member in children(node, "namespace_member_declaration") {
            for declaration in &member.children {
                match declaration.kind.as_str() {
                    "using_directive" => self.using(declaration, levels),
                    "namespace_declaration" => {
                        let mut inner = Arc::clone(levels);
                        self.enter(declaration, &mut inner);
                        if let Some(body) = child(declaration, "namespace_body") {
                            self.container(body, &mut inner);
                        }
                    }
                    "file_scoped_namespace_declaration" => self.enter(declaration, levels),
                    "type_declaration" => self.type_declaration(declaration, &Site { levels, outer: &[], params: &[], container: current(levels) }),
                    _ => {}
                }
            }
        }
    }

    /// Adds the levels of a namespace declaration: `A.B` is `A` then `A.B`.
    fn enter(&mut self, declaration: &SyntaxNode, levels: &mut Arc<[Level]>) {
        let written = child(declaration, "qualified_identifier").map(text).unwrap_or_default();
        let mut prefix = current(levels).to_owned();
        for part in written.split('.').filter(|part| !part.is_empty()) {
            prefix = join(&prefix, part);
            self.namespaces.insert(prefix.clone());
            *levels = levels.iter().cloned().chain([Level { namespace: prefix.clone(), usings: Vec::new() }]).collect();
        }
    }

    fn using(&mut self, directive: &SyntaxNode, levels: &mut Arc<[Level]>) {
        let using = if has_token(directive, "static") {
            child(directive, "namespace_or_type_name").map(|n| Using::Static(text(n)))
        } else if let Some(alias) = name(directive) {
            Some(Using::Alias(text(alias), child(directive, "type_").and_then(TypeExpr::of)))
        } else {
            child(directive, "namespace_or_type_name").map(|n| Using::Namespace(text(n)))
        };
        let Some(using) = using else { return };
        if has_token(directive, "global") {
            self.global_usings.push(using);
        } else {
            // shortcut: rebuilds the levels of the file for each using, which are few; share the tail if a file ever holds thousands.
            let mut all = levels.to_vec();
            if let Some(level) = all.last_mut() {
                level.usings.push(using);
            }
            *levels = Arc::from(all);
        }
    }

    /// Reads a `type_declaration`, or a `member_declaration` that declares a nested type.
    fn type_declaration(&mut self, declaration: &SyntaxNode, site: &Site<'_>) {
        let Some(shape) = shape(declaration) else { return };
        let simple = name_text(shape);
        if simple.is_empty() {
            return;
        }
        let own = type_parameters(shape);
        let full = join(site.container, &simple);
        let type_key = key(&full, own.len());
        let mut params = site.params.to_vec();
        params.extend(own.iter().cloned());
        let mods: BTreeSet<String> = children(declaration, "modifier").map(text).collect();
        let kind = kind_of(shape);
        let conversions = conversions(shape);
        let part = Part {
            file: String::new(),
            levels: Arc::clone(site.levels),
            outer: site.outer.to_vec(),
            type_params: params.clone(),
            bases: child(shape, "class_base").into_iter().flat_map(|base| children(base, "base_type")).map(TypeExpr::of).collect(),
            members: self.members(shape, kind),
            attributes: attribute_names(declaration),
            primary: primary(shape),
            converts: !conversions.is_empty(),
            conversions,
            equates: operators(shape).any(|operator| child(operator, "overloadable_operator").is_some_and(|token| text(token) == "==")),
        };
        self.types.push(FileType { key: type_key.clone(), name: full.clone(), arity: own.len(), kind, mods, part, start: shape.span.start_offset() });
        let mut outer = site.outer.to_vec();
        outer.push(type_key);
        let nested = Site { levels: site.levels, outer: &outer, params: &params, container: &full };
        for member in child(shape, "class_body").into_iter().flat_map(|body| children(body, "member_declaration")) {
            self.type_declaration(member, &nested);
        }
    }

    fn members(&self, shape: &SyntaxNode, kind: TypeKind) -> Vec<Member> {
        let interface = shape.kind == "interface_declaration";
        let mut found = Vec::new();
        if kind == TypeKind::Enum {
            found.extend(child(shape, "enum_body").into_iter().flat_map(|body| children(body, "enum_member_declaration")).map(|member| Member {
                kind: MemberKind::Field,
                name: name_text(member),
                mods: ["public", "static"].map(str::to_owned).into(),
                ty: Some(TypeExpr::named(&name_text(shape))),
                params: Vec::new(),
                type_params: Vec::new(),
                attributes: Vec::new(),
                bodyless: false,
                value: None,
            }));
        }
        for param in child(shape, "primary_parameters").and_then(|list| child(list, "parameter_list")).into_iter().flat_map(|list| children(list, "parameter")) {
            if shape.kind == "record_declaration" {
                found.push(property(&name_text(param), child(param, "type_").and_then(TypeExpr::of), ["public".to_owned()].into()));
            }
        }
        for declaration in child(shape, "class_body").into_iter().flat_map(|body| children(body, "member_declaration")) {
            if self::shape(declaration).is_some() {
                continue;
            }
            if let Some(body) = child(declaration, "member_body").and_then(|body| body.children.first()) {
                found.extend(member(declaration, body, interface));
            }
        }
        found
    }
}

/// Where a type is declared.
struct Site<'a> {
    levels: &'a Arc<[Level]>,
    outer: &'a [String],
    params: &'a [String],
    container: &'a str,
}

fn current(levels: &Arc<[Level]>) -> &str {
    levels.last().map_or("", |level| level.namespace.as_str())
}

fn shape(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let body = child(declaration, BODY).or_else(|| child(declaration, "member_body").and_then(|b| child(b, BODY)))?;
    body.children.first()
}

fn kind_of(shape: &SyntaxNode) -> TypeKind {
    match shape.kind.as_str() {
        "interface_declaration" => TypeKind::Interface,
        "enum_declaration" => TypeKind::Enum,
        "struct_declaration" | "union_declaration" => TypeKind::Struct,
        "delegate_declaration" => TypeKind::Delegate,
        "record_declaration" if has_token(shape, "struct") => TypeKind::Struct,
        "record_declaration" => TypeKind::Record,
        _ => TypeKind::Class,
    }
}

fn type_parameters(node: &SyntaxNode) -> Vec<String> {
    child(node, "type_parameter_list")
        .map(|list| children(list, "type_parameter_declaration").map(|declared| text(child(declared, "type_parameter").unwrap_or(declared))).collect())
        .unwrap_or_default()
}

/// The `operator_declaration`s of the body of the type.
fn operators(shape: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    let body = child(shape, "class_body").into_iter().flat_map(|body| children(body, "member_declaration"));
    body.filter_map(|declaration| child(declaration, "member_body").and_then(|b| b.children.first())).filter(|member| member.kind == "operator_declaration")
}

/// The conversion operators the body of the type declares: an `operator_declaration` that says `implicit` or `explicit`.
fn conversions(shape: &SyntaxNode) -> Vec<Conversion> {
    operators(shape)
        .filter(|member| has_token(member, "implicit") || has_token(member, "explicit"))
        .map(|member| Conversion {
            explicit: has_token(member, "explicit"),
            from: child(member, "parameter_list").and_then(|list| children(list, "parameter").next()).and_then(|parameter| child(parameter, "type_")).and_then(TypeExpr::of),
            to: child(member, "type_").and_then(TypeExpr::of),
        })
        .collect()
}

fn primary(shape: &SyntaxNode) -> Vec<String> {
    child(shape, "primary_parameters")
        .and_then(|list| child(list, "parameter_list"))
        .into_iter()
        .flat_map(|list| children(list, "parameter").map(name_text))
        .collect()
}

fn property(name: &str, ty: Option<TypeExpr>, mods: BTreeSet<String>) -> Member {
    Member { kind: MemberKind::Property, name: name.to_owned(), mods, ty, params: Vec::new(), type_params: Vec::new(), attributes: Vec::new(), bodyless: false, value: None }
}

/// The members `body`, the body of the member declaration `declaration`, declares.
fn member(declaration: &SyntaxNode, body: &SyntaxNode, interface: bool) -> Vec<Member> {
    let mut mods: BTreeSet<String> = children(declaration, "modifier").map(text).collect();
    if interface && !mods.iter().any(|word| ACCESS.contains(&word.as_str())) {
        mods.insert("public".to_owned());
    }
    let attributes = attribute_names(declaration);
    let base = |kind, name: String, ty| Member { kind, name, mods: mods.clone(), ty, params: Vec::new(), type_params: Vec::new(), attributes: attributes.clone(), bodyless: false, value: None };
    match body.kind.as_str() {
        "method_declaration" => method(body, base(MemberKind::Method, String::new(), None)).into_iter().collect(),
        "constructor_declaration" if !mods.contains("static") => {
            let mut found = base(MemberKind::Constructor, ".ctor".to_owned(), None);
            found.params = parameters(child(body, "parameter_list"));
            vec![found]
        }
        "field_declaration" | "constant_declaration" => {
            let ty = child(body, "type_").and_then(TypeExpr::of);
            let constant = body.kind == "constant_declaration";
            body.children
                .iter()
                .filter(|list| list.kind.ends_with("_declarators"))
                .flat_map(|list| list.children.iter().filter_map(|declarator| Some((self::name(declarator).map(text)?, declarator))))
                .map(|(field, declarator)| {
                    let mut found = base(MemberKind::Field, field, ty.clone());
                    if constant {
                        found.mods.extend(["static".to_owned(), "const".to_owned()]);
                        found.value = child(declarator, "constant_expression").and_then(consts::of);
                    }
                    found
                })
                .collect()
        }
        "property_declaration" => {
            let Some(member_name) = child(body, "member_name") else { return Vec::new() };
            if children(member_name, "identifier").count() > 1 {
                return Vec::new();
            }
            vec![base(MemberKind::Property, text(member_name), child(body, "type_").and_then(TypeExpr::of))]
        }
        _ => Vec::new(),
    }
}

fn method(body: &SyntaxNode, mut found: Member) -> Option<Member> {
    let member_name = child(body, "member_name")?;
    if children(member_name, "identifier").count() > 1 {
        return None;
    }
    found.name = name_text(member_name);
    found.ty = child(body, "return_type").and_then(TypeExpr::of);
    found.params = parameters(child(body, "parameter_list"));
    let declared = type_parameters(body);
    found.type_params = if declared.is_empty() {
        child(member_name, "type_argument_list").map(|list| children(list, "type_argument").map(text).collect()).unwrap_or_default()
    } else {
        declared
    };
    found.bodyless = child(body, "method_body").is_none_or(|b| text(b) == ";");
    Some(found)
}

fn parameters(list: Option<&SyntaxNode>) -> Vec<Param> {
    list.into_iter()
        .flat_map(|list| children(list, "parameter"))
        .map(|parameter| Param {
            name: name_text(parameter),
            ty: child(parameter, "type_").and_then(TypeExpr::of),
            is_this: children(parameter, "parameter_modifier").any(|word| text(word) == "this"),
            optional: child(parameter, "default_argument").is_some(),
            attributes: attribute_names(parameter),
            modifier: children(parameter, "parameter_modifier").map(text).find_map(|word| match word.as_str() {
                "ref" => Some(ParameterModifier::Ref),
                "out" => Some(ParameterModifier::Out),
                "in" => Some(ParameterModifier::In),
                "params" => Some(ParameterModifier::Params),
                _ => None,
            }),
        })
        .collect()
}
