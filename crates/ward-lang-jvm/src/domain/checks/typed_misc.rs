//! Small typed checks: calls on arrays, ignored results, enum use, logging and cookies.
use ward_analysis_engine::domain::regex::Builtin;
use super::bindings::{Binding, plain_name, resolve, unwrapped};
use super::jnodes::name;
use super::finder_checks::{Hit, TypedFind, TypedHitFind, all_descendants, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    CallTarget, ConstantValue, FactKind, TypeKind, TypeRef, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const IDENTIFIER: &str = "identifier";
const STATEMENT: &str = "statement";
const SEMICOLON: &str = "';'";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn is_enum(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .shape_of(&node.span)
        .is_some_and(|shape| shape.kind == TypeKind::Enum)
}

fn called_name<'a>(node: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    types.call_target(&node.span).map(|call| call.name.as_str())
}

fn declaring_type<'a>(node: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    types
        .call_target(&node.span)
        .and_then(|call| call.declaring_type.as_ref())
        .map(|ty| ty.name.as_str())
}

fn created_name(creator: &SyntaxNode) -> String {
    all_descendants(creator)
        .into_iter()
        .find(|node| node.kind == IDENTIFIER)
        .map(text)
        .unwrap_or_default()
}

/// What `array-receiver-call` reads.
#[must_use]
pub fn array_receiver_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// Reports `array.method(...)` with `arguments` arguments.
pub fn array_receiver_call(method: String, arguments: usize) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| calls_on_array(call, &method, arguments, types))
            .map(|call| call.span)
            .collect()
    })
}

fn calls_on_array(
    call: &SyntaxNode,
    method: &str,
    arguments: usize,
    types: &UnitTypeFacts,
) -> bool {
    let (Some(first), Some(invoked)) = (
        call.children.first(),
        call.children.iter().find(|part| part.kind == METHOD_CALL),
    ) else {
        return false;
    };
    first.kind == EXPRESSION
        && invoked
            .children
            .iter()
            .any(|child| child.kind == IDENTIFIER && text(child) == method)
            && argument_count(invoked) == arguments
            && types
            .type_of(&first.span)
            .is_some_and(|ty| ty.array_depth > 0)
}

fn argument_count(invoked: &SyntaxNode) -> usize {
    descendants(invoked, "expressionList")
        .first()
        .map_or(0, |list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .count()
        })
}

/// What `check-result-set` reads.
#[must_use]
pub fn calls_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

/// Reports a statement that drops the result of `ResultSet.next()`.
pub fn check_result_set() -> TypedFind {
    Box::new(|root, types| {
        let mut spans = Vec::new();
        for visit in visits(root, &|kind| kind == STATEMENT) {
            let expression = visit.node.children.first().filter(|c| c.kind == EXPRESSION);
            let ends = visit.node.children.iter().any(|c| c.kind == SEMICOLON);
            spans.extend(
                expression
                    .filter(|call| ends && ignores_next(call, types))
                    .map(|call| call.span),
            );
        }
        spans
    })
}

fn ignores_next(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    called_name(call, types) == Some("next")
        && declaring_type(call, types) == Some("java.sql.ResultSet")
}

/// What `enum-comparison` reads.
#[must_use]
pub fn calls_and_shapes_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Shape])
}

/// Reports `equals` calls whose receiver or argument is an enum.
pub fn enum_comparison() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| called_name(call, types) == Some("equals") && compares_enum(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn compares_enum(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    call.children
        .iter()
        .find(|child| child.kind == EXPRESSION)
        .is_some_and(|receiver| is_enum(receiver, types))
        || crate::domain::checks::calls::call_match::call_arguments(call)
        .iter()
        .any(|node| is_enum(node, types))
}

/// What `use-enum-collections` reads.
#[must_use]
pub fn shapes_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, "typeType"], &[FactKind::Shape])
}

/// Reports a `HashMap` or `HashSet` created with an enum key.
pub fn use_enum_collections() -> TypedFind {
    Box::new(|root, types| {
        all_descendants(root)
            .into_iter()
            .filter(|creator| {
                creator.kind == "creator"
                    && matches!(created_name(creator).as_str(), "HashMap" | "HashSet")
                    && all_descendants(creator)
                        .into_iter()
                        .find(|node| node.kind == "typeType")
                        .is_some_and(|key| is_enum(key, types))
            })
            .map(|creator| creator.span)
            .collect()
    })
}

const LOGGERS: [&str; 3] = [
    "org.slf4j.Logger",
    "org.apache.logging.log4j.Logger",
    "java.util.logging.Logger",
];
const LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];

/// Reports a logger call whose arguments concatenate and that no `if` guards.
pub fn guard_log_statement() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let call = visit.node;
                called_name(call, types).is_some_and(|name| LEVELS.contains(&name))
                    && declaring_type(call, types).is_some_and(|ty| LOGGERS.contains(&ty))
                    && concatenates(call)
                    && !visit
                        .ancestors
                        .iter()
                        .any(|node| node.children.iter().any(|c| c.kind == "'if'"))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn concatenates(call: &SyntaxNode) -> bool {
    // shortcut: any lambda in the arguments counts as a lazy supplier
    all_descendants(call)
        .into_iter()
        .filter(|node| node.kind == "arguments")
        .map(text)
        .any(|args| args.contains('+') && !args.contains("->"))
}

/// What `unsecured-cookie` reads.
#[must_use]
pub fn cookie_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// Reports `response.addCookie(cookie)` where the cookie is created in the method and never
/// secured.
pub fn unsecured_cookie(responses: BTreeSet<String>) -> TypedFind {
    let add = pattern("^(?:\\w+\\.)*addCookie\\((\\w+)\\)$");
    Box::new(move |root, types| {
        let mut spans = Vec::new();
        for visit in visits(root, &|kind| {
            matches!(kind, "methodDeclaration" | "constructorDeclaration")
        }) {
            let nodes = all_descendants(visit.node);
            for call in nodes.iter().filter(|n| n.kind == EXPRESSION) {
                if unsecured(call, &nodes, types, &add, &responses) {
                    spans.push(call.span);
                }
            }
        }
        spans
    })
}

fn unsecured(
    call: &SyntaxNode,
    nodes: &[&SyntaxNode],
    types: &UnitTypeFacts,
    add: &Builtin,
    responses: &BTreeSet<String>,
) -> bool {
    let Some(captured) = add.whole_captures(&text(call)) else {
        return false;
    };
    let variable = captured.text(1).to_owned();
    types
        .call_target(&call.span)
        .is_some_and(|t| is_add_cookie(t, responses))
        && created(nodes, &variable)
        && !secured(nodes, &variable)
}

fn is_add_cookie(target: &CallTarget, responses: &BTreeSet<String>) -> bool {
    target.name == "addCookie"
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|ty| responses.contains(&ty.name))
}

fn created(nodes: &[&SyntaxNode], variable: &str) -> bool {
    let creation = pattern(&format!("^{}=new[\\w.]*Cookie\\(.*\\)$", quote(variable)));
    nodes
        .iter()
        .any(|node| creation.is_whole_match(&text(node)))
}

fn secured(nodes: &[&SyntaxNode], variable: &str) -> bool {
    let call = pattern(&format!("^{}\\.setSecure\\(.+\\)$", quote(variable)));
    nodes.iter().any(|node| call.is_whole_match(&text(node)))
}

fn quote(word: &str) -> String {
    word.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c.to_string()
            } else {
                format!("\\{c}")
            }
        })
        .collect()
}

const COMPARISON_OPERATORS: [&str; 6] = ["==", "!=", "<", ">", "<=", ">="];
const COMPARE_NAMES: [&str; 2] = ["compareTo", "compare"];
const MIN_OPERANDS: usize = 3;

fn is_compare_call(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&operand.span).is_some_and(|call| {
        COMPARE_NAMES.contains(&call.name.as_str())
            && call.return_type.as_ref().is_some_and(|ty| ty.name == "int")
    })
}

fn is_nonzero_literal(operand: &SyntaxNode, literal: &Builtin) -> bool {
    literal.is_whole_match(&text(operand))
}

/// Reports a comparison of a `compareTo` or `compare` result with an integer other than zero.
pub fn compare_to_zero() -> TypedFind {
    let literal = pattern("-?(?!0+L?$)\\d+L?");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| node.children.len() >= MIN_OPERANDS)
            .filter(|node| {
                let parts = &node.children;
                let (left, right) = (&parts[0], &parts[parts.len() - 1]);
                let operator: String = parts[1..parts.len() - 1].iter().map(text).collect();
                COMPARISON_OPERATORS.contains(&operator.as_str())
                    && (is_compare_call(left, types) && is_nonzero_literal(right, &literal)
                        || is_compare_call(right, types) && is_nonzero_literal(left, &literal))
            })
            .map(|node| node.span)
            .collect()
    })
}

/// What `compare-to-zero` reads.
#[must_use]
pub fn compare_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

const CREATOR: &str = "creator";
const STRING_TYPE: &str = "java.lang.String";

fn copies_a_string(creator: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let string = creator.children.iter().any(|part| {
        part.kind == "createdName" && matches!(text(part).as_str(), "String" | STRING_TYPE)
    });
    let arguments: Vec<&SyntaxNode> = creator
        .children
        .iter()
        .filter(|part| part.kind == "classCreatorRest")
        .flat_map(all_descendants)
        .find(|node| node.kind == "expressionList")
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default();
    string && arguments.len() == 1 && is_string(arguments[0], types)
}

fn is_string(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    text(argument).starts_with('"')
        || types
            .type_of(&argument.span)
            .is_some_and(|ty| ty.name == STRING_TYPE && ty.array_depth == 0)
}

/// Reports `new String(x)` where `x` is already a string; it starts at `new`.
pub fn string_instantiation() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == CREATOR)
            .into_iter()
            .filter(|visit| copies_a_string(visit.node, types))
            .map(|visit| visit.ancestors.last().map_or(visit.node.span, |up| up.span))
            .collect()
    })
}

/// What `string-instantiation` reads.
#[must_use]
pub fn string_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

const PRIMITIVES: [&str; 8] = [
    "boolean", "byte", "char", "short", "int", "long", "float", "double",
];

fn same_array(
    element: &str,
    depth: usize,
    expected: &ward_analysis_api::domain::types::TypeRef,
) -> bool {
    depth == expected.array_depth && (!PRIMITIVES.contains(&element) || element == expected.name)
}

fn varargs_array_creator<'a>(
    call: &'a SyntaxNode,
    types: &UnitTypeFacts,
    array: &Builtin,
) -> Option<&'a SyntaxNode> {
    let target = types.call_target(&call.span).filter(|t| t.is_varargs && !types.varargs_array_needed(&call.span))?;
    let arguments = crate::domain::checks::calls::call_match::call_arguments(call);
    if arguments.len() != target.parameters.len() {
        return None;
    }
    let (expected, before) = target.parameters.split_last()?;
    // `<T> f(T[] first, T... rest)`: the type of the array takes part in the choice of `T`.
    if !target.type_parameters.is_empty() && before.contains(expected) {
        return None;
    }
    let last = arguments.last()?;
    let found = array.captures(&text(last))?;
    same_array(found.text(1), found.text(2).len() / 2, expected)
        .then(|| last.children.iter().find(|child| child.kind == CREATOR))?
}

/// Reports an array with an initializer passed as the variadic argument, unless the call needs it:
/// without the array it would be ambiguous or reach another method, a lone `null` or array
/// element would be the whole array, or a type parameter could get another type.
pub fn unnecessary_varargs_array() -> TypedFind {
    let array = pattern("^new([^\\[(]+)((?:\\[\\])+)\\{");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| varargs_array_creator(visit.node, types, &array))
            .map(|creator| creator.span)
            .collect()
    })
}

/// What `unnecessary-varargs-array` reads.
#[must_use]
pub fn varargs_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

const MARKERS: [&str; 2] = ["OverridingMethodsMustInvokeSuper", "OverrideMustInvoke"];
const FOR_OVERRIDE: &str = "com.google.errorprone.annotations.ForOverride";
const METHOD_DECLARATION: &str = "methodDeclaration";

fn overrides_marked(method: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .at(&method.span)
        .more.overrides
        .iter()
        .flat_map(|target| target.annotations.iter())
        .any(|annotation| MARKERS.contains(&annotation.rsplit('.').next().unwrap_or(annotation)))
}

/// Reports an override of a method that must be invoked through `super` which does not call it.
pub fn must_invoke_super() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == METHOD_DECLARATION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|method| {
                overrides_marked(method, types)
                    && !text(method).contains(&format!("super.{}(", name(method)))
            })
            .map(|method| method.span)
            .collect()
    })
}

/// What `must-invoke-super` reads.
#[must_use]
pub fn super_need() -> FactNeed {
    FactNeed::of(&[METHOD_DECLARATION], &[FactKind::Overrides])
}

fn simple_type_name(qualified: &str) -> &str {
    qualified.rsplit(['.', '$']).next().unwrap_or(qualified)
}

/// Reports a call of a `@ForOverride` method from outside its declaring class.
pub fn for_override() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let written = text(visit.node);
                written.ends_with(')') && !written.starts_with("super.")
            })
            .filter_map(|visit| {
                let target = types.call_target(&visit.node.span)?;
                let declaring = simple_type_name(&target.declaring_type.as_ref()?.name);
                let inside = visit
                    .ancestors
                    .iter()
                    .any(|a| a.kind == "classDeclaration" && name(a) == declaring);
                (target.annotations.iter().any(|a| a == FOR_OVERRIDE) && !inside)
                    .then(|| Hit::with(visit.node.span, target.name.clone()))
            })
            .collect()
    })
}

const AUTO_CLOSEABLE: &str = "java.lang.AutoCloseable";

fn closeable(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(receiver) = call.children.first().filter(|part| part.kind == EXPRESSION) else {
        return false;
    };
    let own = types
        .type_of(&receiver.span)
        .is_some_and(|ty| ty.name == AUTO_CLOSEABLE);
    own || types
        .members_of(&receiver.span)
        .is_some_and(|members| members.ancestors.iter().any(|ty| ty.name == AUTO_CLOSEABLE))
}

/// Reports `x.close()` in a `finally` block where `x` is an `AutoCloseable` local variable or
/// parameter of the method.
pub fn close_in_finally() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| visit.ancestors.iter().any(|a| a.kind == "finallyBlock"))
            .filter(|visit| closes_own(visit) && closeable(visit.node, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// Whether the expression is `name.close()`, possibly through a cast, on a local variable or a
/// parameter.
fn closes_own(visit: &Visit<'_>) -> bool {
    let [receiver, dot, call] = visit.node.children.as_slice() else {
        return false;
    };
    let closes = call.kind == "methodCall"
        && matches!(call.children.as_slice(), [method, arguments]
            if text(method) == "close" && arguments.children.len() == 2);
    closes
        && text(dot) == "."
        && plain_name(unwrapped(receiver)).is_some_and(|name| {
            matches!(resolve(visit, &name), Some(Binding::Local { .. } | Binding::Parameter))
        })
}

/// What `close-in-finally` reads.
#[must_use]
pub fn close_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Members])
}

const BYTE_BITS: usize = 8;
const SUM_PARTS: usize = 3;
const TYPE_TYPE: &str = "typeType";

fn shifted_by_a_byte(operand: &SyntaxNode, shift: &Builtin) -> bool {
    shift.captures(&text(operand)).is_some_and(|found| {
        found
            .text(1)
            .parse::<usize>()
            .is_ok_and(|bits| bits >= BYTE_BITS)
    })
}

fn is_byte(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&operand.span)
        .is_some_and(|ty| ty.primitive && ty.name == "byte" && ty.array_depth == 0)
}

/// Reports `(x << 8) + b` where `b` is a byte, which sign-extends.
pub fn byte_add() -> TypedFind {
    let shift = pattern("<<(\\d+)\\)?$");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|sum| {
                let parts = &sum.children;
                parts.len() == SUM_PARTS
                    && text(&parts[1]) == "+"
                    && (shifted_by_a_byte(&parts[0], &shift) && is_byte(&parts[2], types)
                        || shifted_by_a_byte(&parts[2], &shift) && is_byte(&parts[0], types))
            })
            .map(|sum| sum.span)
            .collect()
    })
}

/// What `byte-add` reads.
#[must_use]
pub fn byte_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

fn same_static_type(operand: &SyntaxNode, target: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = if target.kind == TYPE_TYPE {
        Some(target)
    } else {
        all_descendants(target)
            .into_iter()
            .find(|node| node.kind == TYPE_TYPE)
    };
    let declared = written.and_then(|node| types.type_of(&node.span));
    let actual = types.type_of(&operand.span);
    matches!((declared, actual), (Some(d), Some(a)) if !a.primitive && a.name == d.name && a.array_depth == d.array_depth)
}

/// Reports `x instanceof T` where the static type of `x` is already `T`.
pub fn redundant_instanceof() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|test| {
                let parts = &test.children;
                (1..parts.len().saturating_sub(1))
                    .find(|&i| text(&parts[i]) == "instanceof")
                    .is_some_and(|i| same_static_type(&parts[0], &parts[i + 1], types))
            })
            .map(|test| test.span)
            .collect()
    })
}

/// What `redundant-instanceof` reads.
#[must_use]
pub fn instanceof_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, TYPE_TYPE], &[FactKind::Type])
}

fn constant_integer(argument: &SyntaxNode, types: &UnitTypeFacts) -> Option<i64> {
    match types.constant(&argument.span)? {
        ConstantValue::Long(n) => Some(*n),
        ConstantValue::Double(d) => Some(*d as i64),
        _ => None,
    }
}

fn substring_outside(length: i64, index: &[i64]) -> bool {
    match index {
        [from] => *from < 0 || *from > length,
        [from, to] => *from < 0 || *to > length || from > to,
        _ => false,
    }
}

fn range_violated(method: &str, length: i64, index: &[i64]) -> bool {
    match method {
        "charAt" | "codePointAt" => matches!(index, [at] if *at < 0 || *at >= length),
        "substring" => substring_outside(length, index),
        _ => false,
    }
}

fn string_out_of_range(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(receiver), Some(invoked)) = (
        call.children.first().filter(|part| part.kind == EXPRESSION),
        call.children.iter().find(|part| part.kind == METHOD_CALL),
    ) else {
        return false;
    };
    let Some(ConstantValue::Text(constant)) = types.constant(&receiver.span) else {
        return false;
    };
    let length = i64::try_from(constant.encode_utf16().count()).unwrap_or(i64::MAX);
    let method = invoked
        .children
        .iter()
        .find(|c| c.kind == IDENTIFIER)
        .map(text)
        .unwrap_or_default();
    let arguments: Vec<&SyntaxNode> = descendants(invoked, "expressionList")
        .first()
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default();
    let indexes: Option<Vec<i64>> = arguments
        .iter()
        .map(|a| constant_integer(a, types))
        .collect();
    indexes.is_some_and(|index| range_violated(&method, length, &index))
}

/// Reports `charAt`, `codePointAt` and `substring` of a constant string with an index outside it.
pub fn string_range() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| string_out_of_range(call, types))
            .map(|call| call.span)
            .collect()
    })
}

/// What `string-range` reads.
#[must_use]
pub fn string_range_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Constant])
}

const TIME_METHODS: [&str; 3] = ["ofEpochMilli", "ofEpochSecond", "setTime"];
const FLOATING: [&str; 4] = ["float", "double", "java.lang.Float", "java.lang.Double"];

fn only_argument(owner: &SyntaxNode) -> Option<&SyntaxNode> {
    let list = descendants(owner, "expressionList").into_iter().next()?;
    let arguments: Vec<&SyntaxNode> = list
        .children
        .iter()
        .filter(|c| c.kind == EXPRESSION)
        .collect();
    (arguments.len() == 1).then(|| arguments[0])
}

fn time_argument(time: &SyntaxNode) -> Option<&SyntaxNode> {
    if let Some(creator) = time.children.iter().find(|c| c.kind == CREATOR) {
        let date = all_descendants(creator).into_iter().any(|node| {
            let written = text(node);
            node.kind == "createdName" && written.ends_with("Date") && !written.ends_with("SqlDate")
        });
        return if date { only_argument(creator) } else { None };
    }
    time.children
        .iter()
        .filter(|c| c.kind == METHOD_CALL)
        .find(|c| {
            c.children
                .iter()
                .any(|id| id.kind == IDENTIFIER && TIME_METHODS.contains(&text(id).as_str()))
        })
        .and_then(only_argument)
}

fn int_product(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    argument.children.len() == SUM_PARTS
        && text(&argument.children[1]) == "*"
        && types
            .type_of(&argument.span)
            .is_some_and(|ty| ty.primitive && ty.name == "int")
}

/// Reports an absolute time built from an `int` product, which overflows before it widens.
pub fn time_from_int() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|time| time_argument(time).is_some_and(|argument| int_product(argument, types)))
            .map(|time| time.span)
            .collect()
    })
}

fn floating_operand(conditional: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(first) = conditional
        .children
        .first()
        .and_then(|condition| condition.children.first())
    else {
        return false;
    };
    types
        .type_of(&first.span)
        .is_some_and(|ty| ty.array_depth == 0 && FLOATING.contains(&ty.name.as_str()))
}

/// Reports `a < b ? -1 : a > b ? 1 : 0` in `compareTo` or `compare` over floating operands.
pub fn floating_compare_to() -> TypedFind {
    let idiom = pattern("^(.+)<(.+)\\?-1:\\1>\\2\\?1:0$|^(.+)>(.+)\\?1:\\3<\\4\\?-1:0$");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| idiom.is_whole_match(&text(visit.node)))
            .filter(|visit| {
                let method = visit
                    .ancestors
                    .iter()
                    .rfind(|a| a.kind == METHOD_DECLARATION);
                method.is_some_and(|m| COMPARE_NAMES.contains(&name(m).as_str()))
                    && floating_operand(visit.node, types)
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

const ARRAY_SUPERTYPES: [&str; 3] = [
    "java.lang.Object",
    "java.lang.Cloneable",
    "java.io.Serializable",
];

fn array_types_differ(left: &TypeRef, right: &TypeRef, arrays_vs_other: bool) -> bool {
    let (left_array, right_array) = (left.array_depth > 0, right.array_depth > 0);
    if arrays_vs_other {
        let other = if left_array { right } else { left };
        return left_array != right_array && !ARRAY_SUPERTYPES.contains(&other.name.as_str());
    }
    left_array
        && right_array
        && (left.primitive || right.primitive)
        && (left.array_depth != right.array_depth || left.name != right.name)
}

fn equals_mismatch(call: &SyntaxNode, types: &UnitTypeFacts, arrays_vs_other: bool) -> bool {
    let (Some(receiver), Some(invoked)) = (
        call.children.first().filter(|part| part.kind == EXPRESSION),
        call.children.iter().find(|part| part.kind == METHOD_CALL),
    ) else {
        return false;
    };
    let arguments: Vec<&SyntaxNode> = descendants(invoked, "expressionList")
        .first()
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default();
    let named_equals = invoked
        .children
        .iter()
        .any(|c| c.kind == IDENTIFIER && text(c) == "equals");
    if arguments.len() != 1 || !named_equals {
        return false;
    }
    matches!(
        (types.type_of(&receiver.span), types.type_of(&arguments[0].span)),
        (Some(l), Some(r)) if array_types_differ(l, r, arrays_vs_other)
    )
}

/// Reports `a.equals(b)` where no value can be both: `arrays_vs_other` selects an array against a
/// type no array has, otherwise two arrays of different primitive element types or depths.
pub fn array_equals(arrays_vs_other: bool) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| equals_mismatch(call, types, arrays_vs_other))
            .map(|call| call.span)
            .collect()
    })
}

const COMPILE_TIME_CONSTANT: &str = "com.google.errorprone.annotations.CompileTimeConstant";
const BOXES: [&str; 7] = [
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Character",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];
const CONDITIONAL_PARTS: usize = 5;

/// The types whose `of` builds an immutable collection, constant when its elements are.
const IMMUTABLE_FACTORIES: [&str; 6] = [
    "java.util.List",
    "java.util.Set",
    "java.util.Map",
    "com.google.common.collect.ImmutableList",
    "com.google.common.collect.ImmutableSet",
    "com.google.common.collect.ImmutableMap",
];

fn constant_collection(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let factory = types.call_target(&argument.span).is_some_and(|target| {
        target.name == "of"
            && target
                .declaring_type
                .as_ref()
                .is_some_and(|owner| IMMUTABLE_FACTORIES.contains(&owner.name.as_str()))
    });
    factory
        && crate::domain::checks::calls::call_match::call_arguments(argument)
            .into_iter()
            .all(|element| {
                types.constant(&element.span).is_some() || constant_collection(element, types)
            })
}

fn cannot_be_constant(argument: &SyntaxNode) -> bool {
    let non_constant = |node: &SyntaxNode| matches!(node.kind.as_str(), "methodCall" | "creator");
    non_constant(argument)
        || all_descendants(argument).into_iter().any(|node| {
            non_constant(node) || (node.kind == EXPRESSION && text(node).starts_with("new"))
        })
}

/// Reports an argument that cannot be constant for a `@CompileTimeConstant` parameter.
pub fn compile_time_constant() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == EXPRESSION) {
            let Some(target) = types.call_target(&visit.node.span) else {
                continue;
            };
            for (index, argument) in crate::domain::checks::calls::call_match::call_arguments(visit.node)
                .into_iter()
                .enumerate()
            {
                let required = target
                    .parameter_annotations
                    .get(index)
                    .is_some_and(|annotations| {
                        annotations.iter().any(|a| a == COMPILE_TIME_CONSTANT)
                    });
                if required
                    && cannot_be_constant(argument)
                    && !constant_collection(argument, types)
                {
                    found.push(argument.span);
                }
            }
        }
        found
    })
}

/// What `compile-time-constant` reads.
#[must_use]
pub fn constant_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Constant])
}

fn box_of<'a>(result: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    types
        .type_of(&result.span)
        .filter(|ty| ty.array_depth == 0 && !ty.primitive)
        .map(|ty| ty.name.as_str())
        .filter(|name| BOXES.contains(name))
}

/// Reports `c ? boxedA : boxedB` with boxed numbers of different types.
pub fn conditional_promotion() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| {
                let parts = &node.children;
                parts.len() == CONDITIONAL_PARTS
                    && text(&parts[1]) == "?"
                    && text(&parts[3]) == ":"
                    && {
                        let (then, otherwise) =
                            (box_of(&parts[2], types), box_of(&parts[4], types));
                        then.is_some() && otherwise.is_some() && then != otherwise
                    }
            })
            .map(|node| node.span)
            .collect()
    })
}

#[cfg(test)]
mod range_tests {
    use super::{range_violated, substring_outside};

    #[test]
    fn a_substring_range_must_lie_inside_the_string_and_be_ordered() {
        assert!(substring_outside(5, &[-1]) && substring_outside(5, &[6]) && !substring_outside(5, &[5]));
        assert!(substring_outside(5, &[-1, 2]) && substring_outside(5, &[0, 6]) && substring_outside(5, &[3, 2]));
        assert!(!substring_outside(5, &[1, 4]) && !substring_outside(5, &[]));
    }

    #[test]
    fn a_character_index_must_be_inside_the_string() {
        assert!(range_violated("charAt", 3, &[3]) && range_violated("codePointAt", 3, &[-1]));
        assert!(!range_violated("charAt", 3, &[2]) && !range_violated("charAt", 3, &[]));
        assert!(range_violated("substring", 3, &[4]) && !range_violated("trim", 3, &[9]));
    }
}
