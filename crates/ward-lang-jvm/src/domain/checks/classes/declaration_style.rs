//! Java checks on the declarations of a type: constructors, fields, overrides, `final` where it
//! changes nothing, interfaces of static methods and permitted subtypes that need no list.
use crate::domain::checks::jnodes::{Member, field_names, holder_modifiers, kids, members_of, modifiers, name};
use crate::domain::checks::concurrency::per_instance_locals::holds_object_state;
use crate::domain::checks::scope::foreign_annotation;
use crate::domain::checks::style_nodes::{call_arguments, call_name, type_declarations, type_name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// Test frameworks call these members themselves, so they stay package-private by convention.
const TEST_HOOKS: [&str; 13] = ["Test", "ParameterizedTest", "RepeatedTest", "TestFactory", "TestTemplate", "BeforeEach", "AfterEach", "BeforeAll", "AfterAll", "RegisterExtension", "Before", "After", "VisibleForTesting"];

const LOMBOK: [&str; 6] = ["Data", "Value", "Builder", "NoArgsConstructor", "AllArgsConstructor", "RequiredArgsConstructor"];

fn is_static(member: &Member<'_>) -> bool {
    holder_modifiers(member.holder).iter().any(|m| m == "static")
}

fn annotated_with(modifiers: &[String], names: &[&str]) -> bool {
    // The simple name, so `@org.junit.jupiter.api.Test` matches `Test`.
    let simple = |n: &str| n.split('(').next().unwrap_or(n).rsplit('.').next().unwrap_or(n).trim().to_owned();
    modifiers.iter().any(|m| m.strip_prefix('@').is_some_and(|n| names.contains(&simple(n).as_str())))
}

/// A class that declares no constructor, unless all of its members are static.
pub fn at_least_one_constructor() -> FindBoxed {
    Box::new(|root, _| {
        type_declarations(root)
            .into_iter()
            .filter(|v| v.node.kind == "classDeclaration")
            .filter(|v| {
                let lombok: Vec<String> = modifiers(v).into_iter().filter(|m| !foreign_annotation(root, m)).collect();
                !annotated_with(&lombok, &LOMBOK)
            })
            .filter(|v| {
                let members = members_of(v.node);
                let no_constructor = members.iter().all(|m| m.node.kind != "constructorDeclaration");
                let only_static = !members.is_empty() && members.iter().all(is_static);
                no_constructor && !only_static
            })
            .filter_map(|v| v.node.child("identifier"))
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

/// The methods of a class by lower-cased name.
fn methods_by_name<'a>(members: &[Member<'a>]) -> Vec<(String, &'a SyntaxNode)> {
    members
        .iter()
        .filter(|m| m.node.kind == "methodDeclaration")
        .map(|m| (name(m.node).to_lowercase(), m.node))
        .collect()
}

fn without_blanks(node: &SyntaxNode) -> String {
    text(node).chars().filter(|c| !c.is_whitespace()).collect()
}

/// A method of the field's own name that reads the field with no parameter (`return field;`, maybe
/// after a check) or writes it with one (`this.field = value;`, a setter or a fluent one): the
/// accessor pair of a value class or a builder, which reads better than any other name.
fn is_accessor_of(method: &SyntaxNode, field: &str) -> bool {
    let parameters = method.child("formalParameters").map(without_blanks).unwrap_or_default();
    let body = method.child("methodBody").map(without_blanks).unwrap_or_default();
    let reads = [format!("return{field};}}"), format!("returnthis.{field};}}")];
    let writes = [format!("this.{field}="), format!(";{field}="), format!("{{{field}=")];
    name(method) == field
        && match parameters.as_str() {
            "()" => reads.iter().any(|read| body.ends_with(read.as_str())),
            _ => !parameters.contains(',') && writes.iter().any(|write| body.contains(write.as_str())),
        }
}

/// A field named like a method of its class, ignoring case, unless every such method is the
/// field's plain accessor.
pub fn avoid_field_name_matching_method_name() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for declaration in type_declarations(root).iter().filter(|v| v.node.kind == "classDeclaration") {
            let members = members_of(declaration.node);
            let methods = methods_by_name(&members);
            for field in members.iter().filter(|m| m.node.kind == "fieldDeclaration") {
                let declared = all_descendants(field.node).into_iter().filter(|n| n.kind == "variableDeclaratorId");
                for id in declared.filter_map(|d| d.child("identifier")) {
                    let written = text(id);
                    let lower = written.to_lowercase();
                    let mut same = methods.iter().filter(|(n, _)| *n == lower).peekable();
                    if same.peek().is_some() && !same.all(|(_, m)| is_accessor_of(m, &written)) {
                        hits.push(Hit::with(id.span, written));
                    }
                }
            }
        }
        hits
    })
}

fn declared_names(root: &SyntaxNode) -> BTreeSet<String> {
    type_declarations(root).iter().map(|v| name(v.node)).collect()
}

/// A `permits` list whose types are all declared in the same file.
pub fn unnecessary_permits_clause() -> FindBoxed {
    Box::new(|root, _| {
        let declared = declared_names(root);
        type_declarations(root)
            .into_iter()
            .map(|v| v.node)
            .filter_map(|node| Some((node.child("'permits'")?, permitted(node)?)))
            .filter(|(_, list)| {
                let listed: Vec<String> = kids(list, "typeType").into_iter().map(text).collect();
                !listed.is_empty() && listed.iter().all(|n| declared.contains(n))
            })
            .map(|(keyword, _)| Hit::at(keyword.span))
            .collect()
    })
}

/// The list of types that follows `permits`.
fn permitted(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let at = node.children.iter().position(|c| c.kind == "'permits'")?;
    node.children.get(at + 1).filter(|c| c.kind == "typeList")
}

fn is_static_method(declaration: &SyntaxNode, holder: &SyntaxNode) -> bool {
    declaration.kind == "interfaceMethodDeclaration" && holder_modifiers(holder).iter().any(|m| m == "static")
}

/// An interface that declares static methods and nothing an implementation could use.
pub fn interface_with_only_statics() -> FindBoxed {
    Box::new(|root, _| {
        type_declarations(root)
            .into_iter()
            .map(|v| v.node)
            .filter(|node| node.kind == "interfaceDeclaration" && node.child("'extends'").is_none())
            .filter(|node| {
                let Some(body) = node.child("interfaceBody") else { return false };
                let members: Vec<(&SyntaxNode, &SyntaxNode)> = kids(body, "interfaceBodyDeclaration")
                    .into_iter()
                    .filter_map(|holder| Some((holder, holder.child("interfaceMemberDeclaration")?.children.first()?)))
                    .collect();
                let statics = members.iter().filter(|(h, d)| is_static_method(d, h)).count();
                let others_ok = members.iter().all(|(h, d)| {
                    is_static_method(d, h) || d.kind == "constDeclaration" || TYPES.contains(&d.kind.as_str())
                });
                statics > 0 && others_ok
            })
            .filter_map(|node| node.child("identifier"))
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

const TYPES: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

/// A static field of a class that is neither final nor volatile.
pub fn non_final_static_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for declaration in type_declarations(root).iter().filter(|v| v.node.kind == "classDeclaration") {
            for member in members_of(declaration.node).iter().filter(|m| m.node.kind == "fieldDeclaration") {
                let held = holder_modifiers(member.holder);
                let plain = !held.iter().any(|m| m == "final" || m == "volatile" || m.starts_with('@'));
                if plain && held.iter().any(|m| m == "static") {
                    hits.push(Hit::with(member.holder.span, field_names(member.node).join(", ")));
                }
            }
        }
        hits
    })
}

fn parameter_names(method: &SyntaxNode) -> Vec<String> {
    all_descendants(method.child("formalParameters").unwrap_or(method))
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

/// The `super.name(args)` call that is a statement or a returned value, with its arguments.
fn super_call(statement: &SyntaxNode) -> Option<(String, Vec<String>)> {
    let expression = statement.child("expression")?;
    let [receiver, dot, call] = expression.children.as_slice() else { return None };
    let on_super = text(receiver) == "super" && dot.kind == "'.'" && call.kind == "methodCall";
    on_super.then(|| (call_name(call), call_arguments(call).into_iter().map(text).collect()))
}

fn forwards_only(method: &SyntaxNode) -> bool {
    let statements = method.child("methodBody").and_then(|b| b.child("block")).map(|b| kids(b, "blockStatement")).unwrap_or_default();
    let [only] = statements.as_slice() else { return false };
    let Some((called, arguments)) = only.child("statement").and_then(super_call) else { return false };
    called == name(method) && arguments == parameter_names(method)
}

/// A `public` override can widen a protected method above it, which only a source of that method could tell; the
/// methods of `Object` are public, so those are the only public overrides that count as redundant.
fn widens_visibility(method: &Visit<'_>) -> bool {
    modifiers(method).iter().any(|m| m == "public") && !matches!(name(method.node).as_str(), "equals" | "hashCode" | "toString")
}

/// An `@Override` that only passes its parameters on to the method of the same name above it.
pub fn redundant_override() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "methodDeclaration")
            .into_iter()
            .filter(|v| {
                let held = modifiers(v);
                let only_override = held.iter().all(|m| matches!(m.as_str(), "@Override" | "public" | "protected"));
                held.iter().any(|m| m == "@Override") && only_override
            })
            .filter(|v| !matches!(name(v.node).as_str(), "clone" | "finalize"))
            .filter(|v| !widens_visibility(v))
            .filter(|v| forwards_only(v.node))
            .filter_map(|v| v.node.child("identifier"))
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

/// A `final` on a parameter or a local variable, which no longer changes how it may be used.
pub fn unnecessary_final() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "variableModifier")
            .into_iter()
            .filter(|v| v.parent().is_some_and(|p| LOCAL_HOLDERS.contains(&p.kind.as_str())))
            .filter(|v| !v.ancestors.iter().any(|a| METHODS.contains(&a.kind.as_str()) && !has_body(a)))
            .filter_map(|v| v.node.child("'final'"))
            .map(|keyword| Hit::at(keyword.span))
            .collect()
    })
}

const LOCAL_HOLDERS: [&str; 5] = ["formalParameter", "localVariableDeclaration", "enhancedForControl", "catchClause", "resource"];
const METHODS: [&str; 3] = ["methodDeclaration", "interfaceMethodDeclaration", "interfaceCommonBodyDeclaration"];

fn has_body(method: &SyntaxNode) -> bool {
    all_descendants(method).iter().any(|n| n.kind == "block")
}

/// A class member with package visibility that carries no comment saying so.
pub fn comment_default_access_modifier() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for declaration in type_declarations(root).iter().filter(|v| v.node.kind == "classDeclaration") {
            let Some(body) = declaration.node.child("classBody") else { continue };
            for (at, holder) in body.children.iter().enumerate().filter(|(_, c)| c.kind == "classBodyDeclaration") {
                let declared = holder.child("memberDeclaration").and_then(|m| m.children.first());
                let held = holder_modifiers(holder);
                let visible = held.iter().any(|m| matches!(m.as_str(), "public" | "protected" | "private"));
                if declared.is_some() && !visible && !annotated_with(&held, &TEST_HOOKS) && !says_default(&body.children[..at]) {
                    hits.push(Hit::at(holder.span));
                }
            }
        }
        hits
    })
}

fn says_default(before: &[SyntaxNode]) -> bool {
    let Some(previous) = before.last().filter(|n| n.kind == "comment") else { return false };
    let written = previous.fields.get("text").map_or("", String::as_str);
    let inner = written.strip_prefix("/*").and_then(|t| t.strip_suffix("*/")).unwrap_or_default().trim();
    matches!(inner, "default" | "package")
}

fn used_type(node: &SyntaxNode, names: &[&str], packages: &[&str]) -> bool {
    names.contains(&type_name(node, packages).as_str())
}

fn declared_types<'a>(root: &'a SyntaxNode, holders: &[&str]) -> Vec<&'a SyntaxNode> {
    visits(root, &|k| k == "typeType")
        .into_iter()
        .filter(|v| v.parent().is_some_and(|p| holders.contains(&p.kind.as_str())))
        .map(|v| v.node)
        .collect()
}

/// A `ThreadLocal` that is not held in a static field, unless it holds state of its object.
pub fn thread_local_usage() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| matches!(k, "fieldDeclaration" | "localVariableDeclaration")) {
            let Some(ty) = visit.node.child("typeType") else { continue };
            if !used_type(ty, &["ThreadLocal"], &["java.lang."]) {
                continue;
            }
            let static_field = visit.node.kind == "fieldDeclaration"
                && visit.ancestors.last().is_some_and(|p| p.kind == "memberDeclaration")
                && visit.ancestors.iter().rev().nth(1).is_some_and(|h| holder_modifiers(h).iter().any(|m| m == "static"));
            let of_its_object = visit.node.kind == "fieldDeclaration" && holds_object_state(&visit);
            if !static_field && !of_its_object {
                hits.push(Hit::at(ty.span));
            }
        }
        hits
    })
}

/// A variable declared as `Thread` or `ExecutorService`, or a `new Thread`.
pub fn do_not_use_threads() -> FindBoxed {
    Box::new(|root, _| {
        let names = ["Thread", "ExecutorService"];
        let packages = ["java.lang.", "java.util.concurrent."];
        let holders = ["fieldDeclaration", "localVariableDeclaration", "formalParameter"];
        let mut hits: Vec<Hit> = declared_types(root, &holders)
            .into_iter()
            .filter(|t| used_type(t, &names, &packages))
            .map(|t| Hit::at(t.span))
            .collect();
        let created = visits(root, &|k| k == "createdName").into_iter().map(|v| v.node);
        hits.extend(created.filter(|n| used_type(n, &names, &packages)).map(|n| Hit::at(n.span)));
        hits.sort_by_key(|h| h.span);
        hits
    })
}

/// A `new` of a class that a newer one replaces.
pub fn jdk_obsolete() -> FindBoxed {
    Box::new(|root, _| {
        let obsolete = ["Vector", "Hashtable", "Stack", "StringBuffer", "LinkedList"];
        visits(root, &|k| k == "createdName")
            .into_iter()
            .map(|v| v.node)
            .filter(|n| used_type(n, &obsolete, &["java.lang.", "java.util."]))
            .map(|n| Hit::with(n.span, type_name(n, &["java.lang.", "java.util."])))
            .collect()
    })
}
