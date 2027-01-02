//! Checks that judge a call by the target and argument types the resolver gives: a format string
//! that is computed, private proto accessors, `from` on an unrelated temporal type, a cast of
//! `toArray()`, mocks of `@DoNotMock` types, and `==` on a string parameter.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::equality::identity_shortcut::{only_when_null, shortcut_before_content};
use crate::domain::checks::finder_checks::{Hit, TypedFind, TypedHitFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const OBJECT: &str = "java.lang.Object";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn expressions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == EXPRESSION)
        .iter()
        .map(|visit| visit.node)
        .collect()
}

/// What `format-string-annotation` reads.
#[must_use]
pub fn format_string_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Constant])
}

/// A computed argument passed for a parameter annotated as a format string.
pub fn format_string_annotation() -> TypedFind {
    let literal = pattern("^\"(?:[^\"\\\\]|\\\\.)*+\"$");
    let computed = pattern("[+(]");
    Box::new(move |root, types| {
        let mut found = Vec::new();
        for call in expressions(root) {
            let Some(target) = types.call_target(&call.span) else {
                continue;
            };
            let arguments = call_arguments(call);
            for (argument, annotations) in arguments.iter().zip(&target.parameter_annotations) {
                let written = text(argument);
                if annotations.iter().any(|a| a == "com.google.errorprone.annotations.FormatString")
                    && !literal.is_whole_match(&written)
                    && computed.is_match(&written)
                    && types.constant(&argument.span).is_none()
                {
                    found.push(argument.span);
                }
            }
        }
        found
    })
}

/// What `private-security-contract-proto-access` reads.
#[must_use]
pub fn proto_access_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

const TYPES_PACKAGE: &str = "com.google.common.html.types";
const PROTOS: [&str; 6] = [
    "SafeHtmlProto",
    "SafeUrlProto",
    "TrustedResourceUrlProto",
    "SafeScriptProto",
    "SafeStyleProto",
    "SafeStyleSheetProto",
];

/// A call of a `PrivateDoNotAccessOrElse` instance method of a safe-html proto or its builder.
pub fn private_security_contract_proto_access() -> TypedFind {
    Box::new(|root, types| {
        let own_package = visits(root, &|kind| kind == "packageDeclaration")
            .iter()
            .any(|visit| text(visit.node).starts_with(&format!("package{TYPES_PACKAGE}")));
        if own_package {
            return Vec::new();
        }
        expressions(root)
            .into_iter()
            .filter(|call| text(call).ends_with(')'))
            .filter(|call| types.call_target(&call.span).is_some_and(private_proto_call))
            .map(|call| call.span)
            .collect()
    })
}

fn private_proto_call(target: &CallTarget) -> bool {
    !target.is_static
        && target.name.contains("PrivateDoNotAccessOrElse")
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|declaring| proto_or_builder(&declaring.name))
}

fn proto_or_builder(name: &str) -> bool {
    PROTOS.iter().any(|proto| {
        let full = format!("{TYPES_PACKAGE}.{proto}");
        name == full || name == format!("{full}.Builder") || name == format!("{full}$Builder")
    })
}

const TIME: &str = "java.time.";
const NO_ZONE: [&str; 5] = ["Instant", "LocalDate", "LocalTime", "LocalDateTime", "OffsetTime"];

/// The temporal types `from` of `target` cannot read.
fn failing(target: &str) -> Vec<&'static str> {
    match target {
        "Instant" => vec!["LocalDate", "LocalTime", "LocalDateTime", "OffsetTime"],
        "LocalDate" => vec!["Instant", "LocalTime", "OffsetTime"],
        "LocalTime" => vec!["Instant", "LocalDate"],
        "LocalDateTime" => vec!["Instant", "LocalDate", "LocalTime", "OffsetTime"],
        "OffsetTime" => vec!["Instant", "LocalDate", "LocalTime", "LocalDateTime"],
        "OffsetDateTime" | "ZonedDateTime" => NO_ZONE.to_vec(),
        _ => Vec::new(),
    }
}

/// What `from-temporal-accessor` reads.
#[must_use]
pub fn temporal_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// `X.from(y)` where `y` is a temporal type that carries no `X`; `{value}` is the type of `y`.
pub fn from_temporal_accessor() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| {
                let target = types.call_target(&call.span)?;
                let declaring = target.declaring_type.as_ref()?.name.strip_prefix(TIME)?;
                let arguments = call_arguments(call);
                let [argument] = arguments.as_slice() else {
                    return None;
                };
                let given = types.type_of(&argument.span)?;
                let short = given.name.strip_prefix(TIME)?;
                (target.name == "from"
                    && given.array_depth == 0
                    && failing(declaring).contains(&short))
                    .then(|| Hit::with(call.span, given.name.clone()))
            })
            .collect()
    })
}

/// What `to-array-cast` reads.
#[must_use]
pub fn to_array_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, "typeType"], &[FactKind::Call, FactKind::Type])
}

/// A cast to a typed array of the result of the no-argument `toArray()` of a collection.
pub fn to_array_cast() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|cast| casts_to_array(cast, types))
            .map(|cast| cast.span)
            .collect()
    })
}

fn casts_to_array(cast: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [open, ty, _, operand] = cast.children.as_slice() else {
        return false;
    };
    text(open) == "("
        && ty.kind == "typeType"
        && types
            .type_of(&ty.span)
            .is_some_and(|given| given.array_depth > 0 && given.name != OBJECT)
            && types.call_target(&operand.span).is_some_and(plain_to_array)
}

fn plain_to_array(call: &CallTarget) -> bool {
    call.name == "toArray"
        && call.parameters.is_empty()
        && call
            .declaring_type
            .as_ref()
            .is_some_and(|declaring| declaring.name.starts_with("java.util."))
            && call
            .return_type
            .as_ref()
            .is_some_and(|ty| ty.name == OBJECT && ty.array_depth == 1)
}

/// What `do-not-mock` reads.
#[must_use]
pub fn do_not_mock_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, "classBodyDeclaration"],
        &[FactKind::Call, FactKind::Members],
    )
}

/// A `mock`/`spy` of, or a `@Mock`/`@Spy` field of, a type annotated `@DoNotMock`.
pub fn do_not_mock() -> TypedFind {
    Box::new(|root, types| {
        let mut found: Vec<_> = expressions(root)
            .into_iter()
            .filter(|call| mocks_call(call, types))
            .map(|call| call.span)
            .collect();
        found.extend(
            visits(root, &|kind| kind == "classBodyDeclaration")
                .iter()
                .map(|visit| visit.node)
                .filter(|member| mocks_field(member, types))
                .map(|member| member.span),
        );
        found
    })
}

fn mocks_call(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let arguments = call_arguments(call);
    let Some(first) = arguments.first() else {
        return false;
    };
    text(first).ends_with(".class")
        && types.call_target(&call.span).is_some_and(|target| {
            matches!(target.name.as_str(), "mock" | "spy")
                && target
                    .declaring_type
                    .as_ref()
                    .is_some_and(|declaring| declaring.name == "org.mockito.Mockito")
        })
        && do_not_mock_type(first, types)
}

fn mocks_field(member: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = text(member);
    ["@Mock", "@Spy", "@org.mockito.Mock", "@org.mockito.Spy"]
        .iter()
        .any(|annotation| written.starts_with(annotation))
        && all_descendants(member)
        .iter()
        .any(|node| node.kind == "fieldDeclaration")
        && do_not_mock_type(member, types)
}

fn do_not_mock_type(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    all_descendants(node)
        .into_iter()
        .find(|child| child.kind == "typeType")
        .and_then(|ty| types.members_of(&ty.span))
        .is_some_and(|members| members.annotations.iter().any(|a| a.ends_with(".DoNotMock")))
}

/// What `parameter-string-comparison` reads.
#[must_use]
pub fn string_comparison_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Members, FactKind::Call, FactKind::Constant])
}

/// `==` or `!=` between two strings, one of which is a parameter of the enclosing method.
pub fn parameter_string_comparison() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter(|visit| {
                let [left, operator, right] = visit.node.children.as_slice() else {
                    return false;
                };
                matches!(operator.kind.as_str(), "'=='" | "'!='")
                    && is_string(left, types)
                    && is_string(right, types)
                    && [left, right].iter().any(|side| is_parameter(side, &visit.ancestors))
                    && !only_when_null(visit)
                    && !shortcut_before_content(visit, types)
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn is_string(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&operand.span)
        .is_some_and(|ty| ty.name == "java.lang.String" && ty.array_depth == 0)
}

fn is_parameter(operand: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let name = text(operand);
    name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        && ancestors
            .iter()
            .rev()
            .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration"))
            .is_some_and(|method| declares(method, &name))
}

fn declares(method: &SyntaxNode, name: &str) -> bool {
    method
        .children
        .iter()
        .filter(|child| child.kind == "formalParameters")
        .flat_map(|list| all_descendants(list))
        .any(|node| node.kind == "variableDeclaratorId" && text(node) == name)
}
