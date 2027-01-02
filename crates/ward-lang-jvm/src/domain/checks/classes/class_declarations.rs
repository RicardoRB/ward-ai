//! Java checks on the shape of classes: constructors, equals, loggers, injection.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    annotation_texts, array_names, field_names, imported, is_object, kid, members_of, methods_of,
    modifiers, name, parameter_types, resolves, simple_name,
};
use crate::domain::checks::jsyntax::{annotations_of, modifier_texts};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The children of `return value;`: the keyword, the value and the semicolon.
const RETURN_STATEMENT_PARTS: usize = 3;
/// The receiver, the dot and the name of a member access.
const MEMBER_ACCESS_PARTS: usize = 3;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn classes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|k| k == CLASS)
        .into_iter()
        .map(|v| v.node)
        .collect()
}

/// A constructor of a class with `extends` whose body does not start with `this(` or `super(`.
pub fn call_super_in_constructor() -> FindBoxed {
    let invocation = pattern("^\\{(?:this|super)\\(.*");
    Box::new(move |root, _| {
        classes(root)
            .into_iter()
            .filter(|class| kid(class, "'extends'").is_some())
            .flat_map(members_of)
            .map(|m| m.node)
            .filter(|node| node.kind == members::CONSTRUCTOR)
            .filter(|node| !kid(node, "block").is_some_and(|b| invocation.is_whole_match(&text(b))))
            .map(|node| Hit::at(node.span))
            .collect()
    })
}

/// An `equals` method whose parameters make it an overload of `Object.equals`.
pub fn suspicious_equals_name() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|method| name(method) == "equals")
            .filter(|method| {
                let types = parameter_types(method);
                types.len() == 1 && !is_object(&types[0])
            })
            .map(|method| Hit::at(method.span))
            .collect()
    })
}

/// A class that declares more than one logger.
pub fn more_than_one_logger() -> FindBoxed {
    Box::new(|root, _| {
        classes(root)
            .into_iter()
            .filter(|class| {
                members_of(class)
                    .into_iter()
                    .map(|m| m.node)
                    .filter(|n| n.kind == members::FIELD)
                    .filter(|field| {
                        let written = kid(field, "typeType").map(text).unwrap_or_default();
                        matches!(simple_name(&written), "Logger" | "Log")
                    })
                    .map(|field| field_names(field).len())
                    .sum::<usize>()
                    > 1
            })
            .map(|class| Hit::at(class.span))
            .collect()
    })
}

/// A method of an abstract class whose body does nothing.
pub fn empty_method_in_abstract_class() -> FindBoxed {
    let trivial = pattern("^\\{;*(?:return(?:null|0|\"\");)?;*}$");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|visit| modifiers(visit).iter().any(|m| m == "abstract"))
            .flat_map(|visit| members_of(visit.node))
            .map(|m| m.node)
            .filter(|node| node.kind == members::METHOD)
            .filter(|method| {
                kid(method, "methodBody")
                    .and_then(|body| kid(body, "block"))
                    .is_some_and(|block| trivial.is_whole_match(&text(block)))
            })
            .map(|method| Hit::at(method.span))
            .collect()
    })
}

/// A member annotated `@Inject` in a class whose constructor is annotated `@Inject` too.
pub fn inject_on_member_and_constructor() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            let all = members_of(class);
            let injected = |holder: &SyntaxNode| annotations_of(holder).contains("Inject");
            let constructor = all
                .iter()
                .any(|m| m.node.kind == members::CONSTRUCTOR && injected(m.holder));
            if constructor {
                hits.extend(
                    all.iter()
                        .filter(|m| m.node.kind != members::CONSTRUCTOR && injected(m.holder))
                        .map(|m| Hit::at(m.node.span)),
                );
            }
        }
        hits
    })
}

/// A scope annotation on a parameter, or on a member that is also injected.
pub fn misplaced_scope() -> FindBoxed {
    let scope = pattern(
        "^@(?:[\\w.]*\\.)?(?:Singleton|Reusable|SessionScoped|RequestScoped|ApplicationScoped)\\b",
    );
    let inject = pattern("^@(?:[\\w.]*\\.)?Inject\\b");
    Box::new(move |root, _| {
        visits(root, &|k| k == "formalParameter" || k == members::MEMBER)
            .into_iter()
            .filter(|visit| {
                let annotations = annotation_texts(visit.node);
                let scoped = annotations.iter().any(|a| scope.is_match(a));
                let injected = annotations.iter().any(|a| inject.is_match(a));
                scoped && (visit.node.kind == "formalParameter" || injected)
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

/// Whether the array does not leave the class: a private method returns it and every call only
/// reads its length or an element, or iterates it.
fn stays_inside(root: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(at) = ancestors.iter().rposition(|a| a.kind == members::METHOD) else {
        return false;
    };
    let Some(holder) = ancestors[..at].iter().rfind(|a| a.kind == "classBodyDeclaration") else {
        return false;
    };
    // an element of an array of arrays is an array of the field itself
    let one_dimension = kid(ancestors[at], "typeTypeOrVoid").map(text).is_some_and(|ty| !ty.ends_with("[][]"));
    if !one_dimension || !modifier_texts(holder).iter().any(|m| m == "private") {
        return false;
    }
    let method = name(ancestors[at]);
    let referred = format!("::{method}");
    !visits(root, &|k| k == "expression")
        .iter()
        .any(|v| text(v.node).ends_with(&referred))
        && visits(root, &|k| k == "methodCall")
        .iter()
        .filter(|call| name(call.node) == method)
        .all(|call| read_in_place(&call.ancestors))
}

/// Whether the call is the receiver of `.length` or of an index, or the source of a for-each.
fn read_in_place(ancestors: &[&SyntaxNode]) -> bool {
    let [.., user, expression] = ancestors else {
        return false;
    };
    if expression.kind != "expression" {
        return false;
    }
    let parts = &user.children;
    let receiver = parts.first().is_some_and(|first| first.span == expression.span);
    let indexed = receiver && parts.get(1).is_some_and(|p| p.kind == "'['");
    let measured = receiver && parts.len() == MEMBER_ACCESS_PARTS && text(&parts[2]) == "length";
    let iterated = user.kind == "enhancedForControl" && parts.last().is_some_and(|last| last.span == expression.span && last.kind == "expression");
    indexed || measured || iterated
}

/// `return field;` of a non-empty array field.
pub fn method_returns_internal_array() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == members::CLASS_BODY) {
            let arrays = array_names(body.node);
            for statement in visits(body.node, &|k| k == "statement") {
                let parts = &statement.node.children;
                let returned = parts.len() == RETURN_STATEMENT_PARTS
                    && parts[0].kind == "'return'"
                    && parts[1].kind == "expression"
                    && arrays.contains(&text(&parts[1]));
                if returned && !stays_inside(root, &statement.ancestors) {
                    hits.push(Hit::with(statement.node.span, text(&parts[1])));
                }
            }
        }
        hits
    })
}

/// A `@Test` method in a class run with the `Enclosed` runner.
pub fn enclosed_runner_tests() -> FindBoxed {
    let enclosed = pattern("^@(?:\\w+\\.)*RunWith\\(.*Enclosed\\.class\\)$");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|visit| modifiers(visit).iter().any(|m| enclosed.is_whole_match(m)))
            .flat_map(|visit| members_of(visit.node))
            .filter(|m| m.node.kind == members::METHOD && annotations_of(m.holder).contains("Test"))
            .map(|m| Hit::with(m.node.span, name(m.node)))
            .collect()
    })
}

/// A parameter declared `Iterable<Path>`.
pub fn iterable_path_parameter() -> FindBoxed {
    let simple = pattern("^(?:java\\.lang\\.)?Iterable<Path>$");
    let qualified = pattern("^(?:java\\.lang\\.)?Iterable<java\\.nio\\.file\\.Path>$");
    Box::new(move |root, _| {
        let known = resolves(&imported(root), "Path", "java.nio.file.Path");
        visits(root, &|k| k == "formalParameter")
            .into_iter()
            .filter_map(|visit| kid(visit.node, "typeType"))
            .filter(|ty| {
                let written = text(ty);
                qualified.is_whole_match(&written) || (known && simple.is_whole_match(&written))
            })
            .map(|ty| Hit::at(ty.span))
            .collect()
    })
}

/// An `equals(T)` of a type that has no `equals(Object)`.
pub fn covariant_equals() -> FindBoxed {
    const TYPES: [&str; 3] = [CLASS, "enumDeclaration", "recordDeclaration"];
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            let equals: Vec<&SyntaxNode> = methods_of(visit.node)
                .into_iter()
                .filter(|m| name(m) == "equals" && parameter_types(m).len() == 1)
                .collect();
            if !equals.iter().any(|m| is_object(&parameter_types(m)[0])) {
                hits.extend(
                    equals
                        .into_iter()
                        .map(|m| Hit::at(kid(m, "identifier").unwrap_or(m).span)),
                );
            }
        }
        hits
    })
}

/// A nested type written through a type parameter, such as `T.Inner`.
pub fn type_parameter_qualifier() -> FindBoxed {
    Box::new(|root, _| {
        let mut names: Vec<String> = visits(root, &|k| k == "typeParameter")
            .into_iter()
            .map(|v| name(v.node))
            .filter(|n| !n.is_empty())
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return Vec::new();
        }
        let quoted: Vec<String> = names.iter().map(|n| n.replace('.', "\\.")).collect();
        let qualified = pattern(&format!("^(?:{})\\.\\w", quoted.join("|")));
        visits(root, &|k| k == "classOrInterfaceType")
            .into_iter()
            .map(|v| v.node)
            .filter(|node| qualified.is_match(&text(node)))
            .map(|node| Hit::at(node.span))
            .collect()
    })
}
