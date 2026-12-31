//! Whether an expression is a query that a provider translates to another language, such as a LINQ
//! query on a database. The library types are not in the tables, so this reads the type written
//! for the parameter, local, field, property or method the expression starts from.

use super::{Ctx, Typer, WRAPPERS, Written};
use crate::domain::syntax::{name_text, text};
use crate::domain::types::expr::{Head, TypeExpr};
use crate::domain::types::resolve::Index;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names of the types whose lambdas are read as expression trees.
const QUERY_TYPES: [&str; 4] = ["IQueryable", "IOrderedQueryable", "IIncludableQueryable", "DbSet"];

/// The operators that give a query when they are applied to one.
const OPERATORS: [&str; 26] = [
    "AsNoTracking", "AsSplitQuery", "AsTracking", "Cast", "Concat", "Distinct", "Except", "GroupBy", "IgnoreQueryFilters",
    "Include", "Intersect", "Join", "OfType", "OrderBy", "OrderByDescending", "Reverse", "Select", "SelectMany", "Skip",
    "Take", "TagWith", "ThenBy", "ThenByDescending", "ThenInclude", "Union", "Where",
];

impl Typer<'_> {
    pub(super) fn is_query(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> bool {
        // Every expression is asked, and a chain of calls asks for each of its parts again.
        if let Some(known) = self.queries.borrow().get(&node.span) {
            return *known;
        }
        let found = self.query_of(node, ctx, depth);
        self.queries.borrow_mut().insert(node.span, found);
        found
    }

    fn query_of(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> bool {
        // A wrapper does not count: it has one child, so the tree bounds the walk through them.
        if let [only] = node.children.as_slice()
            && (WRAPPERS.contains(&node.kind.as_str()) || node.kind == "local_variable_initializer")
        {
            return self.is_query(only, ctx, depth);
        }
        let Some(depth) = depth.checked_sub(1) else { return false };
        match (node.kind.as_str(), node.children.as_slice()) {
            ("simple_name", _) => self.named_query(&name_text(node), ctx, depth),
            ("primary_expression", [callee, open, ..]) if text(open) == "(" => self.call_query(callee, ctx, depth),
            ("primary_expression", [receiver, dot, member]) if text(dot) == "." => self.member_query(receiver, &text(member), ctx, depth),
            _ => false,
        }
    }

    /// `receiver.Name(…)` or `Name(…)`: a LINQ operator on a query, or a method that returns one.
    fn call_query(&self, callee: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> bool {
        let Some(depth) = depth.checked_sub(1) else { return false };
        match (callee.kind.as_str(), callee.children.as_slice()) {
            (kind, [only]) if WRAPPERS.contains(&kind) => self.call_query(only, ctx, depth),
            ("simple_name", _) => ctx.ty.is_some_and(|ty| self.index.declares_query(ty.key, &name_text(callee))),
            ("primary_expression", [receiver, dot, member, ..]) if text(dot) == "." => {
                let name = text(member);
                name == "AsQueryable"
                    || (OPERATORS.contains(&name.as_str()) && self.is_query(receiver, ctx, depth))
                    || self.member_query(receiver, &name, ctx, depth)
            }
            _ => false,
        }
    }

    /// Whether the type of `receiver` declares the member `name` with a query type.
    fn member_query(&self, receiver: &SyntaxNode, name: &str, ctx: Ctx<'_>, depth: usize) -> bool {
        // Typing the receiver is the costly part: only where some type has such a member at all.
        self.index.may_declare_query(name) && self.expression(receiver, ctx, depth).and_then(|owner| owner.decl).is_some_and(|key| self.index.declares_query(&key, name))
    }

    /// A parameter, a local or a member of the enclosing type.
    fn named_query(&self, name: &str, ctx: Ctx<'_>, depth: usize) -> bool {
        let Some(member) = ctx.member else { return ctx.ty.is_some_and(|ty| self.index.declares_query(ty.key, name)) };
        let mut params = member.params.iter().filter(|(n, _)| n == name).peekable();
        let mut locals = member.locals.iter().filter(|l| l.name == name).peekable();
        if params.peek().is_none() && locals.peek().is_none() {
            return !member.declared.contains_key(name) && ctx.ty.is_some_and(|ty| self.index.declares_query(ty.key, name));
        }
        params.all(|(_, written)| written.as_ref().is_some_and(names_query))
            && locals.all(|local| match (&local.written, local.init) {
                (Written::Type(written), _) => written.as_ref().is_some_and(names_query),
                (Written::Var, Some(init)) => self.is_query(init, ctx, depth),
                _ => false,
            })
    }
}

/// Whether the written type is a query type.
fn names_query(written: &TypeExpr) -> bool {
    let Head::Path(segments) = &written.head else { return false };
    written.arrays == 0 && segments.last().is_some_and(|segment| !segment.args.is_empty() && QUERY_TYPES.contains(&segment.name.as_str()))
}

impl Index {
    /// Whether some project type declares a member `name` with a query type.
    fn may_declare_query(&self, name: &str) -> bool {
        self.query_members.get_or_init(|| self.types.values().flat_map(|decl| &decl.parts).flat_map(|part| &part.members).filter(|member| member.ty.as_ref().is_some_and(names_query)).map(|member| member.name.clone()).collect()).contains(name)
    }

    /// Whether the project type `key`, or a project type it derives from, declares a field, a
    /// property or a method `name` whose written type is a query. A base from a library does not
    /// hide a member the type itself declares.
    pub fn declares_query(&self, key: &str, name: &str) -> bool {
        if !self.may_declare_query(name) {
            return false;
        }
        let inherited = self.plain(key).and_then(|typed| self.chain(&typed)).unwrap_or_default();
        std::iter::once(key).chain(inherited.iter().filter_map(|typed| typed.decl.as_deref())).any(|key| {
            self.types.get(key).is_some_and(|decl| {
                decl.parts.iter().flat_map(|part| &part.members).any(|member| member.name == name && member.ty.as_ref().is_some_and(names_query))
            })
        })
    }
}
