//! Calls: the method a call resolves to and the type it returns, for a call on a receiver of a
//! known type, a call through a type name, and a call of a method of the enclosing type.
//! Anything else, and every call that more than one method can answer, is unknown.

use super::{Ctx, Typer, WRAPPERS};
use crate::domain::syntax::{child, name_text, text};
use crate::domain::types::expr::TypeExpr;
use crate::domain::types::lookup::{Arg, Pick, Resolved};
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
        let found = self.resolve_call(node, ctx, depth.checked_sub(1)?)?;
        self.calls.borrow_mut().insert(key, found.clone());
        Some(found)
    }

    fn resolve_call(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Resolved> {
        let [callee, open, rest @ ..] = node.children.as_slice() else { return None };
        let callee = unwrapped(callee);
        if text(open) != "(" {
            return None;
        }
        let args = self.arguments(rest, ctx, depth)?;
        match callee.kind.as_str() {
            "simple_name" => self.unqualified(callee, &args, ctx),
            "primary_expression" => {
                let [receiver, dot, name] = callee.children.as_slice() else { return None };
                let receiver = unwrapped(receiver);
                if text(dot) != "." || name.kind != "identifier" {
                    return None;
                }
                self.member_call(receiver, &text(name), &args, ctx, depth)
            }
            _ => None,
        }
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

    fn member_call(&self, receiver: &SyntaxNode, name: &str, args: &[Arg], ctx: Ctx<'_>, depth: usize) -> Option<Resolved> {
        let index = self.index;
        let (start, value) = match self.receiver(receiver, ctx, depth)? {
            Receiver::Value(typed) => (typed, true),
            Receiver::Type(typed) => (typed, false),
        };
        let chain = index.chain(&start)?;
        let all = index.methods_named(&chain, name)?;
        let here: Vec<_> = all.into_iter().filter(|cand| cand.member.mods.contains("static") != value).collect();
        match index.pick(&here, args, None) {
            Pick::Found(found) => Some(*found),
            Pick::Unsure => None,
            Pick::Absent if value => {
                let scope = index.scope(&ctx.ty?.part.levels);
                let extensions = index.extension_methods(&scope, name)?;
                match index.pick(&extensions, args, Some(&start)) {
                    Pick::Found(found) => Some(*found),
                    _ => None,
                }
            }
            Pick::Absent => None,
        }
    }

    /// `name(arguments)`: a method of the enclosing type or of what it inherits.
    fn unqualified(&self, callee: &SyntaxNode, args: &[Arg], ctx: Ctx<'_>) -> Option<Resolved> {
        if child(callee, "type_argument_list").is_some() || self.has_static_using(ctx) {
            return None;
        }
        let name = name_text(callee);
        if ctx.member?.declared.contains_key(&name) {
            return None;
        }
        let index = self.index;
        let own = index.plain(ctx.ty?.key)?;
        let chain = index.chain(&own)?;
        let cands = index.methods_named(&chain, &name)?;
        match index.pick(&cands, args, None) {
            Pick::Found(found) => Some(*found),
            _ => None,
        }
    }

    fn has_static_using(&self, ctx: Ctx<'_>) -> bool {
        let usings = ctx.ty.into_iter().flat_map(|ty| ty.part.levels.iter().flat_map(|level| level.usings.iter()));
        usings.chain(self.index.global_usings()).any(|using| matches!(using, Using::Static(_)))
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
        if self.has_static_using(ctx) { NameKind::Unknown } else { NameKind::NotVariable }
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
