//! The flow sites of Java nodes: calls, member reads and writes, literals, parameters with
//! annotations and the synthetic sites that mark what a call does to its value.

use ward_analysis_engine::domain::regex::Builtin;
use super::accesses::Accesses;
use super::calls::{
    DECODED_URI, PRIMITIVE, PROPERTY, REQUEST_URI, arguments_of, called_name, created_type,
    creation_arguments, creation_site, is_array_length, is_creation, is_decoded_request_uri,
    is_request_uri, is_standard_property, returns_primitive, spans_of, synthetic,
};
use super::fields::Field;
use super::names::identifier_of;
use super::queries;
use super::responses;
use super::site_parts::{literal_site, store_site};
use super::strips;
use super::syntax::{all_of, first_of, parts, text, unwrap};
use super::types::TypeNames;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode};

const OPAQUE: [&str; 2] = ["lambdaExpression", "classBody"];
const MEMBER_PARTS: usize = 3;
const CREATED_AS: &str = "ward:created-as:";
const YAML: &str = "org.yaml.snakeyaml.Yaml";
const SAFE_CONSTRUCTOR: &str = "org.yaml.snakeyaml.constructor.SafeConstructor";
/// What a `Yaml` made with a `SafeConstructor` is created as: it only builds plain data.
const SAFE_YAML: &str = "org.yaml.snakeyaml.Yaml#safe-constructor";
/// The name of the site that marks a load of a `Yaml` made with a `SafeConstructor`.
const SAFE_YAML_LOAD: &str = "<safe-yaml-load>";
const YAML_LOADS: [&str; 3] = ["load", "loadAll", "loadAs"];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

static IDENTIFIER: LazyLock<Builtin> = LazyLock::new(|| regex(r"[A-Za-z_$][\w$]*"));

/// The type of the object that `value` creates.
fn created_by(types: &TypeNames, value: &SyntaxNode) -> Option<String> {
    let mut node = value;
    let inner = parts(node);
    if node.kind == "variableInitializer" && inner.len() == 1 {
        node = inner[0];
    }
    let creation = parts(unwrap(node));
    if !is_creation(&creation) {
        return None;
    }
    let created = created_type(types, creation[1])?;
    Some(if created == YAML && has_safe_constructor(types, creation[1]) { SAFE_YAML.to_owned() } else { created })
}

/// Whether a constructor argument of the creator is `new SafeConstructor(...)`.
fn has_safe_constructor(types: &TypeNames, creator: &SyntaxNode) -> bool {
    creation_arguments(creator).into_iter().any(|argument| {
        let inner = parts(unwrap(argument));
        is_creation(&inner) && created_type(types, inner[1]).is_some_and(|created| created == SAFE_CONSTRUCTOR)
    })
}

/// What the lowering has learned about the names of one body.
#[derive(Default)]
pub(super) struct State {
    pub(super) declared: HashMap<String, String>,
    pub(super) created: HashMap<String, String>,
    pub(super) shadowed: HashSet<String>,
    pub(super) json: bool,
}

/// What the fields of a type and of its enclosing types say about their names, the same for every
/// body of the type.
#[derive(Clone, Default)]
pub(super) struct FieldFacts {
    names: HashSet<String>,
    declared: HashMap<String, String>,
    created: HashMap<String, String>,
}

impl FieldFacts {
    /// The facts of a type that declares `fields`, inside a type with these facts.
    pub(super) fn of_type(&self, fields: &[Field], types: &TypeNames) -> Self {
        let mut facts = self.clone();
        for field in fields {
            facts.declare(field, types);
        }
        facts
    }

    fn declare(&mut self, field: &Field, types: &TypeNames) {
        let qualified = format!("this.{}", field.name);
        self.names.insert(field.name.clone());
        self.declared
            .insert(field.name.clone(), field.type_name.clone());
        self.declared
            .insert(qualified.clone(), field.type_name.clone());
        let created = field
            .initializer
            .as_ref()
            .filter(|_| field.is_final)
            .and_then(|initializer| created_by(types, initializer));
        if let Some(created) = created {
            self.created.insert(field.name.clone(), created.clone());
            self.created.insert(qualified, created);
        }
    }
}

/// The sites of the nodes of one body. What the body says about a name in `state` hides what the
/// fields say about it.
pub(super) struct JavaSites {
    pub(super) types: Rc<TypeNames>,
    accesses: Rc<Accesses>,
    fields: Rc<FieldFacts>,
    pub(super) state: RefCell<State>,
}

/// Declarations of locals and created objects.
impl JavaSites {
    pub(super) fn new(
        types: Rc<TypeNames>,
        accesses: Rc<Accesses>,
        fields: Rc<FieldFacts>,
    ) -> Self {
        Self {
            types,
            accesses,
            fields,
            state: RefCell::new(State::default()),
        }
    }

    /// The written type of a local, a parameter or a field.
    fn declared_type(&self, name: &str) -> Option<String> {
        let state = self.state.borrow();
        state
            .declared
            .get(name)
            .or_else(|| self.fields.declared.get(name))
            .cloned()
    }

    fn collect_declared(&self, node: &SyntaxNode) {
        if node.kind == "variableDeclaratorId" {
            self.state
                .borrow_mut()
                .shadowed
                .insert(identifier_of(Some(node)).map(text).unwrap_or_default());
        } else if node.kind == "catchClause" || node.kind == "lambdaParameters" {
            self.collect_identifiers(node);
        }
        node.children
            .iter()
            .for_each(|child| self.collect_declared(child));
    }

    fn collect_identifiers(&self, node: &SyntaxNode) {
        if node.kind == "identifier" {
            self.state.borrow_mut().shadowed.insert(text(node));
        }
        node.children
            .iter()
            .for_each(|child| self.collect_identifiers(child));
    }

    fn declare_created(&self, name: &str, initializer: Option<&SyntaxNode>) {
        let created = initializer
            .and_then(|i| created_by(&self.types, i))
            .unwrap_or_default();
        self.state
            .borrow_mut()
            .created
            .insert(name.to_owned(), created);
    }

    fn assign_created(&self, name: &str, value: &SyntaxNode) {
        let now = created_by(&self.types, value).unwrap_or_default();
        let mut state = self.state.borrow_mut();
        let known = state
            .created
            .get(name)
            .or_else(|| self.fields.created.get(name));
        let merged = match known {
            Some(old) if *old != now => String::new(),
            Some(old) => old.clone(),
            None => now,
        };
        state.created.insert(name.to_owned(), merged);
    }

    /// Records the names the parameters and the body declare, which hide fields of the same name.
    pub(super) fn shadowed_by(&self, roots: &[Option<&SyntaxNode>]) {
        for root in roots.iter().flatten() {
            self.collect_declared(root);
        }
    }

    fn is_bare_field(&self, node: &SyntaxNode) -> bool {
        let written = text(node);
        IDENTIFIER.is_whole_match(&written)
            && self.fields.names.contains(&written)
            && !self.state.borrow().shadowed.contains(&written)
    }
}

/// Facts about fields and created objects.
impl JavaSites {
    pub(super) fn json_response(&self, json: bool) {
        self.state.borrow_mut().json = json;
    }

    fn field_site(
        kind: FlowSiteKind,
        name: &SyntaxNode,
        arguments: Vec<Span>,
        span: Span,
    ) -> FlowSite {
        FlowSite {
            kind,
            name: text(name).into(),
            qualifier: "this".into(),
            receiver_type: None,
            annotations: Default::default(),
            arguments: arguments.into(),
            span,
        }
    }

    fn receiver_type(&self, qualifier: &str) -> Option<String> {
        if qualifier.is_empty() {
            return None;
        }
        match self.declared_type(qualifier) {
            None => self.types.resolve_type_name(qualifier),
            Some(written) => self.types.resolve(&written),
        }
    }

    /// Whether the receiver of a call is a `Yaml` that was made with a `SafeConstructor`.
    fn is_safe_yaml(&self, receiver: &SyntaxNode, qualifier: &str) -> bool {
        let safe = format!("{CREATED_AS}{SAFE_YAML}");
        self.creation_annotations(receiver, qualifier).contains(&safe)
    }

    /// What the value of a local or a field was created as.
    fn created_as(&self, name: &str) -> Option<String> {
        let state = self.state.borrow();
        state
            .created
            .get(name)
            .or_else(|| self.fields.created.get(name))
            .cloned()
    }

    fn creation_annotations(&self, receiver: &SyntaxNode, qualifier: &str) -> Vec<String> {
        let created =
            created_by(&self.types, receiver).or_else(|| self.created_as(qualifier));
        created
            .filter(|name| !name.is_empty())
            .map(|name| vec![format!("{CREATED_AS}{name}")])
            .unwrap_or_default()
    }
}

impl FlowSites for JavaSites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        found
    }
}

/// Walking expressions for sites.
impl JavaSites {
    fn walk(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if self.accesses.is_skipped(node) || OPAQUE.contains(&node.kind.as_str()) {
            return;
        }
        match node.kind.as_str() {
            "expression" => self.expression(node, found),
            "methodCall" => self.call(node, None, "", found),
            "formalParameters" | "lambdaParameters" => found.extend(self.parameters(node)),
            "localVariableDeclaration" => self.local_variable(node, found),
            _ => self.children(node, found),
        }
    }

    fn children(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        node.children
            .iter()
            .for_each(|child| self.walk(child, found));
    }

    fn expression(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let inner = parts(node);
        if is_creation(&inner) {
            return self.creation(node, inner[1], found);
        }
        if inner.len() == 1 && self.is_bare_field(node) {
            found.push(Self::field_site(
                FlowSiteKind::MemberRead,
                node,
                Vec::new(),
                node.span,
            ));
            return;
        }
        if inner.len() == MEMBER_PARTS && text(inner[1]) == "=" {
            return self.assignment(node, &inner, found);
        }
        if inner.len() != MEMBER_PARTS || text(inner[1]) != "." {
            self.children(node, found);
            found.extend(queries::concatenation(node));
            return;
        }
        self.member(node, inner[0], inner[2], found);
    }

    fn local_variable(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        self.children(node, found);
        let inner = parts(node);
        let ty = first_of(&inner, "typeType");
        let Some(variables) = first_of(&inner, "variableDeclarators") else {
            return;
        };
        for declarator in all_of(&parts(variables), "variableDeclarator") {
            let declarator_parts = parts(declarator);
            let initializer = first_of(&declarator_parts, "variableInitializer");
            if let Some(id) = first_of(&declarator_parts, "variableDeclaratorId") {
                let name = identifier_of(Some(id)).map(text).unwrap_or_default();
                if let Some(ty) = ty {
                    self.state
                        .borrow_mut()
                        .declared
                        .insert(name.clone(), text(ty));
                }
                self.declare_created(&name, initializer);
            }
            if let Some(initializer) = initializer {
                found.extend(literal_site(initializer, "value"));
            }
        }
    }

    fn assignment(&self, node: &SyntaxNode, inner: &[&SyntaxNode], found: &mut Vec<FlowSite>) {
        let field = self.is_bare_field(inner[0]);
        if field {
            self.walk(inner[2], found);
        } else {
            self.children(node, found);
        }
        found.extend(literal_site(inner[2], "value"));
        self.assign_created(&text(inner[0]), inner[2]);
        if field {
            found.push(Self::field_site(
                FlowSiteKind::MemberWrite,
                inner[0],
                vec![inner[2].span],
                node.span,
            ));
        } else {
            found.extend(store_site(inner[0], inner[2], node.span));
        }
    }

    fn creation(&self, node: &SyntaxNode, creator: &SyntaxNode, found: &mut Vec<FlowSite>) {
        self.children(creator, found);
        creation_arguments(creator)
            .iter()
            .for_each(|argument| found.extend(literal_site(argument, "argument")));
        found.extend(creation_site(&self.types, node, creator));
    }
}

/// Member accesses and calls.
impl JavaSites {
    fn member(
        &self,
        node: &SyntaxNode,
        receiver: &SyntaxNode,
        member: &SyntaxNode,
        found: &mut Vec<FlowSite>,
    ) {
        let qualifier = text(receiver);
        if member.kind == "methodCall" {
            self.walk(receiver, found);
            self.call(member, Some(receiver), &qualifier, found);
        } else if member.kind == "identifier" {
            self.walk(receiver, found);
            let declared = self.declared_type(&qualifier);
            found.extend(self.member_read(node, receiver, member, declared.as_deref()));
        } else {
            self.children(node, found);
        }
    }

    fn member_read(
        &self,
        node: &SyntaxNode,
        receiver: &SyntaxNode,
        member: &SyntaxNode,
        declared: Option<&str>,
    ) -> Vec<FlowSite> {
        let qualifier = text(receiver);
        let name = text(member);
        let mut found = vec![FlowSite {
            kind: FlowSiteKind::MemberRead,
            name: name.clone().into(),
            qualifier: qualifier.clone().into(),
            receiver_type: self.receiver_type(&qualifier).map(Into::into),
            annotations: Default::default(),
            arguments: Default::default(),
            span: node.span,
        }];
        if is_array_length(&name, declared) {
            found.push(synthetic(
                PRIMITIVE,
                &qualifier,
                vec![receiver.span],
                node.span,
            ));
        }
        found
    }

    fn call(
        &self,
        call: &SyntaxNode,
        receiver: Option<&SyntaxNode>,
        qualifier: &str,
        found: &mut Vec<FlowSite>,
    ) {
        let arguments = arguments_of(call);
        arguments
            .iter()
            .for_each(|argument| self.walk(argument, found));
        arguments
            .iter()
            .for_each(|argument| found.extend(literal_site(argument, "argument")));
        found.push(FlowSite {
            kind: FlowSiteKind::Call,
            name: called_name(call).into(),
            qualifier: qualifier.into(),
            receiver_type: self.receiver_type(qualifier).map(Into::into),
            annotations: receiver
                .map_or_else(Vec::new, |r| self.creation_annotations(r, qualifier)).into(),
            arguments: spans_of(&arguments).into(),
            span: call.span,
        });
        found.extend(self.synthetic_sites(call, receiver, qualifier));
    }

    fn synthetic_sites(
        &self,
        call: &SyntaxNode,
        receiver: Option<&SyntaxNode>,
        qualifier: &str,
    ) -> Vec<FlowSite> {
        let mut found = Vec::new();
        let name = called_name(call);
        let arguments = arguments_of(call);
        let texts: Vec<String> = arguments.iter().map(|a| text(a)).collect();
        let receiver_type = self.receiver_type(qualifier);
        if let Some(receiver) = receiver {
            let types = |written: &str| self.receiver_type(written);
            if strips::removes_all(&name, &texts, qualifier, &types) {
                found.push(synthetic(
                    strips::NAME,
                    qualifier,
                    vec![receiver.span],
                    call.span,
                ));
            }
            if returns_primitive(&name, receiver_type.as_deref()) {
                let mut covered = vec![receiver.span];
                covered.extend(spans_of(&arguments));
                found.push(synthetic(PRIMITIVE, qualifier, covered, call.span));
            }
        }
        found.extend(self.trusted(
            &name,
            receiver.is_some(),
            qualifier,
            call,
            &texts,
            receiver_type.as_deref(),
        ));
        if receiver.is_some() {
            found.extend(queries::format(&name, qualifier, &arguments, call.span));
        }
        if receiver.is_some_and(|r| YAML_LOADS.contains(&name.as_str()) && self.is_safe_yaml(r, qualifier)) {
            found.push(synthetic(SAFE_YAML_LOAD, qualifier, spans_of(&arguments), call.span));
        }
        let json = self.state.borrow().json;
        if json && responses::writes_body(&name, qualifier, receiver_type.as_deref()) {
            found.push(synthetic(
                responses::NAME,
                qualifier,
                spans_of(&arguments),
                call.span,
            ));
        }
        found
    }

    fn trusted(
        &self,
        name: &str,
        has_receiver: bool,
        qualifier: &str,
        call: &SyntaxNode,
        texts: &[String],
        receiver_type: Option<&str>,
    ) -> Vec<FlowSite> {
        let mut found = Vec::new();
        if is_standard_property(name, receiver_type, texts) {
            found.push(synthetic(PROPERTY, qualifier, vec![call.span], call.span));
        }
        if is_request_uri(name, has_receiver, texts) {
            found.push(synthetic(
                REQUEST_URI,
                qualifier,
                vec![call.span],
                call.span,
            ));
        }
        if is_decoded_request_uri(name, receiver_type, texts) {
            found.push(synthetic(DECODED_URI, qualifier, Vec::new(), call.span));
        }
        found
    }
}
