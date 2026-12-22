//! Calls: the method a call resolves to and the type it returns, for a call on a receiver of a
//! known type, a call through a type name, and a call of a method of the enclosing type.
//! Anything else, and every call that more than one method can answer, is unknown.

use super::{Ctx, Typer, WRAPPERS};
use crate::domain::syntax::{child, name_text, text};
use crate::domain::types::expr::TypeExpr;
use crate::domain::types::lookup::{Arg, Cand, Pick, Resolved};
use crate::domain::types::model::{Library, Using};
use crate::domain::types::resolve::Typed;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};

pub(super) enum Receiver {
    Value(Typed),
    Type(Typed),
}

/// What a name used on its own is.
pub(super) enum NameKind {
    Variable,
    NotVariable,
    Unknown,
}

impl Typer<'_> {
    /// The call that `node`, a `primary_expression` that ends in an argument list, makes.
    pub(super) fn invocation(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Resolved> {
        let key = UnitTypeFacts::key(&node.span);
        if let Some(done) = self.calls.borrow().get(&key) {
            return Some(done.clone());
        }
        let Pick::Found(found) = self.resolve_call(node, ctx, depth.checked_sub(1)?)? else { return None };
        self.calls.borrow_mut().insert(key, (*found).clone());
        Some(*found)
    }

    /// What the call `node` gives: the type its method returns, the one type all its overloads
    /// return when none is picked, or `string` for a `ToString` that nothing else answers.
    pub(super) fn returned(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        match self.resolve_call(node, ctx, depth.checked_sub(1)?) {
            Some(Pick::Found(found)) => found.returns,
            Some(Pick::Unsure(common)) => common.or_else(|| self.to_string_of(node)).or_else(|| self.picked_element(node, ctx, depth)),
            _ => self.to_string_of(node).or_else(|| self.picked_element(node, ctx, depth)),
        }
    }

    /// Every `ToString` of a type gives a `string`, unless the type hides it, and then it resolves.
    fn to_string_of(&self, node: &SyntaxNode) -> Option<Typed> {
        let callee = unwrapped(node.children.first()?);
        let [_, dot, name] = callee.children.as_slice() else { return None };
        (text(dot) == "." && text(name) == "ToString").then(|| self.keyword("string")).flatten()
    }

    fn resolve_call(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Pick> {
        let [callee, open, rest @ ..] = node.children.as_slice() else { return None };
        if text(open) != "(" {
            return None;
        }
        let args = self.arguments(rest, ctx, depth)?;
        self.call_of_callee(unwrapped(callee), &args, ctx, depth)
    }

    fn call_of_callee(&self, callee: &SyntaxNode, args: &[Arg], ctx: Ctx<'_>, depth: usize) -> Option<Pick> {
        match callee.kind.as_str() {
            "simple_name" => self.unqualified(callee, args, ctx),
            "primary_expression" => {
                let (receiver, name) = dotted(callee)?;
                self.member_call(receiver, &name, args, ctx, depth)
            }
            _ => None,
        }
    }

    /// The type of the `out var` argument at `position` of the call `node`.
    pub(super) fn out_argument(&self, node: &SyntaxNode, position: usize, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [callee, _, list, _] = node.children.as_slice() else { return None };
        let arity = list.children.iter().filter(|c| c.kind == "argument").count();
        let callee = unwrapped(callee);
        let cands = match callee.kind.as_str() {
            "simple_name" => self.own_or_imported(&name_text(callee), ctx)?,
            "primary_expression" => {
                let (receiver, name) = dotted(callee)?;
                let (start, _) = self.started(receiver, ctx, depth)?;
                self.index.methods_named(&self.index.chain(&start)?, &name)?
            }
            _ => return None,
        };
        self.index.out_type(&cands, arity, position)
    }

    fn arguments(&self, rest: &[SyntaxNode], ctx: Ctx<'_>, depth: usize) -> Option<Vec<Arg>> {
        match rest {
            [close] if text(close) == ")" => Some(Vec::new()),
            [list, close] if list.kind == "argument_list" && text(close) == ")" => list
                .children
                .iter()
                .filter(|c| c.kind == "argument")
                .map(|argument| match argument.children.as_slice() {
                    [value] if value.kind == "argument_value" && value.children.len() == 1 => Some(self.argument(&value.children[0], ctx, depth)),
                    _ => None,
                })
                .collect(),
            _ => None,
        }
    }

    fn argument(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Arg {
        let mut inner = node;
        while WRAPPERS.contains(&inner.kind.as_str()) && inner.children.len() == 1 {
            inner = &inner.children[0];
        }
        match inner.kind.as_str() {
            "lambda_expression" => child(inner, "anonymous_function_signature").map_or(Arg::Unknown, |signature| Arg::Lambda(parameters(signature))),
            // An interpolated string converts to the types its handlers name as well.
            "interpolated_string_expression" => Arg::Unknown,
            kind => self.expression(node, ctx, depth).map_or(Arg::Unknown, |typed| constant_argument(kind, typed, self.constant(node, ctx).is_some())),
        }
    }
}

/// The methods and names a call can mean.
impl Typer<'_> {
    /// The type a member is read on, and whether it is a value rather than a type name.
    fn started(&self, receiver: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<(Typed, bool)> {
        Some(match self.receiver(receiver, ctx, depth)? {
            Receiver::Value(typed) => (typed, true),
            Receiver::Type(typed) => (typed, false),
        })
    }

    fn member_call(&self, receiver: &SyntaxNode, name: &str, args: &[Arg], ctx: Ctx<'_>, depth: usize) -> Option<Pick> {
        let index = self.index;
        let (start, value) = self.started(receiver, ctx, depth)?;
        let chain = index.chain(&start)?;
        let all = index.methods_named(&chain, name)?;
        let here: Vec<_> = all.into_iter().filter(|cand| cand.member.mods.contains("static") != value).collect();
        match index.pick(&here, args, None) {
            Pick::Absent if value => {
                let scope = index.scope(&ctx.ty?.part.levels);
                let extensions = index.extension_methods(&scope, name)?;
                Some(index.pick(&extensions, args, Some(&start)))
            }
            picked => Some(picked),
        }
    }

    /// `name(arguments)`: a method of the enclosing type or of what it inherits, else of a type
    /// that `using static` imports.
    fn unqualified(&self, callee: &SyntaxNode, args: &[Arg], ctx: Ctx<'_>) -> Option<Pick> {
        if child(callee, "type_argument_list").is_some() {
            return None;
        }
        let name = name_text(callee);
        if ctx.member?.declared.contains_key(&name) {
            return None;
        }
        Some(self.index.pick(&self.own_or_imported(&name, ctx)?, args, None))
    }

    fn own_or_imported(&self, name: &str, ctx: Ctx<'_>) -> Option<Vec<Cand<'_>>> {
        let index = self.index;
        let own = index.plain(ctx.ty?.key)?;
        let mut cands = index.methods_named(&index.chain(&own)?, name)?;
        if cands.is_empty() {
            for imported in self.static_imports(ctx)? {
                let found = index.methods_named(&index.chain(&imported)?, name)?;
                cands.extend(found.into_iter().filter(|cand| cand.member.mods.contains("static")));
            }
        }
        Some(cands)
    }

    /// The types `using static` imports into the code; none when one of them may have members
    /// that are not known.
    pub(super) fn static_imports(&self, ctx: Ctx<'_>) -> Option<Vec<Typed>> {
        let at = Self::at(ctx)?;
        let usings = ctx.ty?.part.levels.iter().flat_map(|level| level.usings.iter());
        usings
            .chain(self.index.global_usings())
            .filter_map(|using| if let Using::Static(path) = using { Some(path) } else { None })
            .map(|path| {
                let typed = self.index.resolve(&TypeExpr::from_text(path)?, &at)?;
                (!self.owner_is_opaque(typed.decl.as_deref()?)).then_some(typed)
            })
            .collect()
    }

    pub(super) fn receiver(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Receiver> {
        let node = unwrapped(node);
        let value = || self.expression(node, ctx, depth).filter(|typed| typed.decl.is_some()).map(Receiver::Value);
        let as_type = || {
            let typed = self.index.resolve(&TypeExpr::of(node)?, &Self::at(ctx)?)?;
            typed.decl.is_some().then_some(Receiver::Type(typed))
        };
        match node.kind.as_str() {
            "predefined_type" => as_type(),
            "simple_name" => match self.name_kind(&name_text(node), ctx) {
                NameKind::Variable => value(),
                NameKind::NotVariable => as_type(),
                NameKind::Unknown => None,
            },
            "primary_expression" if is_dotted(node) => match self.name_kind(&name_text(leftmost(node)), ctx) {
                NameKind::Variable => value(),
                NameKind::NotVariable => as_type().or_else(value),
                NameKind::Unknown => None,
            },
            _ => value(),
        }
    }

    /// Whether a member of the type `owner` or of what it inherits may exist that the project does not show.
    pub(super) fn owner_is_opaque(&self, owner: &str) -> bool {
        let index = self.index;
        index.is_open(owner) || index.ancestors(owner).iter().any(|a| index.decl(a).is_none_or(|d| d.library == Library::Partial)) || index.decl(owner).is_none_or(|d| d.kind == TypeKind::Delegate)
    }

    /// Whether a name used on its own is a variable, a field or something else: a type name.
    pub(super) fn name_kind(&self, name: &str, ctx: Ctx<'_>) -> NameKind {
        let (Some(ty), Some(member)) = (ctx.ty, ctx.member) else { return NameKind::Unknown };
        if member.declared.contains_key(name) || ty.part.primary.contains(&name.to_owned()) {
            return NameKind::Variable;
        }
        let index = self.index;
        for owner in ty.part.outer.iter().map(String::as_str).chain([ty.key]) {
            if index.variable(owner, name).is_some() {
                return NameKind::Variable;
            }
            if self.owner_is_opaque(owner) {
                return NameKind::Unknown;
            }
        }
        match self.static_imports(ctx) {
            Some(imports) if imports.iter().any(|imported| imported.decl.as_deref().is_some_and(|key| index.variable(key, name).is_some())) => NameKind::Variable,
            Some(_) => NameKind::NotVariable,
            None => NameKind::Unknown,
        }
    }
}

/// An argument of a known type. An expression made of literals and operators may be a constant,
/// which converts to the narrower integer types when it fits, so an `int` one is not held to `int`.
fn constant_argument(kind: &str, typed: Typed, constant: bool) -> Arg {
    let shaped = constant || matches!(kind, "literal" | "shift_expression" | "operator_expression" | "unary_expression" | "parenthesized_expression" | "conditional_expression" | "cast_expression");
    match typed.ty.name.as_str() {
        "System.Int32" if shaped && typed.ty.array_depth == 0 => Arg::Int,
        "System.Int64" if shaped => Arg::Unknown,
        _ => Arg::Known(typed),
    }
}

/// The node without the `primary_expression` that only wraps it.
fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] if node.kind == "primary_expression" => unwrapped(only),
        _ => node,
    }
}

/// How many parameters a lambda's signature declares.
fn parameters(signature: &SyntaxNode) -> usize {
    fn count(node: &SyntaxNode) -> usize {
        usize::from(node.kind.ends_with("anonymous_function_parameter")) + node.children.iter().map(count).sum::<usize>()
    }
    count(signature)
}

/// The receiver and the name of the callee `receiver.name`.
fn dotted(callee: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    let [receiver, dot, name] = callee.children.as_slice() else { return None };
    (text(dot) == "." && name.kind == "identifier").then(|| (unwrapped(receiver), text(name)))
}

fn is_dotted(node: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [_, dot, id] if text(dot) == "." && id.kind == "identifier")
}

/// The first name of `a.b.c`.
fn leftmost(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.first() {
        Some(first) if node.kind == "primary_expression" && node.children.len() > 1 => leftmost(first),
        _ => node,
    }
}
