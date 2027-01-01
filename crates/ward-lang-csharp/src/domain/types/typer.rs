//! The facts of one file: the declared types of its locals, parameters, fields and properties,
//! `this`, `new T()` and `var` with an initialiser that is one of those, and the shape and the
//! members of the types it names. A name that is declared in a way this does not read, such as a
//! lambda parameter or a pattern variable, shadows a field, so it is unknown.

mod calls;
mod constants;
mod elements;
mod exprs;
mod operators;
mod queries;

use super::expr::TypeExpr;
use super::members::{key_of, members, shape};
use super::model::Part;
use super::lookup::Resolved;
use super::resolve::{Index, Typed, Where, tuple_element};
use crate::domain::syntax::{child, children, name_text, text};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, Lambdas, More, MoreFacts, SpanFacts, TypeMembers, TypeReach, UnitTypeFacts};

const SHAPES: [&str; 7] = ["union_declaration", "class_declaration", "struct_declaration", "interface_declaration", "enum_declaration", "record_declaration", "delegate_declaration"];
const WRAPPERS: [&str; 11] = [
    "expression",
    "non_assignment_expression",
    "conditional_expression",
    "operator_expression",
    "shift_expression",
    "range_expression",
    "unary_expression",
    "non_sign_unary_expression",
    "primary_expression",
    "argument_value",
    "constant_expression",
];
/// The other nodes that get the type of the expression they are.
const EXPRESSIONS: [&str; 10] = [
    "simple_name",
    "this_access",
    "object_creation_expression",
    "literal",
    "interpolated_string_expression",
    "parenthesized_expression",
    "cast_expression",
    "typeof_expression",
    "default_value_expression",
    "await_expression",
];
/// The parents of an identifier that uses a name; any other parent declares one.
const USES: [&str; 3] = ["simple_name", "namespace_or_type_name", "primary_expression"];
const DEPTH: usize = 8;

/// The type that holds the code looked at.
#[derive(Clone, Copy)]
struct TypeCtx<'a> {
    key: &'a str,
    part: &'a Part,
}

enum Written {
    Var,
    Type(Option<TypeExpr>),
    /// The variable of a `foreach` over a collection that `init` is.
    Element,
    /// The parameter of a lambda that `init`, a call of an `Enumerable` method, takes.
    Lambda,
    /// `out var`, the argument at this position of the call.
    Out(usize),
    /// The variable at this position of `var (a, b) = value`.
    Item(usize),
}

struct Local<'a> {
    name: String,
    written: Written,
    init: Option<&'a SyntaxNode>,
    /// Whether it is a `const` local.
    constant: bool,
}

/// The names a member declares.
struct MemberCtx<'a> {
    params: Vec<(String, Option<TypeExpr>)>,
    locals: Vec<Local<'a>>,
    /// How often each name is declared in the member by anything.
    declared: HashMap<String, usize>,
    method_params: Vec<String>,
    in_accessor: bool,
    /// The type a property declares, which `value` has in its `set` and `init` accessors.
    value_type: Option<TypeExpr>,
}

#[derive(Clone, Copy)]
struct Ctx<'a> {
    ty: Option<TypeCtx<'a>>,
    member: Option<&'a MemberCtx<'a>>,
    /// Whether the code is in the `set` or `init` accessor of a property.
    setter: bool,
}

/// Computes the facts of every node of a file that has one.
pub(super) struct Typer<'a> {
    index: &'a Index,
    path: &'a str,
    out: HashMap<String, SpanFacts>,
    /// The calls resolved, by span, so that a chain of calls is read once.
    calls: RefCell<HashMap<String, Resolved>>,
    /// Whether the expression of a span is a query, once asked.
    queries: RefCell<HashMap<Span, bool>>,
    shared: HashMap<String, Option<Arc<TypeMembers>>>,
    /// The spans of the expressions read, so that a chain of nodes with one span is read once.
    seen: HashSet<Span>,
    /// The types the keywords name, by keyword.
    keywords: RefCell<HashMap<String, Option<Typed>>>,
}

/// The facts by span key of the file `path`.
pub(super) fn facts_of_file(index: &Index, path: &str, tree: &SyntaxNode) -> HashMap<String, SpanFacts> {
    let mut typer = Typer { index, path, out: HashMap::new(), calls: RefCell::new(HashMap::new()), queries: RefCell::new(HashMap::new()), shared: HashMap::new(), seen: HashSet::new(), keywords: RefCell::new(HashMap::new()) };
    typer.visit(tree, Ctx { ty: None, member: None, setter: false });
    typer.out
}

/// The rare facts of a span that only says how far a type reaches.
fn reached(reach: Option<TypeReach>) -> More {
    MoreFacts { reach, ..MoreFacts::default() }.into()
}

impl Typer<'_> {
    fn put(&mut self, node: &SyntaxNode, facts: SpanFacts) {
        let known = self.out.entry(UnitTypeFacts::key(&node.span)).or_default();
        known.ty = known.ty.take().or(facts.ty);
        known.shape = known.shape.take().or(facts.shape);
        known.call = known.call.take().or(facts.call);
        known.members = known.members.take().or(facts.members);
        known.constant = known.constant.take().or(facts.constant);
        known.more = MoreFacts {
            reach: known.more.reach.or(facts.more.reach),
            hidden_cast: known.more.hidden_cast || facts.more.hidden_cast,
            lambdas: if facts.more.lambdas == Lambdas::Translated { Lambdas::Translated } else { known.more.lambdas },
            ..MoreFacts::default()
        }
        .into();
    }

    fn put_type(&mut self, node: &SyntaxNode, typed: Option<Typed>) {
        if let Some(typed) = typed {
            self.put(node, SpanFacts { ty: Some(typed.ty), ..SpanFacts::default() });
        }
    }

    fn visit(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        let kind = node.kind.as_str();
        if SHAPES.contains(&kind) {
            return self.declaration(node, ctx);
        }
        if kind == "member_declaration" && ctx.ty.is_some() && ctx.member.is_none() {
            let member = MemberCtx::of(node);
            let inner = Ctx { ty: ctx.ty, member: Some(&member), setter: false };
            return node.children.iter().for_each(|c| self.visit(c, inner));
        }
        let ctx = if is_setter(node) && ctx.member.is_some() { Ctx { setter: true, ..ctx } } else { ctx };
        self.at_node(node, ctx);
        node.children.iter().for_each(|c| self.visit(c, ctx));
    }

    fn declaration(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        let Some((key, _, part)) = self.index.site(self.path, node.span.start_offset()) else {
            return node.children.iter().for_each(|c| self.visit(c, ctx));
        };
        let inner = Ctx { ty: Some(TypeCtx { key, part }), member: None, setter: false };
        let facts = SpanFacts { shape: shape(self.index, key).map(Box::new), members: self.members_of(key), more: reached(self.index.reach(key)), ..SpanFacts::default() };
        self.put(node, facts);
        node.children.iter().for_each(|c| self.visit(c, inner));
    }

    fn members_of(&mut self, key: &str) -> Option<Arc<TypeMembers>> {
        let index = self.index;
        self.shared.entry(key.to_owned()).or_insert_with(|| members(index, key)).clone()
    }

    fn at_node(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        if ctx.ty.is_none() {
            return;
        }
        match node.kind.as_str() {
            "cast_expression" => self.cast_facts(node, ctx),
            "type_" => {
                let typed = self.written(node, ctx);
                let shaped = typed.as_ref().and_then(|t| t.decl.clone());
                let facts = SpanFacts {
                    ty: typed.map(|t| t.ty),
                    shape: shaped.as_deref().and_then(|k| shape(self.index, k)).map(Box::new),
                    members: shaped.as_deref().and_then(|k| self.members_of(k)),
                    more: reached(shaped.as_deref().and_then(|k| self.index.use_reach(k))),
                    ..SpanFacts::default()
                };
                self.put(node, facts);
            }
            "parameter" => {
                let typed = child(node, "type_").and_then(|t| self.written(t, ctx));
                self.put_type(node, typed.clone());
                self.put_type_of(child(node, "identifier"), typed);
            }
            "field_declaration" | "property_declaration" | "constant_declaration" | "local_constant_declaration" => {
                let typed = child(node, "type_").and_then(|t| self.written(t, ctx));
                self.put_type(node, typed.clone());
                self.put_type_of(child(node, "member_name"), typed.clone());
                let written = child(node, "type_").and_then(TypeExpr::of);
                for declarator in node.children.iter().filter(|c| c.kind.ends_with("_declarators")).flat_map(|c| c.children.iter()) {
                    self.put_type(declarator, typed.clone());
                    self.put_type_of(child(declarator, "identifier"), typed.clone());
                    self.put_declared_constant(declarator, written.as_ref(), ctx);
                }
            }
            "local_variable_declaration" | "non_ref_local_variable_declaration" => self.local_declaration(node, ctx),
            kind if WRAPPERS.contains(&kind) || EXPRESSIONS.contains(&kind) => self.expression_facts(node, ctx),
            _ => {}
        }
    }

    fn put_declared_constant(&mut self, declarator: &SyntaxNode, written: Option<&TypeExpr>, ctx: Ctx<'_>) {
        let Some(initializer) = child(declarator, "constant_expression") else { return };
        let Some(value) = self.declared_constant(initializer, written, ctx) else { return };
        for node in std::iter::once(declarator).chain(child(declarator, "identifier")) {
            self.put(node, SpanFacts { constant: Some(value.clone()), ..SpanFacts::default() });
        }
    }

    fn put_type_of(&mut self, node: Option<&SyntaxNode>, typed: Option<Typed>) {
        if let Some(node) = node {
            self.put_type(node, typed);
        }
    }
}

/// Typing the expressions and declarations of a body.
impl Typer<'_> {
    /// Whether the cast goes through a conversion operator and a second, unwritten cast.
    fn cast_facts(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        let target = child(node, "type_").and_then(|t| self.written(t, ctx)).and_then(|t| t.decl);
        let operand = node.children.last().filter(|operand| operand.kind != ")");
        let source = operand.and_then(|operand| self.expression(operand, ctx, DEPTH)).and_then(|typed| typed.decl);
        if let (Some(from), Some(to)) = (source, target)
            && self.index.hidden_cast(&from, &to)
        {
            self.put(node, SpanFacts { more: MoreFacts { hidden_cast: true, ..MoreFacts::default() }.into(), ..SpanFacts::default() });
        }
        self.expression_facts(node, ctx);
    }

    /// The type, the value and the call of an expression. A wrapper has the span of what it wraps,
    /// so the type and the value are read once, for the outermost of a chain of nodes with one span.
    fn expression_facts(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        if self.seen.insert(node.span) {
            let typed = self.expression(node, ctx, DEPTH);
            self.put_type(node, typed);
            if let Some(value) = self.constant(node, ctx) {
                self.put(node, SpanFacts { constant: Some(value), ..SpanFacts::default() });
            }
        }
        self.dictionary_facts(node, ctx);
        self.equality_facts(node, ctx);
        if matches!(node.kind.as_str(), "primary_expression" | "expression") && self.is_query(node, ctx, DEPTH) {
            self.put(node, SpanFacts { more: MoreFacts { lambdas: Lambdas::Translated, ..MoreFacts::default() }.into(), ..SpanFacts::default() });
        }
        if node.kind == "primary_expression"
            && node.children.get(1).is_some_and(|open| text(open) == "(")
            && let Some(resolved) = self.invocation(node, ctx, DEPTH)
        {
            self.put(node, SpanFacts { call: Some(Box::new(resolved.target)), ..SpanFacts::default() });
        }
    }

    /// The members of a project class on the `x` of `x.Keys` and `x.Values`, when the class leaves
    /// the collection and its lookup to its base: `dictionary-keys-contains` reads the ancestors.
    fn dictionary_facts(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        let [object, dot, member] = node.children.as_slice() else { return };
        if node.kind != "primary_expression" || text(dot) != "." {
            return;
        }
        match text(member).as_str() {
            "Keys" | "Values" => {
                let Some(calls::Receiver::Value(owner)) = self.receiver(object, ctx, DEPTH) else { return };
                self.put_lookup_members(object, &owner, &text(member));
            }
            "Contains" => self.inherited_collection_facts(object, ctx),
            _ => {}
        }
    }

    /// The members of the enclosing class on a bare `Keys` or `Values` that nothing in the member
    /// declares: the one it inherits.
    fn inherited_collection_facts(&mut self, object: &SyntaxNode, ctx: Ctx<'_>) {
        let name = text(object);
        let (Some(ty), Some(member)) = (ctx.ty, ctx.member) else { return };
        if !matches!(name.as_str(), "Keys" | "Values") || member.declared.contains_key(&name) || ty.part.primary.contains(&name) {
            return;
        }
        if let Some(own) = self.index.plain(ty.key) {
            self.put_lookup_members(object, &own, &name);
        }
    }

    fn put_lookup_members(&mut self, object: &SyntaxNode, owner: &Typed, collection: &str) {
        let Some(key) = owner.decl.as_deref().filter(|_| !self.index.redefines_lookup(owner, collection)) else { return };
        let facts = SpanFacts { members: self.members_of(key), ..SpanFacts::default() };
        self.put(object, facts);
    }

    fn local_declaration(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        let declared = child(node, "local_variable_type");
        let written = declared.and_then(|d| child(d, "type_")).and_then(|t| self.written(t, ctx));
        let is_var = declared.is_some_and(|d| text(d) == "var");
        for declarator in children(node, "local_variable_declarator") {
            let typed = if is_var {
                child(declarator, "local_variable_initializer").and_then(|init| self.expression(init, ctx, DEPTH))
            } else {
                written.clone()
            };
            self.put_type(declarator, typed.clone());
            self.put_type_of(child(declarator, "identifier"), typed);
        }
    }

    fn at<'c>(ctx: Ctx<'c>) -> Option<Where<'c>> {
        let ty = ctx.ty?;
        Some(Where {
            levels: &ty.part.levels,
            outer: &ty.part.outer,
            own: Some(ty.key),
            type_params: &ty.part.type_params,
            method_params: ctx.member.map_or(&[], |m| m.method_params.as_slice()),
        })
    }

    /// The type a `type_` node writes.
    fn written(&self, node: &SyntaxNode, ctx: Ctx<'_>) -> Option<Typed> {
        self.index.resolve(&TypeExpr::of(node)?, &Self::at(ctx)?)
    }

    /// The type of an expression; `depth` bounds the chain of `var` initialisers.
    fn expression(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let kind = node.kind.as_str();
        if (WRAPPERS.contains(&kind) || kind == "local_variable_initializer") && node.children.len() == 1 {
            return self.expression(&node.children[0], ctx, depth);
        }
        match kind {
            "this_access" => self.index.plain(ctx.ty?.key),
            "simple_name" => self.variable(&name_text(node), ctx, depth),
            "object_creation_expression" => self.written(child(node, "type_")?, ctx),
            "primary_expression" if Self::is_nameof(node) => self.keyword("string"),
            "primary_expression" if node.children.get(1).is_some_and(|open| text(open) == "(") => self.returned(node, ctx, depth),
            "primary_expression" if is_forgiven(node) => self.expression(node.children.first()?, ctx, depth),
            "primary_expression" if node.children.get(1).is_some_and(|open| text(open) == "[") => self.element_access(node, ctx, depth),
            "primary_expression" => self.member_access(node, ctx, depth),
            "literal" => self.literal(node),
            _ => self.composite(node, ctx, depth),
        }
    }

    /// `receiver.name` where `name` is a field or a property.
    fn member_access(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [receiver, dot, member] = node.children.as_slice() else { return None };
        if dot.kind != "." && text(dot) != "." || member.kind != "identifier" {
            return None;
        }
        if let Some(element) = self.expression(receiver, ctx, depth).and_then(|owner| tuple_element(&owner.ty, &text(member)).cloned()) {
            return Some(self.index.typed_of(&element));
        }
        match self.receiver(receiver, ctx, depth)? {
            calls::Receiver::Value(owner) => self.index.member_of(&owner, &text(member), false),
            calls::Receiver::Type(owner) => self.index.member_of(&owner, &text(member), true),
        }
    }
}

/// The facts of a comparison.
impl Typer<'_> {
    /// A call on `x == y` where the project's type of `x` has an `==` of its own, so the
    /// comparison is not one of references. The declarations of the type do not list it.
    fn equality_facts(&mut self, node: &SyntaxNode, ctx: Ctx<'_>) {
        let [left, operator, _] = node.children.as_slice() else { return };
        if node.kind != "operator_expression" || text(operator) != "==" {
            return;
        }
        let Some(owner) = self.expression(left, ctx, DEPTH).and_then(|typed| self.index.equality_operator(&typed.decl?)) else { return };
        let call = CallTarget { declaring_type: Some(owner), name: "op_Equality".to_owned(), is_static: true, ..CallTarget::default() };
        self.put(node, SpanFacts { call: Some(Box::new(call)), ..SpanFacts::default() });
    }
}

/// The types of the names used on their own.
impl Typer<'_> {
    fn field(&self, owner: &str, name: &str) -> Option<Typed> {
        let (decl, part, member) = self.index.variable(owner, name)?;
        self.index.member_type(&key_of(decl), part, member)
    }
    /// A static field or property that exactly one `using static` import has.
    fn imported_field(&self, name: &str, ctx: Ctx<'_>) -> Option<Typed> {
        let mut found = self.static_imports(ctx)?.into_iter().filter_map(|imported| self.field(imported.decl.as_deref()?, name));
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    /// A name used on its own: a parameter, a local or a field of the type.
    fn variable(&self, name: &str, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let ty = ctx.ty?;
        let member = ctx.member?;
        let params: Vec<&(String, Option<TypeExpr>)> = member.params.iter().filter(|(n, _)| n == name).collect();
        let locals: Vec<&Local<'_>> = member.locals.iter().filter(|l| l.name == name).collect();
        if member.declared.get(name).copied().unwrap_or(0) != params.len() + locals.len() {
            return None;
        }
        if params.is_empty() && locals.is_empty() {
            if name == "value" && member.in_accessor {
                return self.setter_value(member, ctx);
            }
            if ty.part.primary.contains(&name.to_owned()) {
                return None;
            }
            return self.field(ty.key, name).or_else(|| self.imported_field(name, ctx));
        }
        let depth = depth.checked_sub(1)?;
        let at = Self::at(ctx)?;
        let mut types = params.iter().map(|(_, written)| self.index.resolve(written.as_ref()?, &at)).chain(locals.iter().map(|local| match &local.written {
            Written::Type(written) => self.index.resolve(written.as_ref()?, &at),
            Written::Var => self.expression(local.init?, ctx, depth),
            Written::Element => self.enumerated(&self.expression(local.init?, ctx, depth)?),
            Written::Lambda => self.lambda_parameter(local.init?, ctx, depth),
            Written::Out(position) => self.out_argument(local.init?, *position, ctx, depth),
            Written::Item(position) => {
                let element = self.expression(local.init?, ctx, depth)?.ty.arguments.get(*position).cloned()?;
                Some(self.index.typed_of(&element))
            }
        }));
        let first = types.next()??;
        types.all(|other| other.as_ref() == Some(&first)).then_some(first)
    }
}

impl<'a> MemberCtx<'a> {
    /// The names of no member: what a field initialiser sees.
    fn empty() -> Self {
        Self { params: Vec::new(), locals: Vec::new(), declared: HashMap::new(), method_params: Vec::new(), in_accessor: false, value_type: None }
    }

    fn of(declaration: &'a SyntaxNode) -> Self {
        let mut found = Self::empty();
        if let Some(body) = child(declaration, "member_body").and_then(|b| b.children.first()) {
            for list in children(body, "parameter_list") {
                for parameter in children(list, "parameter") {
                    found.params.push((name_text(parameter), child(parameter, "type_").and_then(TypeExpr::of)));
                }
            }
            found.method_params = method_type_parameters(body);
            found.in_accessor = matches!(body.kind.as_str(), "property_declaration" | "indexer_declaration" | "event_declaration");
            if body.kind == "property_declaration" {
                found.value_type = child(body, "type_").and_then(TypeExpr::of);
            }
        }
        found.scan(declaration, declaration);
        found
    }

    fn scan(&mut self, node: &'a SyntaxNode, parent: &SyntaxNode) {
        if is_product(node) {
            return;
        }
        if node.kind == "identifier" && !USES.contains(&parent.kind.as_str()) {
            *self.declared.entry(text(node)).or_default() += 1;
        }
        if matches!(node.kind.as_str(), "local_variable_declaration" | "non_ref_local_variable_declaration") {
            let declared = child(node, "local_variable_type");
            let is_var = declared.is_some_and(|d| text(d) == "var");
            let written = declared.and_then(|d| child(d, "type_")).and_then(TypeExpr::of);
            for declarator in children(node, "local_variable_declarator") {
                self.locals.push(Local {
                    name: name_text(declarator),
                    written: if is_var { Written::Var } else { Written::Type(written.clone()) },
                    init: child(declarator, "local_variable_initializer"),
                    constant: false,
                });
            }
        }
        if node.kind == "local_constant_declaration" {
            self.scan_constants(node);
        }
        match node.kind.as_str() {
            "exception_specifier" => self.scan_catch(node),
            "foreach_statement" => self.scan_foreach(node),
            "primary_expression" => {
                self.scan_lambdas(node);
                self.scan_out_variables(node);
            }
            "declaration_pattern" => self.scan_pattern(node),
            "declaration_expression" => self.scan_declaration_expression(node),
            "expression" => self.scan_deconstruction(node),
            _ => {}
        }
        for c in &node.children {
            self.scan(c, node);
        }
    }
}

/// The variables that patterns, `out` arguments and deconstructions declare.
impl<'a> MemberCtx<'a> {
    /// The variable of `value is Type name` and of `case Type name`.
    fn scan_pattern(&mut self, node: &'a SyntaxNode) {
        let (Some(ty), Some(designation)) = (child(node, "type_"), child(node, "simple_designation")) else { return };
        self.locals.push(Local { name: text(designation), written: Written::Type(TypeExpr::of(ty)), init: None, constant: false });
    }

    /// The variable of `out Type name`.
    fn scan_declaration_expression(&mut self, node: &'a SyntaxNode) {
        let written = child(node, "local_variable_type").and_then(|declared| child(declared, "type_"));
        if let (Some(ty), Some(name)) = (written, child(node, "identifier")) {
            self.locals.push(Local { name: text(name), written: Written::Type(TypeExpr::of(ty)), init: None, constant: false });
        }
    }

    /// The `out var name` arguments of the call `node`.
    fn scan_out_variables(&mut self, node: &'a SyntaxNode) {
        let Some(list) = child(node, "argument_list") else { return };
        for (position, argument) in children(list, "argument").enumerate() {
            if let Some(name) = out_variable(argument) {
                self.locals.push(Local { name, written: Written::Out(position), init: Some(node), constant: false });
            }
        }
    }

    /// The variables of `var (a, b) = value`, which the tree holds as an assignment to a call of
    /// `var`.
    fn scan_deconstruction(&mut self, node: &'a SyntaxNode) {
        let [left, operator, value] = node.children.as_slice() else { return };
        for (position, name) in deconstructed(left).into_iter().enumerate().filter(|_| operator.kind == "assignment_operator") {
            *self.declared.entry(name.clone()).or_default() += 1;
            self.locals.push(Local { name, written: Written::Item(position), init: Some(value), constant: false });
        }
    }

    /// The variable of `catch (Type name)`.
    fn scan_catch(&mut self, node: &'a SyntaxNode) {
        if let (Some(ty), Some(name)) = (child(node, "type_"), child(node, "identifier")) {
            self.locals.push(Local { name: text(name), written: Written::Type(TypeExpr::of(ty)), init: None, constant: false });
        }
    }

    /// The variable of `foreach (var name in collection)` or `foreach (Type name in collection)`.
    fn scan_foreach(&mut self, node: &'a SyntaxNode) {
        let (Some(declared), Some(name), Some(collection)) = (child(node, "local_variable_type"), child(node, "identifier"), child(node, "expression")) else { return };
        let written = if text(declared) == "var" { Written::Element } else { Written::Type(child(declared, "type_").and_then(TypeExpr::of)) };
        self.locals.push(Local { name: text(name), written, init: Some(collection), constant: false });
    }

    /// The parameters of the lambdas that a call of an `Enumerable` method takes.
    fn scan_lambdas(&mut self, node: &'a SyntaxNode) {
        for name in elements::lambda_parameters(node) {
            self.locals.push(Local { name, written: Written::Lambda, init: Some(node), constant: false });
        }
    }

    fn scan_constants(&mut self, node: &'a SyntaxNode) {
        let written = child(node, "type_").and_then(TypeExpr::of);
        for declarator in child(node, "constant_declarators").into_iter().flat_map(|list| children(list, "constant_declarator")) {
            self.locals.push(Local { name: name_text(declarator), written: Written::Type(written.clone()), init: child(declarator, "constant_expression"), constant: true });
        }
    }
}

/// Whether the node is `a * b`, which the grammar holds as the declaration of `b` as a pointer to
/// the type `a`. Only unsafe code declares such a pointer, and there with `out`, mostly of a
/// predefined type, which no product starts with.
fn is_product(node: &SyntaxNode) -> bool {
    node.kind == "declaration_expression"
        && child(node, "local_variable_type")
            .and_then(|declared| child(declared, "type_"))
            .and_then(|ty| child(ty, "pointer_type"))
            .is_some_and(|pointer| pointer.children.first().is_some_and(|base| base.kind == "type_name"))
}

/// The names of a `var (a, b)` target, or none.
fn deconstructed(mut target: &SyntaxNode) -> Vec<String> {
    while let [only] = target.children.as_slice() {
        target = only;
    }
    let [callee, _, list, _] = target.children.as_slice() else { return Vec::new() };
    if text(callee) != "var" {
        return Vec::new();
    }
    children(list, "argument").map(text).collect()
}

/// The name `argument` declares when it is `out var name`.
fn out_variable(argument: &SyntaxNode) -> Option<String> {
    let value = child(argument, "argument_value")?;
    let mut inner = child(value, "variable_reference")?;
    while inner.kind != "declaration_expression" {
        let [only] = inner.children.as_slice() else { return None };
        inner = only;
    }
    let is_var = child(inner, "local_variable_type").is_some_and(|declared| text(declared) == "var");
    is_var.then(|| child(inner, "identifier").map(text)).flatten()
}

/// Whether the node is `value!`.
fn is_forgiven(node: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [_, bang] if bang.kind == "null_forgiving_operator")
}

/// Whether the node is the `set` or `init` accessor of a property.
fn is_setter(node: &SyntaxNode) -> bool {
    node.kind == "accessor_declaration" && child(node, "accessor_keyword").is_some_and(|keyword| matches!(text(keyword).as_str(), "set" | "init"))
}

fn method_type_parameters(body: &SyntaxNode) -> Vec<String> {
    let declared: Vec<String> = child(body, "type_parameter_list")
        .map(|list| children(list, "type_parameter_declaration").map(text).collect())
        .unwrap_or_default();
    if !declared.is_empty() {
        return declared;
    }
    child(body, "member_name")
        .and_then(|name| child(name, "type_argument_list"))
        .map(|list| children(list, "type_argument").map(text).collect())
        .unwrap_or_default()
}
