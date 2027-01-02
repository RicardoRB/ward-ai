//! Checks on lifecycle methods and loggers of a class.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kid, members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{first_descendant, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// What `call-super` reads.
#[must_use]
pub fn call_super_need() -> FactNeed {
    FactNeed::of(&[CLASS], &[FactKind::Type, FactKind::Members])
}

fn is_lifecycle_class(
    class: &SyntaxNode,
    ancestors: &BTreeSet<String>,
    types: &UnitTypeFacts,
) -> bool {
    types
        .type_of(&class.span)
        .is_some_and(|ty| ancestors.contains(&ty.name))
        || types
        .members_of(&class.span)
        .is_some_and(|m| m.ancestors.iter().any(|ty| ancestors.contains(&ty.name)))
}

fn calls_super(method: &SyntaxNode, first: bool) -> bool {
    let statements: Vec<&SyntaxNode> = first_descendant(method, "block", &BTreeSet::new())
        .map(|block| {
            block
                .children
                .iter()
                .filter(|c| c.kind == "blockStatement")
                .collect()
        })
        .unwrap_or_default();
    let wanted = if first {
        statements.first()
    } else {
        statements.last()
    };
    wanted.is_some_and(|statement| {
        let written = text(statement);
        written.starts_with(&format!("super.{}(", name(method))) && written.ends_with(';')
    })
}

/// A lifecycle method of an Android-style class that does not call `super` first or last.
pub fn call_super(
    first: bool,
    methods: BTreeSet<String>,
    ancestors: BTreeSet<String>,
) -> TypedHitFind {
    Box::new(move |root, types| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .map(|v| v.node)
            .filter(|class| is_lifecycle_class(class, &ancestors, types))
            .flat_map(members_of)
            .map(|member| member.node)
            .filter(|d| {
                d.kind == members::METHOD && methods.contains(&name(d)) && !calls_super(d, first)
            })
            .map(|d| Hit::with(d.span, name(d)))
            .collect()
    })
}

/// Options of `proper-logger`.
pub struct LoggerNames {
    /// Qualified name of the logger type.
    pub class: String,
    /// Name of a static logger.
    pub static_name: String,
    /// Name of an instance logger.
    pub instance_name: String,
}

fn assigned_by_constructor(class: &SyntaxNode, logger: &str) -> bool {
    let assignment = pattern(&format!("^(?:this\\.)?\\Q{logger}\\E=(\\w+)$"));
    members_of(class)
        .into_iter()
        .map(|m| m.node)
        .filter(|d| d.kind == members::CONSTRUCTOR)
        .any(|constructor| {
            let parameters: Vec<String> = visits(constructor, &|k| k == "formalParameter")
                .into_iter()
                .flat_map(|v| field_names(v.node))
                .collect();
            visits(constructor, &|k| k == "expression")
                .into_iter()
                .any(|v| {
                    assignment
                        .whole_captures(&text(v.node))
                        .is_some_and(|found| parameters.iter().any(|p| p == found.text(1)))
                })
        })
}

fn improper(
    member: &crate::domain::checks::jnodes::Member<'_>,
    class: &SyntaxNode,
    names: &LoggerNames,
    literal: &Builtin,
) -> bool {
    let modifiers = holder_modifiers(member.holder);
    let has = |word: &str| modifiers.iter().any(|m| m == word);
    let is_static = has("static");
    let expected = if is_static {
        &names.static_name
    } else {
        &names.instance_name
    };
    let written = text(member.node);
    let class_name = name(class);
    let foreign = literal
        .captures_all(&written)
        .iter()
        .any(|found| found.text(1) != class_name);
    !has("private")
        || !has("final")
        || field_names(member.node).iter().any(|n| n != expected)
        || foreign
        || (!is_static && !written.contains('=') && !assigned_by_constructor(class, expected))
}

/// A logger field that is not private static final, wrongly named or made for another class.
pub fn proper_logger(names: LoggerNames) -> FindBoxed {
    let literal = pattern("(\\w+)\\.class");
    let simple = names
        .class
        .rsplit('.')
        .next()
        .unwrap_or(&names.class)
        .to_owned();
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .flat_map(|visit| {
                let class = visit.node;
                members_of(class)
                    .into_iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        kid(m.node, "typeType")
                            .map(text)
                            .is_some_and(|t| t == names.class || t == simple)
                    })
                    .filter(|m| improper(m, class, &names, &literal))
                    .map(|m| Hit::at(m.node.span))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

type Parameters = Vec<(String, String)>;

fn parameters_of(constructor: &SyntaxNode) -> Parameters {
    let Some(list) = kid(constructor, "formalParameters") else {
        return Vec::new();
    };
    let mut all: Vec<&SyntaxNode> = crate::domain::checks::jnodes::kids(list, "formalParameter");
    for rest in crate::domain::checks::jnodes::kids(list, "formalParameterList") {
        all.extend(crate::domain::checks::jnodes::kids(rest, "formalParameter"));
    }
    all.into_iter()
        .map(|parameter| {
            let written = |kind| kid(parameter, kind).map(text).unwrap_or_default();
            (written("variableDeclaratorId"), written("typeType"))
        })
        .collect()
}

fn chained_arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    kid(call, "arguments")
        .and_then(|list| kid(list, "expressionList"))
        .map(|list| crate::domain::checks::jnodes::kids(list, "expression"))
        .unwrap_or_default()
}

fn ignores(own: &Parameters, target: &Parameters, args: &[&SyntaxNode]) -> bool {
    target.iter().zip(args).any(|((name, ty), argument)| {
        own.iter()
            .find(|(n, _)| n == name)
            .is_some_and(|(_, own_type)| own_type == ty)
            && !crate::domain::checks::finder_checks::all_descendants(argument)
            .into_iter()
            .any(|n| n.kind == "identifier" && text(n) == *name)
    })
}

/// A `this(...)` call that does not pass on a parameter the called constructor also takes.
pub fn chaining_constructor() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let constructors: Vec<&SyntaxNode> = members_of(visit.node)
                .into_iter()
                .map(|m| m.node)
                .filter(|d| d.kind == members::CONSTRUCTOR)
                .collect();
            for caller in &constructors {
                let own = parameters_of(caller);
                let calls = crate::domain::checks::finder_checks::all_descendants(caller)
                    .into_iter()
                    .filter(|n| {
                        n.kind == "methodCall"
                            && n.children.first().is_some_and(|c| c.kind == "'this'")
                    });
                for call in calls {
                    let arguments = chained_arguments(call);
                    let mut fits = constructors
                        .iter()
                        .filter(|c| parameters_of(c).len() == arguments.len());
                    let target = fits.next().filter(|_| fits.next().is_none());
                    if target.is_some_and(|t| ignores(&own, &parameters_of(t), &arguments)) {
                        hits.push(Hit::at(call.span));
                    }
                }
            }
        }
        hits
    })
}
