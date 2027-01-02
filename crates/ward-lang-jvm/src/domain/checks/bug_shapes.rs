//! Java checks that the syntax tree decides on expressions: the order of a comparison, redundant
//! literals and casts, assertions that never run, `this` qualifiers and breaks that a switch rule
//! never needs, and the iteration of a collection that the loop changes.
use super::jnodes::{kid, kids};
use super::finder_checks::{FindBoxed, Hit, TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const PRIMARY: &str = "primary";
const LITERAL: &str = "literal";
const BLOCK_STATEMENT: &str = "blockStatement";
const VARIABLE_ID: &str = "variableDeclaratorId";
const METHOD_CALL: &str = "methodCall";
const EQUALITY: [&str; 2] = ["'=='", "'!='"];

fn has(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

fn literal_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    if expression.kind != EXPRESSION || expression.children.len() != 1 {
        return None;
    }
    kid(kid(expression, PRIMARY)?, LITERAL)
}

fn is_literal(expression: &SyntaxNode) -> bool {
    literal_of(expression).is_some()
}

/// A literal, or a number literal with a sign.
fn is_constant(expression: &SyntaxNode) -> bool {
    let signed = expression.children.len() == 2
        && matches!(expression.children[0].kind.as_str(), "'-'" | "'+'")
        && is_literal(&expression.children[1]);
    is_literal(expression) || signed
}

fn is_boolean_literal(expression: &SyntaxNode) -> bool {
    literal_of(expression).is_some_and(|l| leaves(l).iter().any(|t| t.kind == "BOOL_LITERAL"))
}

/// The two operands of an `==` or `!=` expression.
fn equality_operands(expression: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let [left, operator, right] = expression.children.as_slice() else {
        return None;
    };
    (EQUALITY.contains(&operator.kind.as_str()) && left.kind == EXPRESSION && right.kind == EXPRESSION)
        .then_some((left, right))
}

/// A comparison that puts a constant on the left and something else on the right.
pub fn yoda_condition() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| equality_operands(e).is_some_and(|(l, r)| is_constant(l) && !is_constant(r)))
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A comparison of an expression with `true` or `false`.
pub fn boolean_literal_comparison() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                equality_operands(e).is_some_and(|(l, r)| is_boolean_literal(l) != is_boolean_literal(r))
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// The type text and the operand of a cast to a primitive type.
fn primitive_cast(expression: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let [open, ty, close, operand] = expression.children.as_slice() else {
        return None;
    };
    (open.kind == "'('" && close.kind == "')'" && ty.kind == "typeType" && kid(ty, "primitiveType").is_some())
        .then(|| (text(ty), operand))
}

fn unsigned_literal(operand: &SyntaxNode) -> Option<&SyntaxNode> {
    match operand.children.as_slice() {
        [sign, inner] if sign.kind == "'-'" => literal_of(inner),
        _ => literal_of(operand),
    }
}

/// A cast of a negative number literal to `char`.
pub fn negative_char_literal() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                primitive_cast(e).is_some_and(|(ty, operand)| {
                    ty == "char" && has(operand, "'-'") && unsigned_literal(operand).is_some()
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A cast of an `int` literal to `long`.
pub fn int_literal_cast() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                primitive_cast(e).is_some_and(|(ty, operand)| {
                    ty == "long"
                        && unsigned_literal(operand).is_some_and(|literal| {
                            kid(literal, "integerLiteral").is_some_and(|n| !text(n).ends_with(['l', 'L']))
                        })
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// An `assert` whose condition is the literal `false`.
pub fn assert_false() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|s| has(s, "'assert'") && s.children.get(1).is_some_and(|c| is_literal(c) && text(c) == "false"))
            .map(|s| Hit::at(s.span))
            .collect()
    })
}

fn declared_ids(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    if declaration.kind == "formalParameter" {
        return kid(declaration, VARIABLE_ID).into_iter().collect();
    }
    kid(declaration, "variableDeclarators")
        .map(|list| kids(list, "variableDeclarator").into_iter().filter_map(|d| kid(d, VARIABLE_ID)).collect())
        .unwrap_or_default()
}

/// An array declared with dimensions both on its type and after its name, as in `int[] a[]`.
pub fn mixed_array_dimensions() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "fieldDeclaration" | "localVariableDeclaration" | "formalParameter"))
            .into_iter()
            .map(|v| v.node)
            .filter(|d| kid(d, "typeType").is_some_and(|t| has(t, "'['")))
            .flat_map(declared_ids)
            .filter(|id| has(id, "'['"))
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

const CONTEXTUAL_KEYWORDS: [&str; 16] = [
    "exports", "module", "non-sealed", "open", "opens", "permits", "provides", "record", "requires", "sealed", "to",
    "transitive", "uses", "var", "with", "yield",
];

/// A type named like a contextual keyword, or a method named `yield`.
pub fn named_like_contextual_keyword() -> FindBoxed {
    Box::new(|root, _| {
        let kinds = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "methodDeclaration"];
        visits(root, &|k| kinds.contains(&k))
            .into_iter()
            .filter_map(|v| {
                let name = kid(v.node, "identifier")?;
                let word = text(name);
                let flagged = if v.node.kind == "methodDeclaration" {
                    word == "yield"
                } else {
                    CONTEXTUAL_KEYWORDS.contains(&word.as_str())
                };
                flagged.then(|| Hit::with(name.span, word))
            })
            .collect()
    })
}

/// A type named by one capital letter and an optional digit, as a type parameter is.
pub fn class_named_like_type_parameter() -> FindBoxed {
    Box::new(|root, _| {
        let kinds = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration"];
        visits(root, &|k| kinds.contains(&k))
            .into_iter()
            .filter_map(|v| kid(v.node, "identifier"))
            .filter(|name| {
                let word = text(name);
                let mut chars = word.chars();
                chars.next().is_some_and(|c| c.is_ascii_uppercase())
                    && chars.as_str().chars().all(|c| c.is_ascii_digit())
                    && chars.as_str().len() <= 1
            })
            .map(|name| Hit::with(name.span, text(name)))
            .collect()
    })
}

fn well_named_type_parameter(word: &str) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    let rest = chars.as_str();
    if !first.is_ascii_uppercase() {
        return false;
    }
    if rest.is_empty() || (rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit())) {
        return true;
    }
    rest.ends_with('T') && rest.len() > 1 && word.chars().all(char::is_alphanumeric) && word.chars().any(char::is_lowercase)
}

/// A type parameter named neither `T`, `T2` nor in the form `RequestT`.
pub fn type_parameter_naming() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "typeParameter")
            .into_iter()
            .filter_map(|v| kid(v.node, "identifier"))
            .filter(|name| !well_named_type_parameter(&text(name)))
            .map(|name| Hit::with(name.span, text(name)))
            .collect()
    })
}

fn simple_type_name(ty: &SyntaxNode) -> Option<String> {
    if has(ty, "'['") || kid(ty, "primitiveType").is_some() {
        return None;
    }
    let spelled = text(ty);
    let bare = spelled.split('<').next().unwrap_or_default();
    bare.rsplit('.').next().map(str::to_owned)
}

/// A variable named exactly like its type, as in `Foo Foo`.
pub fn variable_name_same_as_type() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "fieldDeclaration" | "localVariableDeclaration" | "formalParameter"))
            .into_iter()
            .map(|v| v.node)
            .flat_map(|d| {
                let ty = kid(d, "typeType").and_then(simple_type_name);
                declared_ids(d)
                    .into_iter()
                    .filter(move |id| ty.as_deref().is_some_and(|t| kid(id, "identifier").is_some_and(|n| text(n) == t)))
            })
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

fn type_parameter_names(declaration: &SyntaxNode) -> Vec<String> {
    kid(declaration, "typeParameters")
        .map(|list| kids(list, "typeParameter").into_iter().filter_map(|p| kid(p, "identifier")).map(text).collect())
        .unwrap_or_default()
}

fn holds_static(holder: &SyntaxNode) -> bool {
    holder.children.iter().any(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier") && text(c) == "static")
}

/// A type parameter of an instance method named like a type parameter of an enclosing class.
pub fn type_parameter_shadowing() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "typeParameter")
            .into_iter()
            .filter_map(|v| {
                let [.., holder, _member, generic, list] = v.ancestors.as_slice() else {
                    return None;
                };
                let method = matches!(generic.kind.as_str(), "genericMethodDeclaration" | "genericConstructorDeclaration");
                if !method || list.kind != "typeParameters" || holds_static(holder) {
                    return None;
                }
                let name = kid(v.node, "identifier")?;
                let shadows = v.ancestors.iter().any(|a| {
                    matches!(a.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "recordDeclaration")
                        && type_parameter_names(a).contains(&text(name))
                });
                shadows.then(|| Hit::with(name.span, text(name)))
            })
            .collect()
    })
}

/// A source file that declares a type and no package.
pub fn default_package() -> FindBoxed {
    Box::new(|root, _| {
        if root.kind != "compilationunit" || has(root, "packageDeclaration") {
            return Vec::new();
        }
        kid(root, "typeDeclaration").map(|t| Hit::at(t.span)).into_iter().collect()
    })
}

/// A `break` that ends the block of an arrow rule of a switch.
pub fn unnecessary_break_in_switch() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "switchLabeledRule")
            .into_iter()
            .filter_map(|v| {
                let block = kid(kid(v.node, "switchRuleOutcome")?, "block")?;
                let last = kids(block, BLOCK_STATEMENT).last().copied()?;
                let statement = kid(last, STATEMENT)?;
                (statement.children.len() == 2 && has(statement, "'break'")).then(|| Hit::at(statement.span))
            })
            .collect()
    })
}

const SD_CARD_ROOTS: [&str; 4] = ["/sdcard", "/mnt/sdcard", "/mnt/external_sd", "/mnt/media_rw"];

/// A string literal that is a fixed path on the external storage of an Android device.
pub fn hard_coded_sd_card_path() -> FindBoxed {
    Box::new(|root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|n| n.kind == "STRING_LITERAL")
            .filter(|n| {
                let value = leaf_text(n).trim_matches('"');
                SD_CARD_ROOTS.iter().any(|r| value == *r || value.strip_prefix(r).is_some_and(|rest| rest.starts_with('/')))
            })
            .map(|n| Hit::at(n.span))
            .collect()
    })
}

/// `Math.abs` of a value that can be `Integer.MIN_VALUE` or `Long.MIN_VALUE`, such as a random
/// number or a comparison result.
pub fn math_absolute_negative() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| absolute_of_unbounded(e))
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

fn called(expression: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode, String)> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    if dot.kind != "'.'" || call.kind != METHOD_CALL {
        return None;
    }
    Some((receiver, call, text(kid(call, "identifier")?)))
}

fn argument_count(call: &SyntaxNode) -> usize {
    kid(call, "arguments")
        .and_then(|a| kid(a, "expressionList"))
        .map_or(0, |list| kids(list, EXPRESSION).len())
}

fn absolute_of_unbounded(expression: &SyntaxNode) -> bool {
    let Some((receiver, call, name)) = called(expression) else {
        return false;
    };
    if name != "abs" || !matches!(text(receiver).as_str(), "Math" | "java.lang.Math" | "StrictMath") {
        return false;
    }
    let Some(list) = kid(call, "arguments").and_then(|a| kid(a, "expressionList")) else {
        return false;
    };
    let [only] = list.children.as_slice() else {
        return false;
    };
    called(only).is_some_and(|(_, inner, method)| {
        matches!((method.as_str(), argument_count(inner)), ("nextInt" | "nextLong", 0) | ("compareTo", 1) | ("compare", 2))
    })
}

/// The fields and methods a class body declares, by name.
fn declared_members(body: &SyntaxNode) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut fields, mut methods) = (BTreeSet::new(), BTreeSet::new());
    for member in kids(body, "classBodyDeclaration").into_iter().filter_map(|h| kid(h, "memberDeclaration")) {
        for declaration in &member.children {
            match declaration.kind.as_str() {
                "fieldDeclaration" => fields.extend(declared_ids(declaration).into_iter().map(text)),
                "methodDeclaration" => methods.extend(kid(declaration, "identifier").map(text)),
                "genericMethodDeclaration" => {
                    let inner = kid(declaration, "methodDeclaration");
                    methods.extend(inner.and_then(|m| kid(m, "identifier")).map(text));
                }
                _ => {}
            }
        }
    }
    (fields, methods)
}

fn is_this(expression: &SyntaxNode) -> bool {
    expression.kind == EXPRESSION && text(expression) == "this"
}

/// The nodes of a member that belong to its own class: nested class bodies are left out.
fn own_nodes<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind == "classBody" {
            continue;
        }
        out.push(child);
        own_nodes(child, out);
    }
}

/// What `redundant-this` reports: the qualifier of methods too, and whether a redundant `this` that
/// sits next to a required one is allowed.
#[derive(Debug, Clone, Copy)]
pub struct RedundantThisOptions {
    /// Whether `this.method()` is reported besides `this.field`.
    pub check_methods: bool,
    /// Whether a redundant `this.` in the same statement as, or next to, a required one is allowed.
    pub allow_adjacent_to_required_this: bool,
}

/// A `this.name` field access, with whether a local name hides the field.
fn this_field<'a>(node: &'a SyntaxNode, fields: &BTreeSet<String>, locals: &BTreeSet<String>) -> Option<(&'a SyntaxNode, bool)> {
    match node.children.as_slice() {
        [receiver, dot, member_name] if node.kind == EXPRESSION && is_this(receiver) && dot.kind == "'.'" => {
            let name = text(member_name);
            (member_name.kind == "identifier" && fields.contains(&name)).then(|| (node, locals.contains(&name)))
        }
        _ => None,
    }
}

/// A statement of a block, the index of its block, whether it holds a required `this.field`, and its place.
type StatementFacts<'a> = (&'a SyntaxNode, usize, bool, usize);

fn required_statements<'a>(
    nodes: &[&'a SyntaxNode],
    fields: &BTreeSet<String>,
    locals: &BTreeSet<String>,
) -> Vec<StatementFacts<'a>> {
    let mut statements = Vec::new();
    for (block_index, block) in nodes.iter().filter(|n| n.kind == "block").enumerate() {
        for statement in kids(block, BLOCK_STATEMENT) {
            let required = all_descendants(statement)
                .into_iter()
                .any(|n| this_field(n, fields, locals).is_some_and(|(_, hidden)| hidden));
            statements.push((statement, block_index, required, statements.len()));
        }
    }
    statements
}

/// Whether the statement that holds `node`, or the one before or after it, holds a required `this`.
fn next_to_required(node: &SyntaxNode, statements: &[StatementFacts<'_>]) -> bool {
    let holding = statements
        .iter()
        .filter(|(s, ..)| s.span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= s.span.end_offset())
        .min_by_key(|(s, ..)| s.span.end_offset() - s.span.start_offset());
    holding.is_some_and(|(_, block, _, at)| {
        let near = |i: usize| statements.get(i).is_some_and(|(_, b, required, _)| b == block && *required);
        near(*at) || (*at > 0 && near(*at - 1)) || near(*at + 1)
    })
}

fn redundant_in_member<'a>(
    member: &'a SyntaxNode,
    fields: &BTreeSet<String>,
    methods: &BTreeSet<String>,
    options: RedundantThisOptions,
) -> Vec<&'a SyntaxNode> {
    let mut nodes = Vec::new();
    own_nodes(member, &mut nodes);
    let locals: BTreeSet<String> = nodes
        .iter()
        .flat_map(|n| match n.kind.as_str() {
            VARIABLE_ID | "catchClause" => kid(n, "identifier").into_iter().collect(),
            "lambdaParameters" | "pattern" => all_descendants(n).into_iter().filter(|d| d.kind == "identifier").collect(),
            _ => Vec::new(),
        })
        .map(text)
        .collect();
    let statements = required_statements(&nodes, fields, &locals);
    nodes
        .into_iter()
        .filter(|n| n.kind == EXPRESSION)
        .filter(|n| match this_field(n, fields, &locals) {
            Some((_, hidden)) => !hidden && !(options.allow_adjacent_to_required_this && next_to_required(n, &statements)),
            None => options.check_methods && this_method(n, methods),
        })
        .collect()
}

fn this_method(node: &SyntaxNode, methods: &BTreeSet<String>) -> bool {
    matches!(node.children.as_slice(), [receiver, dot, call]
        if is_this(receiver) && dot.kind == "'.'" && call.kind == METHOD_CALL
        && kid(call, "identifier").is_some_and(|i| methods.contains(&text(i))))
}

/// A `this.` qualifier on a field, or on a method when asked, of the class that no local name hides.
pub fn redundant_this(options: RedundantThisOptions) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == "classBody").into_iter().map(|v| v.node) {
            let (fields, methods) = declared_members(body);
            for holder in kids(body, "classBodyDeclaration") {
                let own = holder.children.iter().filter(|c| c.kind == "memberDeclaration" || c.kind == "block");
                for member in own {
                    let nested = kid(member, "classDeclaration").is_some();
                    if !nested {
                        hits.extend(
                            redundant_in_member(member, &fields, &methods, options).into_iter().map(|e| Hit::at(e.span)),
                        );
                    }
                }
            }
        }
        hits
    })
}

const COLLECTIONS: [&str; 12] = [
    "java.util.Collection", "java.util.List", "java.util.ArrayList", "java.util.LinkedList", "java.util.Set",
    "java.util.HashSet", "java.util.LinkedHashSet", "java.util.TreeSet", "java.util.SortedSet", "java.util.Queue",
    "java.util.Deque", "java.util.ArrayDeque",
];
const CHANGING_CALLS: [&str; 6] = ["add", "addAll", "remove", "removeAll", "removeIf", "clear"];
const LEAVING: [&str; 3] = ["'break'", "'return'", "'throw'"];

/// What the check reads from the facts: the type of the collection a loop walks.
#[must_use]
pub fn modification_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

fn expression_statement(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match statement.children.as_slice() {
        [call, end] if call.kind == EXPRESSION && end.kind == "';'" => Some(call),
        _ => None,
    }
}

/// The spans of the statements that are followed by a `break`, `return` or `throw` in their block.
fn before_leaving(body: &SyntaxNode) -> Vec<Span> {
    let mut spans = Vec::new();
    for block in all_descendants(body).into_iter().chain([body]).filter(|n| n.kind == "block") {
        for pair in kids(block, BLOCK_STATEMENT).windows(2) {
            let next_leaves = kid(pair[1], STATEMENT).is_some_and(|s| LEAVING.iter().any(|k| has(s, k)));
            if let (true, Some(statement)) = (next_leaves, kid(pair[0], STATEMENT)) {
                spans.push(statement.span);
            }
        }
    }
    spans
}

fn changes_collection(statement: &SyntaxNode, iterated: &str) -> bool {
    expression_statement(statement)
        .and_then(called)
        .is_some_and(|(receiver, _, name)| text(receiver) == iterated && CHANGING_CALLS.contains(&name.as_str()))
}

/// Whether every value the file gives the iterated name is a `java.util.concurrent` collection,
/// whose iterators allow changes. A local or parameter of the method hides a field of its name.
fn holds_concurrent(
    root: &SyntaxNode,
    ancestors: &[&SyntaxNode],
    iterated: &SyntaxNode,
    types: &UnitTypeFacts,
) -> bool {
    let written = text(iterated);
    let name = written.strip_prefix("this.").unwrap_or(&written);
    let method = ancestors.iter().rev().find(|a| {
        matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration")
    });
    let local = method.filter(|method| {
        name == written
            && all_descendants(method)
                .into_iter()
                .any(|n| n.kind == "variableDeclaratorId" && text(n) == name)
    });
    let scope = local.copied().unwrap_or(root);
    let targets = [name.to_owned(), format!("this.{name}")];
    let values: Vec<&SyntaxNode> = all_descendants(scope)
        .into_iter()
        .filter_map(|n| match n.children.as_slice() {
            [id, .., init] if n.kind == "variableDeclarator" && text(id) == name => {
                init.children.first()
            }
            [target, operator, value]
                if n.kind == EXPRESSION
                && text(operator) == "="
                && targets.contains(&text(target)) =>
            {
                Some(value)
            }
            _ => None,
        })
        .collect();
    !values.is_empty()
        && values.iter().all(|value| {
            types
                .type_of(&value.span)
                .is_some_and(|t| t.name.starts_with("java.util.concurrent."))
        })
}

/// A loop over a collection whose body adds to or removes from that same collection.
pub fn modify_collection_in_loop() -> TypedFind {
    Box::new(|root, types| {
        let mut spans = Vec::new();
        for control in visits(root, &|k| k == "enhancedForControl") {
            let [.., looped, _] = control.ancestors.as_slice() else {
                continue;
            };
            let (Some(iterated), Some(statement)) =
                (kids(control.node, EXPRESSION).last().copied(), looped.children.last())
            else {
                continue;
            };
            let name = text(iterated);
            let leaving = before_leaving(statement);
            let changes: Vec<&SyntaxNode> = all_descendants(statement)
                .into_iter()
                .chain([statement])
                .filter(|n| n.kind == STATEMENT && !leaving.contains(&n.span) && changes_collection(n, &name))
                .collect();
            if !changes.is_empty()
                && !holds_concurrent(root, control.ancestors.as_slice(), iterated, types)
                && types.type_of(&iterated.span).is_some_and(|t| COLLECTIONS.contains(&t.name.as_str()))
            {
                spans.extend(changes.into_iter().map(|n| n.span));
            }
        }
        spans
    })
}
