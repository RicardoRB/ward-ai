//! The type of the value an expression or a local holds, going by the static type of what was
//! written to it last.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::casts::known_conditions::{bare, earlier, if_parts, parts};
use crate::domain::checks::finder_checks::all_descendants;
use crate::domain::checks::type_compat::{EXPRESSION, only_component};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

/// Each primitive type and its box.
pub(super) const PRIMITIVES: [(&str, &str); 8] = [
    ("boolean", "java.lang.Boolean"),
    ("byte", "java.lang.Byte"),
    ("char", "java.lang.Character"),
    ("short", "java.lang.Short"),
    ("int", "java.lang.Integer"),
    ("long", "java.lang.Long"),
    ("float", "java.lang.Float"),
    ("double", "java.lang.Double"),
];

/// Whether both name one type, type arguments aside.
pub(super) fn same(one: &TypeRef, other: &TypeRef) -> bool {
    one.name == other.name && one.array_depth == other.array_depth && one.primitive == other.primitive
}

/// Whether the primitive `one` boxes to `other`, array dimensions aside.
pub(super) fn boxes_to(one: &TypeRef, other: &TypeRef) -> bool {
    one.primitive && PRIMITIVES.contains(&(one.name.as_str(), other.name.as_str()))
}

/// Whether a value of type `ty`, with these members, is always a `to`.
pub(super) fn is_a(ty: &TypeRef, members: Option<&TypeMembers>, to: &TypeRef) -> bool {
    same(ty, to)
        || (ty.array_depth == 0 && to.array_depth == 0)
        && (boxes_to(ty, to)
            || members.is_some_and(|m| m.ancestors.iter().any(|above| above.name == to.name)))
}

/// Whether the static type of `expression` is `to` or a subtype.
pub(super) fn holds(expression: &SyntaxNode, to: &TypeRef, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&expression.span)
        .is_some_and(|ty| is_a(ty, types.members_of(&expression.span), to))
}

/// The value `node` assigns to `name`, when it is such an assignment.
pub(super) fn assigned<'a>(node: &'a SyntaxNode, name: &str) -> Option<&'a SyntaxNode> {
    match parts(node).as_slice() {
        [target, operator, value] if node.kind == EXPRESSION => {
            (operator.kind == "'='" && text(target) == name).then_some(*value)
        }
        _ => None,
    }
}

/// Whether `node` holds an assignment to `name`.
pub(super) fn writes(node: &SyntaxNode, name: &str) -> bool {
    assigned(node, name).is_some() || all_descendants(node).into_iter().any(|each| assigned(each, name).is_some())
}

/// The initializer of a declarator of `name`.
fn initializer<'a>(node: &'a SyntaxNode, name: &str) -> Option<&'a SyntaxNode> {
    (node.kind == "variableDeclarator" && kid(node, "variableDeclaratorId").is_some_and(|id| text(id) == name))
        .then(|| kid(node, "variableInitializer").and_then(|value| kid(value, EXPRESSION)))
        .flatten()
}

/// The locals below `method` that hold their initializer for good, with it; a name that is declared
/// twice is left out.
pub(super) fn constants(method: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    let nodes = all_descendants(method);
    let named = |name: &str| nodes.iter().filter(|n| n.kind == "variableDeclaratorId" && text(n) == name).count();
    nodes
        .iter()
        .filter(|node| node.kind == "variableDeclarator")
        .filter_map(|node| {
            let name = kid(node, "variableDeclaratorId").map(text)?;
            let value = initializer(node, &name)?;
            Some((name, value))
        })
        .filter(|(name, _)| named(name) == 1 && !writes(method, name))
        .collect()
}

/// Whether the last write to the local `name` before the last node of `path` gave it a `to` on
/// every way there; `path` starts at the method, each node a child of the one before.
pub(super) fn last_written(path: &[&SyntaxNode], name: &str, to: &TypeRef, types: &UnitTypeFacts) -> bool {
    let local = path.first().is_some_and(|method| {
        all_descendants(method).into_iter().any(|node| node.kind == "variableDeclaratorId" && text(node) == name)
    });
    let written = Written { name, to, types };
    local && path.windows(2).rev().find_map(|pair| written.around(pair[0], pair[1])).unwrap_or(false)
}

/// The writes to one local; an answer is none where nothing is written, else whether the value is
/// always a `to`.
struct Written<'a> {
    name: &'a str,
    to: &'a TypeRef,
    types: &'a UnitTypeFacts,
}

impl Written<'_> {
    fn around(&self, parent: &SyntaxNode, child: &SyntaxNode) -> Option<bool> {
        if child.kind == "blockStatement" {
            return self.sequence(earlier(parent, child));
        }
        if let Some(element) = self.element(parent) {
            return Some(element && !writes(parent, self.name));
        }
        // A loop, a switch or a try: another way in may come past any of its writes.
        let straight = parent.kind == EXPRESSION || if_parts(parent).is_some() || parts(parent).len() == 1;
        let other_ways = matches!(parent.kind.as_str(), "statement" | "switchExpression");
        (other_ways && !straight && !ends_with(parent, child) && writes(parent, self.name)).then_some(false)
    }

    fn sequence<'a>(&self, statements: impl DoubleEndedIterator<Item = &'a SyntaxNode>) -> Option<bool> {
        let mut always = None;
        for statement in statements.rev() {
            match self.after(statement) {
                (Some(held), true) => return Some(held && always.unwrap_or(true)),
                (Some(held), false) => always = Some(held && always.unwrap_or(true)),
                (None, _) => {}
            }
        }
        always.map(|_| false)
    }

    /// What `block_statement` writes, and whether it does so on every way through it.
    fn after(&self, block_statement: &SyntaxNode) -> (Option<bool>, bool) {
        if let Some(local) = kid(block_statement, "localVariableDeclaration") {
            let value = all_descendants(local).into_iter().find_map(|node| initializer(node, self.name));
            return (value.map(|value| holds(value, self.to, self.types)), true);
        }
        kid(block_statement, "statement").map_or((None, true), |statement| self.through(statement))
    }

    fn through(&self, statement: &SyntaxNode) -> (Option<bool>, bool) {
        if !writes(statement, self.name) {
            return (None, true);
        }
        if let Some((_, branch, otherwise)) = if_parts(statement).filter(|parts| !writes(parts.0, self.name)) {
            let (one, one_always) = self.through(branch);
            let (two, two_always) = otherwise.map_or((None, true), |other| self.through(other));
            let held = one.unwrap_or(true) && two.unwrap_or(true);
            return (Some(held), one.is_some() && two.is_some() && one_always && two_always);
        }
        match parts(statement).first() {
            Some(block) if block.kind == "block" => {
                let inner = block.children.iter().filter(|each| each.kind == "blockStatement");
                (Some(self.sequence(inner).unwrap_or(false)), true)
            }
            Some(assignment) => {
                let held = assigned(assignment, self.name).is_some_and(|value| {
                    !writes(value, self.name) && holds(bare(value), self.to, self.types)
                });
                (Some(held), true)
            }
            None => (Some(false), true),
        }
    }

    /// Whether the elements of `for (name : elements)` are all a `to`; none for any other node.
    fn element(&self, statement: &SyntaxNode) -> Option<bool> {
        let control = kid(statement, "forControl").and_then(|control| kid(control, "enhancedForControl"))?;
        let elements = kid(control, EXPRESSION)?;
        kid(control, "variableDeclaratorId").filter(|id| text(id) == self.name)?;
        let component = only_component(elements, self.types);
        Some(component.is_some_and(|each| {
            each.ty.as_ref().is_some_and(|ty| is_a(ty, each.members.as_ref(), self.to))
        }))
    }
}

/// Whether `child` is the last part of an assignment statement, whose write comes after it.
fn ends_with(statement: &SyntaxNode, child: &SyntaxNode) -> bool {
    child.kind == EXPRESSION && parts(statement).first().is_some_and(|first| std::ptr::eq(*first, child))
}
