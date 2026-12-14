//! The types of the expressions of one file, from what the source states: annotations, literals,
//! casts, constructors, the signatures of the project's functions and methods, and the standard
//! methods the table knows. A binding that anything else introduces hides an outer one of the same
//! name, and its type is unknown; so no type is ever carried to a name it does not belong to.
use super::index::{FnSig, Index, ItemId, Kind, Resolved, generics_of};
use super::lower::{Scope, lower};
use super::std_table::{constructed, integer, method, plain, with};
use crate::domain::trees::{all, child, children, find, name, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FieldRef, SpanFacts, TypeMembers, TypeRef, UnitTypeFacts};

/// The type of an expression and the call it makes, when each is known.
#[derive(Clone, Default)]
struct Typed {
    ty: Option<TypeRef>,
    call: Option<CallTarget>,
    /// What else is known of the place, such as `variant:tuple` for a path to a tuple variant.
    notes: Vec<String>,
}

impl Typed {
    fn of(ty: Option<TypeRef>) -> Self {
        Self { ty, call: None, notes: Vec::new() }
    }
}

#[derive(Clone)]
struct Context {
    generics: BTreeSet<String>,
    self_type: Option<TypeRef>,
}

type SpanKey = (usize, usize, usize, usize);

fn key_of(span: &Span) -> SpanKey {
    (span.start_line(), span.start_column(), span.end_line(), span.end_column())
}

/// The facts of every expression of `tree`, which is the file `file` of the project `index`.
pub(super) fn facts_of_file(index: &Index, file: &str, tree: &SyntaxNode) -> BTreeMap<String, SpanFacts> {
    let mut typer = Typer { index, file, scopes: vec![BTreeMap::new()], contexts: Vec::new(), memo: HashMap::new(), facts: BTreeMap::new() };
    typer.visit(tree);
    typer.facts
}

struct Typer<'a> {
    index: &'a Index,
    file: &'a str,
    scopes: Vec<BTreeMap<String, Option<TypeRef>>>,
    contexts: Vec<Context>,
    memo: HashMap<SpanKey, Typed>,
    facts: BTreeMap<String, SpanFacts>,
}

impl Typer<'_> {
    fn context(&self) -> Context {
        self.contexts.last().cloned().unwrap_or_else(|| Context { generics: BTreeSet::new(), self_type: None })
    }

    fn scope(&self) -> Scope<'_> {
        let context = self.contexts.last();
        Scope::new(self.file, context.map(|c| c.generics.clone()).unwrap_or_default(), context.and_then(|c| c.self_type.clone()))
    }

    fn bind(&mut self, variable: String, ty: Option<TypeRef>) {
        if let Some(innermost) = self.scopes.last_mut() {
            innermost.insert(variable, ty);
        }
    }

    fn lookup(&self, variable: &str) -> Option<&Option<TypeRef>> {
        self.scopes.iter().rev().find_map(|scope| scope.get(variable))
    }

    fn visit(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "function_" => self.function(node),
            "implementation" => self.implementation(node),
            "letStatement" => self.let_statement(node),
            "blockExpression" => {
                self.scopes.push(BTreeMap::new());
                node.children.iter().for_each(|c| self.visit(c));
                self.scopes.pop();
            }
            "structPattern" => {
                self.record_struct_pattern(node);
                node.children.iter().for_each(|c| self.visit(c));
            }
            "structPatternField" => {
                // `S { a }` binds `a`, though no `identifierPattern` says so.
                if !node.children.iter().any(|c| c.kind == "':'") {
                    for name_node in all(node, "identifier") {
                        self.bind(name(name_node), None);
                    }
                }
                node.children.iter().for_each(|c| self.visit(c));
            }
            "identifierPattern" => {
                if let Some(identifier) = child(node, "identifier") {
                    self.bind(name(identifier), None);
                }
            }
            "expression" | "pathExpression" | "literalExpression" => {
                self.record(node);
                node.children.iter().for_each(|c| self.visit(c));
            }
            _ => node.children.iter().for_each(|c| self.visit(c)),
        }
    }

    fn record(&mut self, node: &SyntaxNode) {
        let mut typed = self.typed(node);
        if let Some(kind) = typed.ty.as_ref().and_then(|ty| self.kind_note(ty)) {
            typed.notes.push(kind);
        }
        if typed.ty.is_some() || typed.call.is_some() || !typed.notes.is_empty() {
            let facts = SpanFacts { ty: typed.ty, call: typed.call, annotations: typed.notes, ..SpanFacts::default() };
            self.facts.insert(UnitTypeFacts::key(&node.span), facts);
        }
    }

    /// `kind:struct` or `kind:enum` for a type the project declares.
    fn kind_note(&self, ty: &TypeRef) -> Option<String> {
        let id = self.index.item_of_key(&ty.name)?;
        match &self.index.items[id].kind {
            Kind::Struct { .. } => Some("kind:struct".to_owned()),
            Kind::Enum { .. } => Some("kind:enum".to_owned()),
            _ => None,
        }
    }

    fn put(&mut self, node: &SyntaxNode, ty: Option<TypeRef>) {
        if ty.is_some() {
            self.facts.insert(UnitTypeFacts::key(&node.span), SpanFacts { ty, ..SpanFacts::default() });
        }
    }

    /// The fields and flags of the struct that a struct pattern names.
    fn record_struct_pattern(&mut self, node: &SyntaxNode) {
        let Some(segments) = segments_of(node) else { return };
        let Resolved::Item(id) = self.index.resolve(self.file, &segments) else { return };
        let item = &self.index.items[id];
        let Kind::Struct { fields, tuple: false, non_exhaustive } = &item.kind else { return };
        let listed = fields.iter().map(|f| FieldRef { name: f.name.clone(), ty: f.ty.clone(), is_static: false, accessibility: None, annotations: if f.public { vec!["pub".to_owned()] } else { Vec::new() } }).collect();
        let members = TypeMembers { fields: listed, ..TypeMembers::default() };
        let notes = if *non_exhaustive { vec!["non_exhaustive".to_owned()] } else { Vec::new() };
        let facts = SpanFacts { ty: Some(plain(&item.key)), members: Some(std::sync::Arc::new(members)), annotations: notes, ..SpanFacts::default() };
        self.facts.insert(UnitTypeFacts::key(&node.span), facts);
    }

    fn implementation(&mut self, node: &SyntaxNode) {
        let block = child(node, "inherentImpl").or_else(|| child(node, "traitImpl"));
        let Some(block) = block else { return };
        let generics = generics_of(block);
        let inherent = block.kind == "inherentImpl";
        let self_type = if inherent { child(block, "type_") } else { children(block, "type_").last() };
        let owner = self_type.and_then(|ty| lower(self.index, ty, &Scope::new(self.file, generics.clone(), None)));
        if let Some(path) = child(block, "typePath") {
            let written = lower(self.index, path, &Scope::new(self.file, generics.clone(), None));
            self.put(path, written);
        }
        self.contexts.push(Context { generics, self_type: owner });
        block.children.iter().for_each(|c| self.visit(c));
        self.contexts.pop();
    }

    fn function(&mut self, node: &SyntaxNode) {
        let mut context = self.context();
        context.generics.extend(generics_of(node));
        self.contexts.push(context);
        let outer = std::mem::replace(&mut self.scopes, vec![BTreeMap::new()]);
        if let Some(params) = child(node, "functionParameters") {
            self.parameters(params);
        }
        node.children.iter().filter(|c| c.kind == "blockExpression").for_each(|body| self.visit(body));
        self.scopes = outer;
        self.contexts.pop();
    }

    fn parameters(&mut self, params: &SyntaxNode) {
        for parameter in &params.children {
            match parameter.kind.as_str() {
                "selfParam" => self.bind_self(parameter),
                "functionParam" => self.bind_parameter(parameter),
                _ => {}
            }
        }
    }

    fn bind_self(&mut self, parameter: &SyntaxNode) {
        let own = self.context().self_type;
        let typed = find(parameter, "type_").map(|ty| lower(self.index, ty, &self.scope()));
        let ty = match typed {
            Some(written) => written,
            None => own.map(|owner| reference_to(parameter, owner)),
        };
        self.bind("self".to_owned(), ty);
    }

    fn bind_parameter(&mut self, parameter: &SyntaxNode) {
        let Some(pattern) = find(parameter, "functionParamPattern") else { return };
        let ty = child(pattern, "type_").and_then(|ty| lower(self.index, ty, &self.scope()));
        let bound = child(pattern, "pattern");
        match bound.and_then(simple_binding) {
            Some(variable) => self.bind(variable, ty),
            None => self.bind_unknown(pattern),
        }
    }

    fn bind_unknown(&mut self, node: &SyntaxNode) {
        for pattern in all(node, "identifierPattern") {
            if let Some(identifier) = child(pattern, "identifier") {
                self.bind(name(identifier), None);
            }
        }
    }

    fn let_statement(&mut self, node: &SyntaxNode) {
        let written = child(node, "type_").map(|ty| lower(self.index, ty, &self.scope()));
        if let (Some(annotation), Some(Some(known))) = (child(node, "type_"), &written) {
            self.put(annotation, Some(known.clone()));
        }
        let mut initial = None;
        for part in &node.children {
            if part.kind == "expression" {
                self.visit(part);
                initial = initial.or_else(|| Some(self.typed(part).ty));
            } else if part.kind != "patternNoTopAlt" && part.kind != "type_" {
                self.visit(part);
            }
        }
        let Some(pattern) = child(node, "patternNoTopAlt") else { return };
        for destructured in all(pattern, "structPattern") {
            self.record_struct_pattern(destructured);
        }
        match simple_binding(pattern) {
            Some(variable) => self.bind(variable, written.unwrap_or_else(|| initial.flatten())),
            None => self.bind_unknown(pattern),
        }
    }

    fn typed(&mut self, node: &SyntaxNode) -> Typed {
        let key = key_of(&node.span);
        if let Some(known) = self.memo.get(&key) {
            return known.clone();
        }
        let found = match node.kind.as_str() {
            "literalExpression" => Typed::of(literal(node)),
            "pathExpression" => self.path_expression(node),
            "structExpression" => self.struct_literal(node),
            "expression" => self.compound(node),
            _ => Typed::default(),
        };
        self.memo.insert(key, found.clone());
        found
    }

    /// The struct of the project that a struct literal builds.
    fn struct_literal(&self, node: &SyntaxNode) -> Typed {
        let Some(segments) = segments_of(node) else { return Typed::default() };
        match self.index.resolve(self.file, &segments) {
            Resolved::Item(id) if matches!(self.index.items[id].kind, Kind::Struct { .. }) => Typed::of(Some(plain(&self.index.items[id].key))),
            _ => Typed::default(),
        }
    }

    fn compound(&mut self, node: &SyntaxNode) -> Typed {
        let kids = &node.children;
        let first = kids.first();
        match (first.map(|f| f.kind.as_str()), kids.len()) {
            (Some(_), 1) => self.typed(&kids[0]),
            (Some("'&'" | "'&&'"), _) => self.reference(node),
            (Some("'*'" | "'!'" | "'-'"), _) => self.unary(node),
            (Some("'('"), _) => kids.get(1).map_or_else(Typed::default, |inner| self.typed(inner)),
            (Some("'['"), _) => Typed::of(self.array(node)),
            (Some("expression"), _) => self.postfix(node),
            _ => Typed::default(),
        }
    }

    fn reference(&mut self, node: &SyntaxNode) -> Typed {
        let mutable = node.children.iter().any(|c| c.kind == "'mut'");
        let Some(inner) = node.children.iter().rev().find(|c| c.kind == "expression") else { return Typed::default() };
        let inner = self.typed(inner).ty;
        Typed::of(inner.map(|inner| with(if mutable { "&mut" } else { "&" }, vec![inner])))
    }

    fn unary(&mut self, node: &SyntaxNode) -> Typed {
        let Some(inner) = node.children.iter().find(|c| c.kind == "expression") else { return Typed::default() };
        let inner = self.typed(inner).ty;
        let operator = node.children[0].kind.as_str();
        Typed::of(match (operator, inner) {
            ("'*'", Some(reference)) if matches!(reference.name.as_str(), "&" | "&mut" | "Box") => reference.arguments.first().cloned().filter(|t| t.name != "_"),
            ("'!'" | "'-'", Some(operand)) if operand.primitive && operand.name != "str" => Some(operand),
            _ => None,
        })
    }

    fn array(&mut self, node: &SyntaxNode) -> Option<TypeRef> {
        let elements = child(node, "arrayElements")?;
        let items: Vec<&SyntaxNode> = children(elements, "expression").collect();
        let repeated = elements.children.iter().any(|c| c.kind == "';'");
        let length = if repeated { text(items.get(1)?).parse::<usize>().ok()? } else { items.len() };
        let element = items.first().and_then(|first| self.typed(first).ty).unwrap_or_else(|| plain("_"));
        Some(with(&format!("[;{length}]"), vec![element]))
    }

    fn postfix(&mut self, node: &SyntaxNode) -> Typed {
        let kids = &node.children;
        let Some(operator) = kids.get(1) else { return Typed::default() };
        match operator.kind.as_str() {
            "'as'" => Typed::of(kids.get(2).and_then(|ty| lower(self.index, ty, &self.scope()))),
            "'('" => self.call(node),
            "'.'" => self.member(node),
            "comparisonOperator" | "'&&'" | "'||'" => Typed::of(Some(plain("bool"))),
            "'+'" | "'-'" | "'*'" | "'/'" | "'%'" | "'&'" | "'|'" | "'^'" => self.arithmetic(node),
            _ => Typed::default(),
        }
    }

    fn arithmetic(&mut self, node: &SyntaxNode) -> Typed {
        let operands: Vec<&SyntaxNode> = children(node, "expression").collect();
        let [left, right] = operands.as_slice() else { return Typed::default() };
        let (left, right) = (self.typed(left).ty, self.typed(right).ty);
        Typed::of(match (left, right) {
            (Some(l), Some(r)) if l == r && integer(&l.name).is_some() => Some(l),
            _ => None,
        })
    }

    fn path_expression(&mut self, node: &SyntaxNode) -> Typed {
        let Some(segments) = segments_of(node) else { return Typed::default() };
        match segments.as_slice() {
            [only] => Typed::of(self.lookup(only).cloned().flatten()),
            [owner, constant] if integer(owner).is_some() && self.is_free(owner) => Typed::of(match constant.as_str() {
                "BITS" => Some(plain("u32")),
                "MAX" | "MIN" => Some(plain(owner)),
                _ => None,
            }),
            [owner @ .., variant] => self.variant_path(owner, variant),
            [] => Typed::default(),
        }
    }

    /// A path to a variant of an enum of the project, which says how the variant holds its data.
    fn variant_path(&self, owner: &[String], variant: &str) -> Typed {
        let Resolved::Item(id) = self.index.resolve(self.file, owner) else { return Typed::default() };
        let item = &self.index.items[id];
        let Kind::Enum { variants } = &item.kind else { return Typed::default() };
        let Some((_, shape)) = variants.iter().find(|(known, _)| known == variant) else { return Typed::default() };
        let note = format!("variant:{}", format!("{shape:?}").to_ascii_lowercase());
        Typed { ty: None, call: None, notes: vec![note, format!("enum:{}", item.key)] }
    }

    fn is_free(&self, candidate: &str) -> bool {
        self.index.resolve(self.file, &[candidate.to_owned()]) == Resolved::Std(candidate.to_owned())
    }

    fn call(&mut self, node: &SyntaxNode) -> Typed {
        let callee = &node.children[0];
        let Some(path) = find_path(callee) else { return Typed::default() };
        let Some(segments) = segments_of(path) else { return Typed::default() };
        if let [only] = segments.as_slice() {
            if self.lookup(only).is_some() {
                return Typed::default();
            }
            return self.plain_call(only, node);
        }
        if let Resolved::Item(id) = self.index.resolve(self.file, &segments)
            && matches!(self.index.items[id].kind, Kind::Function(_))
        {
            return self.item_call(id);
        }
        self.qualified_call(&segments)
    }

    fn plain_call(&mut self, function: &str, node: &SyntaxNode) -> Typed {
        match self.index.resolve(self.file, &[function.to_owned()]) {
            Resolved::Item(id) => self.item_call(id),
            _ if self.index.is_free(self.file, function) => self.prelude_call(function, node),
            _ => Typed::default(),
        }
    }

    fn item_call(&self, id: ItemId) -> Typed {
        let item = &self.index.items[id];
        match &item.kind {
            Kind::Function(sig) => Typed { ty: sig.ret.clone(), call: Some(target(self.index, None, &item.name, sig)), notes: Vec::new() },
            Kind::Struct { tuple: true, .. } => Typed::of(Some(plain(&item.key))),
            _ => Typed::default(),
        }
    }

    fn prelude_call(&mut self, function: &str, node: &SyntaxNode) -> Typed {
        let argument = child(node, "callParams").and_then(|params| children(params, "expression").next()).and_then(|first| self.typed(first).ty);
        let unknown = || plain("_");
        Typed::of(match function {
            "Some" => Some(with("Option", vec![argument.unwrap_or_else(unknown)])),
            "Ok" => Some(with("Result", vec![argument.unwrap_or_else(unknown), unknown()])),
            _ => None,
        })
    }

    fn qualified_call(&self, segments: &[String]) -> Typed {
        let Some((last, names)) = segments.split_last() else { return Typed::default() };
        let resolved = if names.len() == 1 && names[0] == "Self" { self.context().self_type.and_then(|t| self.index.item_of_key(&t.name)).map_or(Resolved::Unknown, Resolved::Item) } else { self.index.resolve(self.file, names) };
        match resolved {
            Resolved::Std(short) if constructed(&short, last) => Typed::of(Some(plain(&short))),
            Resolved::Std(short) if integer(&short).is_some() && last == "from" => Typed::of(Some(plain(&short))),
            Resolved::Item(id) => self.associated_call(id, last),
            Resolved::External(path) | Resolved::StdPath(path) => Typed { ty: None, call: Some(external_target(&path, last)), notes: Vec::new() },
            _ => Typed::default(),
        }
    }

    fn associated_call(&self, id: ItemId, function: &str) -> Typed {
        let item = &self.index.items[id];
        if let Kind::Enum { variants } = &item.kind
            && variants.iter().any(|(known, _)| known == function)
        {
            return Typed::of(Some(plain(&item.key)));
        }
        match self.index.method(id, function) {
            Some(sig) => Typed { ty: sig.ret.clone(), call: Some(target(self.index, Some(plain(&item.key)), function, sig)), notes: Vec::new() },
            None => Typed::default(),
        }
    }

    fn member(&mut self, node: &SyntaxNode) -> Typed {
        let kids = &node.children;
        let Some(receiver) = kids.first() else { return Typed::default() };
        let Some(member) = kids.get(2).and_then(|part| if part.kind == "pathExprSegment" { find(part, "identifier") } else { (part.kind == "identifier").then_some(part) }).map(name) else { return Typed::default() };
        let Some(base) = self.typed(receiver).ty.map(dereferenced) else { return Typed::default() };
        let is_call = kids.get(3).is_some_and(|t| t.kind == "'('");
        if is_call { self.method_call(&base, &member) } else { Typed::of(self.field(&base, &member)) }
    }

    fn field(&self, base: &TypeRef, field: &str) -> Option<TypeRef> {
        let id = self.index.item_of_key(&base.name)?;
        match &self.index.items[id].kind {
            Kind::Struct { fields, .. } => fields.iter().find(|f| f.name == field)?.ty.clone(),
            _ => None,
        }
    }

    fn method_call(&self, base: &TypeRef, member: &str) -> Typed {
        if let Some(id) = self.index.item_of_key(&base.name) {
            return match self.index.method(id, member) {
                Some(sig) => Typed { ty: sig.ret.clone(), call: Some(target(self.index, Some(base.clone()), member, sig)), notes: Vec::new() },
                None => Typed::default(),
            };
        }
        let known = method(base, member).or_else(|| (member == "clone" && (base.name == "String" || base.primitive)).then(|| base.clone()));
        Typed::of(known)
    }
}

/// The type a receiver's methods are looked up on: references and boxes looked through.
fn dereferenced(ty: TypeRef) -> TypeRef {
    let mut current = ty;
    while matches!(current.name.as_str(), "&" | "&mut" | "Box" | "Rc" | "Arc") {
        match current.arguments.first() {
            Some(inner) if inner.name != "_" => current = inner.clone(),
            _ => break,
        }
    }
    current
}

fn reference_to(parameter: &SyntaxNode, owner: TypeRef) -> TypeRef {
    let shorthand = child(parameter, "shorthandSelf").unwrap_or(parameter);
    if !shorthand.children.iter().any(|c| c.kind == "'&'") {
        return owner;
    }
    let mutable = shorthand.children.iter().any(|c| c.kind == "'mut'");
    with(if mutable { "&mut" } else { "&" }, vec![owner])
}

/// The name a pattern binds when it is only a name.
fn simple_binding(pattern: &SyntaxNode) -> Option<String> {
    let identifier = find(pattern, "identifierPattern")?;
    let only = text(pattern) == text(identifier) || text(pattern).trim_start_matches("mut") == text(identifier).trim_start_matches("mut");
    only.then(|| child(identifier, "identifier").map(name)).flatten()
}

fn find_path(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "pathExpression" => Some(node),
        "expression" if node.children.len() == 1 => find_path(&node.children[0]),
        _ => None,
    }
}

fn segments_of(path: &SyntaxNode) -> Option<Vec<String>> {
    let in_expression = find(path, "pathInExpression")?;
    children(in_expression, "pathExprSegment").map(|segment| Some(name(find(segment, "identifier")?))).collect()
}

fn literal(node: &SyntaxNode) -> Option<TypeRef> {
    let spelled = text(node);
    if spelled == "true" || spelled == "false" {
        return Some(plain("bool"));
    }
    if spelled.starts_with('"') {
        return Some(with("&", vec![plain("str")]));
    }
    if spelled.starts_with('\'') {
        return Some(plain("char"));
    }
    let digits: String = spelled.chars().filter(|c| *c != '_').collect();
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let suffix = ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64"].into_iter().find(|s| digits.ends_with(s) && !digits.starts_with("0x"));
    Some(plain(suffix.unwrap_or(if digits.contains('.') { "{float}" } else { "{integer}" })))
}

/// A call of `function` on the type or module `path`, which the project does not declare.
fn external_target(path: &[String], function: &str) -> CallTarget {
    CallTarget { declaring_type: Some(plain(&path.join("::"))), name: function.to_owned(), is_static: true, ..CallTarget::default() }
}

/// Whether a value of the type must be used: a `Result`, or a type the project marks `#[must_use]`.
fn must_use_type(index: &Index, ty: Option<&TypeRef>) -> bool {
    ty.is_some_and(|ty| ty.name == "Result" || index.item_of_key(&ty.name).is_some_and(|id| index.items[id].must_use))
}

fn target(index: &Index, declaring: Option<TypeRef>, function: &str, sig: &FnSig) -> CallTarget {
    let flags = [(sig.must_use || must_use_type(index, sig.ret.as_ref()), "must_use"), (sig.is_async, "async"), (sig.is_unsafe, "unsafe")];
    CallTarget {
        declaring_type: declaring,
        name: function.to_owned(),
        parameters: sig.params.iter().map(|p| p.clone().unwrap_or_else(|| plain("_"))).collect(),
        return_type: sig.ret.clone(),
        is_static: !sig.has_self,
        annotations: flags.iter().filter(|(on, _)| *on).map(|(_, label)| (*label).to_owned()).collect(),
        ..CallTarget::default()
    }
}
