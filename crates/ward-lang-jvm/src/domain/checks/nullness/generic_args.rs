//! The nullness of the type arguments of a type or expression, read from the annotations written
//! next to them: `List<@Nullable String>` is one nullable argument. An argument without an
//! annotation is non-null in a `@NullMarked` scope, which the callers require.
use super::model::{Method, Type};
use super::syntax::{self, Notes, first, first_descendant, scan};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPE_ARGUMENT: &str = "typeArgument";
const TYPE_TYPE: &str = "typeType";

/// The type arguments of each variable a method can see, by name.
pub(super) type Env = BTreeMap<String, Vec<bool>>;

/// The nullability of each type argument of `node`, or none without arguments.
pub(super) fn of(node: &SyntaxNode) -> Option<Vec<bool>> {
    let arguments = first_descendant(node, "typeArguments", &[TYPE_ARGUMENT])?;
    Some(
        arguments
            .children
            .iter()
            .filter(|argument| argument.kind == TYPE_ARGUMENT)
            .map(nullable)
            .collect(),
    )
}

fn nullable(argument: &SyntaxNode) -> bool {
    let mut notes = syntax::annotations(argument);
    if let Some(inner) = first(argument, TYPE_TYPE) {
        notes.extend(syntax::annotations(inner));
    }
    Notes::of(notes).nullable()
}

/// The type arguments of the written type of a declaration, when it has any.
pub(super) fn declared_of(declaration: &SyntaxNode) -> Option<Vec<bool>> {
    first(declaration, TYPE_TYPE).and_then(of)
}

/// The type arguments an expression has: those of `new T<...>()` or of a known name.
pub(super) fn of_value(expression: &SyntaxNode, env: &Env) -> Option<Vec<bool>> {
    let parts = &expression.children;
    if parts.len() == 2 && text(&parts[0]) == "new" {
        return first(&parts[1], "createdName").and_then(of);
    }
    env.get(&syntax::name(expression)).cloned()
}

/// The type arguments of the variables a method can see: fields, parameters and locals.
pub(super) fn env(ty: &Type<'_>, method: &Method<'_>) -> Env {
    let mut env = Env::new();
    for field in &ty.fields {
        if let Some(flags) = of(field.type_node) {
            env.insert(field.name.clone(), flags);
        }
    }
    for param in &method.params {
        declare(param.node, &param.name, &mut env);
    }
    for local in scan(method.body, &["localVariableDeclaration"]) {
        for id in visits(local, &|kind| kind == "variableDeclaratorId") {
            declare(local, &text(id.node), &mut env);
        }
    }
    env
}

fn declare(declaration: &SyntaxNode, name: &str, env: &mut Env) {
    env.remove(name);
    if let Some(flags) = declared_of(declaration) {
        env.insert(name.to_owned(), flags);
    }
}

/// Whether `actual` has a nullable argument where `declared` has none.
pub(super) fn widens(declared: &[bool], actual: &[bool]) -> bool {
    declared
        .iter()
        .zip(actual)
        .any(|(allowed, given)| *given && !*allowed)
}
