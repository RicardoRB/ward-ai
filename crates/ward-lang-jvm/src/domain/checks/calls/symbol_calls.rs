//! Java checks on the calls of one file: boolean literals without a parameter comment, methods that
//! only return their input, Mockito mocks of types the file declares, and calls on mocks.
use crate::domain::checks::jnodes::{imported, kids, members_of, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::symbol_facts::{declared, methods, modifier_texts, simple, types};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// How many ancestors of a class are searched for its modifiers.
const MODIFIER_DEPTH: usize = 3;
/// How many ancestors from the end the argument, its list and the call stand for a duration argument.
const ARGUMENT_FROM_END: usize = 3;
const ARGUMENTS_FROM_END: usize = 4;
const CALL_FROM_END: usize = 5;

const TEST_PARAMETER_IMPORT: &str = "com.google.testing.junit.testparameterinjector";
const MIN_LISTED: usize = 4;
const BOOLEANS: [&str; 2] = ["true", "false"];

/// The argument expressions of a call or creation.
fn arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    call.child("arguments").and_then(|a| a.child("expressionList")).map(|l| kids(l, "expression")).unwrap_or_default()
}

/// A `@TestParameter` list that names every value of an enum of this file but one.
pub fn almost_exhaustive_test_parameter() -> FindBoxed {
    Box::new(|root, _| {
        if !imported(root).iter().any(|i| i.starts_with(TEST_PARAMETER_IMPORT)) {
            return Vec::new();
        }
        let all = types(root);
        let mut hits = Vec::new();
        for parameter in visits(root, &|k| k == "formalParameter") {
            let Some(annotation) = all_descendants(parameter.node).into_iter().find(|n| n.kind == "annotation" && text(n).starts_with("@TestParameter(")) else { continue };
            let listed: BTreeSet<String> = all_descendants(annotation).into_iter().filter(|n| n.children.is_empty() && text(n).starts_with('"')).map(|n| text(n).trim_matches('"').to_owned()).collect();
            let Some(kind) = parameter.node.child("typeType").map(|t| simple(&text(t)).to_owned()) else { continue };
            let Some(declaration) = declared(&all, &kind).filter(|d| d.kind == "enumDeclaration") else { continue };
            let constants: BTreeSet<String> = all_descendants(declaration).into_iter().filter(|n| n.kind == "enumConstant").map(name).collect();
            if listed.len() >= MIN_LISTED && constants.len() == listed.len() + 1 && listed.is_subset(&constants) {
                hits.push(Hit::at(annotation.span));
            }
        }
        hits
    })
}

/// A boolean literal among several arguments with no parameter comment before it.
pub fn boolean_parameter() -> FindBoxed {
    Box::new(|root, unit| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "methodCall" || k == "classCreatorRest") {
            let given = arguments(visit.node);
            if given.len() < 2 {
                continue;
            }
            for literal in given.into_iter().filter(|e| BOOLEANS.contains(&text(e).as_str())) {
                let Some(range) = literal.span.byte_range(unit.text()) else { continue };
                if !unit.text()[..range.start].trim_end().ends_with("*/") {
                    hits.push(Hit { low: true, ..Hit::at(literal.span) });
                }
            }
        }
        hits
    })
}

fn returned_values(body: &SyntaxNode, out: &mut Vec<String>) {
    for child in &body.children {
        match child.kind.as_str() {
            "lambdaExpression" | "classBody" => {}
            "statement" if child.children.first().is_some_and(|c| c.kind == "'return'") => {
                out.push(child.child("expression").map(text).unwrap_or_default());
            }
            _ => returned_values(child, out),
        }
    }
}

/// A method that returns `this` or one of its parameters on every return.
pub fn can_ignore_return_value_suggester() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for (class, _) in types(root).into_iter().filter(|(c, _)| c.kind == "classDeclaration") {
            for method in methods(class) {
                let value = method.decl.child("typeTypeOrVoid").is_some_and(|t| text(t) != "void");
                let marked = method.mods.iter().any(|m| m.starts_with("@Override") || m.starts_with("@CanIgnoreReturnValue") || m.starts_with("@CheckReturnValue"));
                let Some(body) = method.body.filter(|_| value && !marked) else { continue };
                let mut returned = Vec::new();
                returned_values(body, &mut returned);
                let parameters: Vec<&str> = method.params.iter().map(|p| p.name.as_str()).collect();
                let always = !returned.is_empty() && returned.iter().all(|r| (r == "this" && !method.has("static")) || parameters.contains(&r.as_str()));
                if always {
                    hits.push(Hit { low: true, ..Hit::at(method.identifier().span) });
                }
            }
        }
        hits
    })
}

fn is_mockito(root: &SyntaxNode) -> bool {
    imported(root).iter().any(|i| i.starts_with("org.mockito"))
}

fn is_mock_call(initializer: &SyntaxNode) -> bool {
    let written = text(initializer);
    written.starts_with("mock(") || written.starts_with("Mockito.mock(")
}

/// The types of this file that Mockito mocks, with where: `mock(T.class)` and `@Mock T field`.
fn mocked_types(root: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    let mut found = Vec::new();
    for visit in visits(root, &|k| k == "methodCall") {
        let first = arguments(visit.node).first().map(|e| text(e)).unwrap_or_default();
        if let (true, Some(kind)) = (name(visit.node) == "mock", first.strip_suffix(".class")) {
            found.push((simple(kind).to_owned(), visit.node));
        }
    }
    for (class, _) in types(root) {
        for member in members_of(class).into_iter().filter(|m| m.node.kind == "fieldDeclaration") {
            let mocked = modifier_texts(member.holder).iter().any(|m| m == "@Mock" || m.starts_with("@Mock("));
            if let (true, Some(kind)) = (mocked, member.node.child("typeType")) {
                found.push((simple(&text(kind)).to_owned(), member.node));
            }
        }
    }
    found
}

fn marked(class: &SyntaxNode, root: &SyntaxNode, annotation: &str) -> bool {
    visits(root, &|k| k == "classDeclaration").into_iter().any(|v| {
        std::ptr::eq(v.node, class) && v.ancestors.iter().rev().take(MODIFIER_DEPTH).any(|a| a.children.iter().any(|m| matches!(m.kind.as_str(), "modifier" | "classOrInterfaceModifier") && text(m) == annotation))
    })
}

/// A mock of a class this file marks `@AutoValue`.
pub fn do_not_mock_auto_value() -> FindBoxed {
    Box::new(|root, _| {
        if !is_mockito(root) {
            return Vec::new();
        }
        let all = types(root);
        mocked_types(root).into_iter().filter(|(kind, _)| declared(&all, kind).is_some_and(|c| marked(c, root, "@AutoValue"))).map(|(_, at)| Hit::at(at.span)).collect()
    })
}

/// A mock of a final class this file declares.
pub fn cannot_mock_final_class() -> FindBoxed {
    Box::new(|root, _| {
        if !is_mockito(root) {
            return Vec::new();
        }
        let all = types(root);
        let finals: BTreeSet<String> = visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|v| v.ancestors.iter().rev().take(MODIFIER_DEPTH).any(|a| a.children.iter().any(|m| matches!(m.kind.as_str(), "modifier" | "classOrInterfaceModifier") && text(m) == "final")))
            .map(|v| name(v.node))
            .collect();
        mocked_types(root).into_iter().filter(|(kind, _)| finals.contains(kind) && declared(&all, kind).is_some()).map(|(_, at)| Hit::at(at.span)).collect()
    })
}

/// The names of the variables of a file that hold a mock.
fn mock_names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = visits(root, &|k| k == "variableDeclarator")
        .into_iter()
        .filter(|v| v.node.child("variableInitializer").is_some_and(is_mock_call))
        .filter_map(|v| v.node.child("variableDeclaratorId").map(name))
        .collect();
    for (class, _) in types(root) {
        for member in members_of(class).into_iter().filter(|m| m.node.kind == "fieldDeclaration") {
            if modifier_texts(member.holder).iter().any(|m| m == "@Mock" || m.starts_with("@Mock(")) {
                names.extend(all_descendants(member.node).into_iter().filter(|n| n.kind == "variableDeclaratorId").map(name));
            }
        }
    }
    names
}

/// A call on a mock that stands as a statement of its own, outside any lambda.
pub fn direct_invocation_on_mock() -> FindBoxed {
    Box::new(|root, _| {
        if !is_mockito(root) {
            return Vec::new();
        }
        let mocks = mock_names(root);
        let in_lambda = |v: &Visit<'_>| v.ancestors.iter().any(|a| a.kind == "lambdaExpression");
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let [expression, semicolon] = visit.node.children.as_slice() else { return None };
                let [target, dot, call] = expression.children.as_slice() else { return None };
                let direct = semicolon.kind == "';'" && dot.kind == "'.'" && call.kind == "methodCall" && mocks.contains(&text(target));
                (direct && !in_lambda(&visit)).then(|| Hit::at(expression.span))
            })
            .collect()
    })
}

/// A call to `release()` on a wake lock this file acquires with a timeout, outside a `try` that
/// catches `RuntimeException`, when no `setReferenceCounted(false)` appears in the file.
pub fn wakelock_released_dangerously() -> FindBoxed {
    Box::new(|root, _| {
        let whole = text(root);
        let timed = whole.contains(".acquire(") && visits(root, &|k| k == "methodCall").iter().any(|v| name(v.node) == "acquire" && !arguments(v.node).is_empty());
        if !timed || whole.contains("setReferenceCounted(false)") || !whole.contains("WakeLock") {
            return Vec::new();
        }
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|v| name(v.node) == "release" && v.parent().is_some_and(|p| text(p).contains("ock.release(") || text(p).to_lowercase().contains("wakelock")))
            .filter(|v| !v.ancestors.iter().any(|a| a.kind == "statement" && a.children.first().is_some_and(|c| c.kind == "'try'") && kids(a, "catchClause").iter().any(|c| text(c).contains("RuntimeException") || text(c).contains("Exception e") || text(c).contains("Throwable"))))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

const DURATION_FACTORIES: [&str; 6] = ["ofMillis", "ofSeconds", "ofMinutes", "ofHours", "ofDays", "ofNanos"];

fn is_duration_argument(visit: &Visit<'_>) -> bool {
    let up = &visit.ancestors;
    let n = up.len();
    n >= CALL_FROM_END
        && up[n - 1].kind == "primary"
        && up[n - ARGUMENTS_FROM_END].kind == "arguments"
        && up[n - CALL_FROM_END].kind == "methodCall"
        && DURATION_FACTORIES.contains(&name(up[n - CALL_FROM_END]).as_str())
        && up[n - ARGUMENT_FROM_END].child("expression").is_some_and(|_| up[n - ARGUMENT_FROM_END].children.len() == 1)
}

/// A private integral constant of a class that every use passes alone to a `Duration` factory.
pub fn strongly_type_time() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for (class, _) in types(root) {
            for member in members_of(class).into_iter().filter(|m| m.node.kind == "fieldDeclaration") {
                let mods = modifier_texts(member.holder);
                let integral = member.node.child("typeType").is_some_and(|t| matches!(text(t).as_str(), "long" | "int" | "Long" | "Integer"));
                if !(integral && mods.iter().any(|m| m == "private") && mods.iter().any(|m| m == "final")) {
                    continue;
                }
                for id in all_descendants(member.node).into_iter().filter(|n| n.kind == "variableDeclaratorId") {
                    let field = name(id);
                    let uses: Vec<Visit<'_>> = visits(root, &|k| k == "identifier").into_iter().filter(|u| text(u.node) == field && u.parent().is_none_or(|p| p.kind != "variableDeclaratorId")).collect();
                    if !uses.is_empty() && uses.iter().all(is_duration_argument) {
                        hits.push(Hit::at(id.span));
                    }
                }
            }
        }
        hits
    })
}

/// A call, in a class that overrides `finalize`, to a `static native` method of this file with a
/// field of the object as an argument and no `reachabilityFence` in the calling method.
pub fn unsafe_finalization() -> FindBoxed {
    Box::new(|root, _| {
        let natives: BTreeSet<String> = types(root).into_iter().flat_map(|(t, _)| methods(t)).filter(|m| m.has("static") && m.has("native")).map(|m| m.name).collect();
        let mut hits = Vec::new();
        for (class, _) in types(root) {
            let all = methods(class);
            if !all.iter().any(|m| m.name == "finalize" && m.params.is_empty()) {
                continue;
            }
            let fields: BTreeSet<String> = crate::domain::checks::symbol_facts::fields(class).into_iter().filter(|(_, is_static, _)| !is_static).map(|(n, _, _)| n).collect();
            for method in all.iter().filter(|m| m.name != "finalize") {
                let Some(body) = method.body else { continue };
                if text(body).contains("reachabilityFence") {
                    continue;
                }
                for call in visits(body, &|k| k == "methodCall").into_iter().filter(|v| natives.contains(&name(v.node))) {
                    let passes_field = arguments(call.node).into_iter().any(|a| {
                        let written = text(a);
                        fields.contains(written.strip_prefix("this.").unwrap_or(&written)) && !method.params.iter().any(|p| p.name == written)
                    });
                    if passes_field {
                        hits.push(Hit::at(call.node.span));
                    }
                }
            }
        }
        hits
    })
}
