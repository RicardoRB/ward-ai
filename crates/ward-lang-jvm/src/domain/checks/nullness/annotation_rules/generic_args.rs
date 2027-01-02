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

/// What a type argument says about null.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Argument {
    /// A type, or an upper bound, without an annotation.
    NonNull,
    /// A type or a lower bound annotated nullable.
    Nullable,
    /// A nullable upper bound, as in `? extends @Nullable String`: its values may be null, but
    /// the bound is no type argument.
    NullableBound,
    /// `?` or `? super T`, which accepts a nullable argument as well.
    Open,
}

impl Argument {
    /// Whether a value of such a type may hold null.
    fn gives_null(self) -> bool {
        matches!(self, Self::Nullable | Self::NullableBound)
    }
}

/// The type arguments of each variable a method can see, by name.
pub(super) type Env = BTreeMap<String, Vec<Argument>>;

/// The nullability of each type argument of `node`, or none without arguments.
pub(super) fn of(node: &SyntaxNode) -> Option<Vec<Argument>> {
    let arguments = first_descendant(node, "typeArguments", &[TYPE_ARGUMENT])?;
    Some(
        arguments
            .children
            .iter()
            .filter(|argument| argument.kind == TYPE_ARGUMENT)
            .map(argument)
            .collect(),
    )
}

fn argument(node: &SyntaxNode) -> Argument {
    let mut notes = syntax::annotations(node);
    if let Some(inner) = first(node, TYPE_TYPE) {
        notes.extend(syntax::annotations(inner));
    }
    let has = |word: &str| node.children.iter().any(|child| text(child) == word);
    let upper = has("?") && has("extends");
    match (Notes::of(notes).nullable(), upper) {
        (true, true) => Argument::NullableBound,
        (true, false) => Argument::Nullable,
        (false, false) if has("?") => Argument::Open,
        (false, _) => Argument::NonNull,
    }
}

/// The type arguments of the written type of a declaration, when it has any.
pub(super) fn declared_of(declaration: &SyntaxNode) -> Option<Vec<Argument>> {
    first(declaration, TYPE_TYPE).and_then(of)
}

/// The type arguments an expression has: those of `new T<...>()` or of a known name.
pub(super) fn of_value(expression: &SyntaxNode, env: &Env) -> Option<Vec<Argument>> {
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
pub(super) fn widens(declared: &[Argument], actual: &[Argument]) -> bool {
    declared
        .iter()
        .zip(actual)
        .any(|(allowed, given)| given.gives_null() && *allowed == Argument::NonNull)
}
