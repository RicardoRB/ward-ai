//! Java checks that read only the shape of the tree and report with the rule message.
use super::library_names::LocalClasses;
use super::jsyntax::{
    assignment_target, assignments, calls_probable_assertion, method_of, name_of, parameter_count,
    test_methods, top_level, type_modifiers, types,
};
use super::members;
use super::finder_checks::{Find, FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn only<'a>(kind: &str, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    visits(root, &|k| k == kind)
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

/// A type declaration in `package-info.java`.
pub const PACKAGE_INFO_TYPES: Find = |root, unit| {
    if !unit.path().ends_with("package-info.java") {
        return Vec::new();
    }
    only("typeDeclaration", root)
        .into_iter()
        .map(|node| Hit::at(node.span))
        .collect()
};

/// Every top-level type after the first.
pub const ONE_TOP_LEVEL_CLASS: Find = |root, _| {
    let declared: Vec<_> = types(root).into_iter().filter(top_level).collect();
    // The public type names the file, so it is the one that stays.
    let stays = declared
        .iter()
        .position(|visit| type_modifiers(visit).iter().any(|m| m == "public"))
        .unwrap_or(0);
    declared
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != stays)
        .map(|(_, visit)| Hit::with(visit.node.span, name_of(visit.node)))
        .collect()
};

fn called_names(method: &SyntaxNode) -> Vec<String> {
    all_descendants(method)
        .into_iter()
        .filter(|node| node.kind == "methodCall")
        .flat_map(|node| node.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

fn calls_any(method: &SyntaxNode, names: &std::collections::BTreeSet<String>) -> bool {
    called_names(method).iter().any(|name| names.contains(name))
}

/// The methods of the file that assert, directly or through another such method of the file.
fn asserting_helpers(root: &SyntaxNode) -> std::collections::BTreeSet<String> {
    let methods: Vec<&SyntaxNode> = all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "methodDeclaration")
        .collect();
    let mut found = std::collections::BTreeSet::new();
    loop {
        let before = found.len();
        for method in &methods {
            if calls_probable_assertion(method) || calls_any(method, &found) {
                found.insert(name_of(method));
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

/// A test method that calls nothing like an assertion, nor a helper of the file that asserts.
pub const UNIT_TEST_WITHOUT_ASSERT: Find = |root, _| {
    let helpers = asserting_helpers(root);
    test_methods(root)
        .into_iter()
        .filter(|method| !calls_probable_assertion(method) && !calls_any(method, &helpers))
        .map(|method| Hit::with(method.span, name_of(method)))
        .collect()
};

/// The nodes below `node`, without the bodies of the classes declared inside it: their methods are
/// not the test.
fn own_descendants(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in node.children.iter().filter(|c| c.kind != "classBody") {
        found.push(child);
        found.extend(own_descendants(child));
    }
    found
}

/// A branch or loop statement inside a test method.
pub const CONTROL_FLOW_IN_TEST: Find = |root, _| {
    test_methods(root)
        .into_iter()
        .flat_map(own_descendants)
        .filter(|node| {
            node.kind == "statement"
                && node.children.iter().any(|c| {
                    matches!(
                        c.kind.as_str(),
                        "'if'" | "'for'" | "'while'" | "'do'" | "'switch'"
                    )
                })
        })
        .map(|node| Hit::at(node.span))
        .collect()
};

/// A comma written directly in an enum declaration, which is the trailing one.
pub const NO_ENUM_TRAILING_COMMA: Find = |root, _| {
    only("enumDeclaration", root)
        .into_iter()
        .flat_map(|declaration| declaration.children.iter())
        .filter(|child| child.kind == "','")
        .map(|child| Hit::at(child.span))
        .collect()
};

/// A sealed type that lists no permitted subtypes.
pub const SEALED_SHOULD_HAVE_PERMITS_LIST: Find = |root, _| {
    types(root)
        .into_iter()
        .filter(|visit| {
            type_modifiers(visit).iter().any(|m| m == "sealed")
                && !visit.node.children.iter().any(|c| text(c) == "permits")
        })
        .map(|visit| Hit::with(visit.node.span, name_of(visit.node)))
        .collect()
};

/// An assignment to the variable of a `catch` clause.
pub const AVOID_REASSIGNING_CATCH_VARIABLES: Find = |root, _| {
    let mut hits = Vec::new();
    for clause in only("catchClause", root) {
        let name = name_of(clause);
        hits.extend(
            assignments(clause)
                .into_iter()
                .filter(|assignment| assignment_target(assignment) == name)
                .map(|assignment| Hit::with(assignment.span, name.clone())),
        );
    }
    hits
};

/// A method named like `hashCode` that does not return `int` or takes parameters.
pub const SUSPICIOUS_HASH_CODE_NAME: Find = |root, _| {
    only("methodDeclaration", root)
        .into_iter()
        .filter(|method| {
            name_of(method).eq_ignore_ascii_case("hashcode")
                && parameter_count(method) == 0
                && method.children.first().is_none_or(|ret| text(ret) != "int")
        })
        .map(|method| Hit::at(method.span))
        .collect()
};

fn static_import_count_inner(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let count = root
            .children
            .iter()
            .filter(|c| {
                c.kind == "importDeclaration" && c.children.iter().any(|k| k.kind == "'static'")
            })
            .count();
        if count > max {
            vec![Hit::with(root.span, count.to_string())]
        } else {
            Vec::new()
        }
    })
}

/// More than `max` static imports in the file.
pub fn static_import_count_limit(max: usize) -> FindBoxed {
    static_import_count_inner(max)
}

/// A file with at least `minimum` imports.
pub fn import_count(minimum: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only("compilationunit", root)
            .into_iter()
            .filter_map(|unit| {
                let count = unit
                    .children
                    .iter()
                    .filter(|c| c.kind == "importDeclaration")
                    .count();
                (count >= minimum).then(|| Hit::with(unit.span, count.to_string()))
            })
            .collect()
    })
}

fn assertion_count(method: &SyntaxNode) -> usize {
    all_descendants(method)
        .into_iter()
        .filter(|node| {
            node.kind == "methodCall"
                && node
                    .children
                    .iter()
                    .any(|c| c.kind == "identifier" && text(c).starts_with("assert"))
        })
        .count()
}

/// A test method with more than `max` assertions.
pub fn unit_test_assert_count(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        test_methods(root)
            .into_iter()
            .filter_map(|method| {
                let count = assertion_count(method);
                (count > max).then(|| Hit::with(method.span, count.to_string()))
            })
            .collect()
    })
}

/// Whether every constructor of the class is private, which makes it a singleton and not a factory with overloads.
fn only_private_constructors(class: &SyntaxNode) -> bool {
    let holders = members::body(class).map(members::members).unwrap_or_default();
    let constructors: Vec<&&SyntaxNode> = holders.iter().filter(|h| members::declaration_of(h).kind == members::CONSTRUCTOR).collect();
    !constructors.is_empty() && constructors.iter().all(|h| modifier_words(h).iter().any(|m| m == "private"))
}

/// A second and later `getInstance` method of a class whose constructors are all private.
pub const SINGLE_METHOD_SINGLETON: Find = |root, _| {
    only("classDeclaration", root)
        .into_iter()
        .filter(|class| only_private_constructors(class))
        .flat_map(|class| {
            let methods: Vec<&SyntaxNode> = members::body(class)
                .map(members::members)
                .unwrap_or_default()
                .into_iter()
                .map(members::declaration_of)
                .filter(|d| d.kind == members::METHOD && name_of(d) == "getInstance")
                .collect();
            methods
                .into_iter()
                .skip(1)
                .map(|m| Hit::at(m.span))
                .collect::<Vec<_>>()
        })
        .collect()
};

/// A `@SuppressWarnings` annotation or a `NOPMD` comment.
pub const UNNECESSARY_WARNING_SUPPRESSION: Find = |root, _| {
    let mut hits = Vec::new();
    for node in all_descendants(root) {
        let comment = node.kind == "comment";
        let body = if comment {
            node.fields.get("text").cloned().unwrap_or_default()
        } else {
            text(node)
        };
        let reported = if comment {
            !body.starts_with("/**") && body.contains("NOPMD")
        } else {
            node.kind == "annotation" && body.contains("SuppressWarnings")
        };
        if reported {
            hits.push(Hit::with(node.span, body));
        }
    }
    hits
};

fn modifier_words(node: &SyntaxNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|c| c.kind == "modifier" || c.kind == "classOrInterfaceModifier")
        .map(text)
        .collect()
}

/// What a protected member of a final class is known to be.
enum Protection {
    /// It overrides, so its access cannot be reduced.
    Required,
    /// The file shows no method it must stay protected for: private or package access would do.
    /// `overridden` says whether the file declares the method it overrides.
    Free { overridden: bool },
    /// A method that may override one of a superclass the file does not declare.
    Unproven,
}

fn parameter_types(method: &SyntaxNode) -> Vec<String> {
    all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "formalParameters")
        .take(1)
        .flat_map(all_descendants)
        .filter(|n| n.kind == "formalParameter")
        .filter_map(|p| p.children.iter().find(|c| c.kind == "typeType").map(text))
        .collect()
}

fn type_variables(node: &SyntaxNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|c| c.kind == "typeParameters")
        .flat_map(|list| &list.children)
        .filter(|c| c.kind == "typeParameter")
        .map(name_of)
        .collect()
}

/// The method a member declares, generic or not.
fn declared_method(member: &SyntaxNode) -> Option<&SyntaxNode> {
    method_of(member).or_else(|| all_descendants(member).into_iter().take_while(|n| n.kind != "classBody").find(|n| n.kind == "methodDeclaration"))
}

/// The modifiers of the method of `class` that `method` overrides, if `class` declares one.
fn overridden(class: &SyntaxNode, method: &SyntaxNode) -> Option<Vec<String>> {
    let wanted = parameter_types(method);
    let members = members::body(class).map(members::members).unwrap_or_default();
    members.into_iter().map(|member| (modifier_words(member), declared_method(member))).find_map(|(words, candidate)| {
        let candidate = candidate.filter(|_| !words.iter().any(|m| m == "private" || m == "static"))?;
        let found = parameter_types(candidate);
        let open = [type_variables(class), type_variables(candidate)].concat();
        let same = name_of(candidate) == name_of(method)
            && found.len() == wanted.len()
            && found.iter().zip(&wanted).all(|(there, here)| there == here || open.contains(there));
        same.then_some(words)
    })
}

/// The superclass the declaration extends, as written, other than `Object`.
fn extended(class: &SyntaxNode) -> Option<String> {
    let at = class.children.iter().position(|c| c.kind == "'extends'")?;
    let written = text(class.children.get(at + 1)?);
    let written = written.split('<').next().unwrap_or(&written);
    (!matches!(written, "Object" | "java.lang.Object")).then(|| written.to_owned())
}

/// What the protected method `method` of the class overrides, looking at the classes of the file.
fn protection<'a>(classes: &LocalClasses<'a>, ancestors: &[&'a SyntaxNode], class: &'a SyntaxNode, method: &SyntaxNode) -> Protection {
    // `Object` declares these two protected.
    if matches!(name_of(method).as_str(), "clone" | "finalize") && parameter_types(method).is_empty() {
        return Protection::Required;
    }
    let mut current = class;
    let mut seen = Vec::new();
    loop {
        let Some(name) = extended(current) else { return Protection::Free { overridden: false } };
        let Some(parent) = classes.resolve(ancestors, &name) else { return Protection::Unproven };
        // A cycle of `extends` does not compile.
        if seen.iter().any(|class| std::ptr::eq(*class, parent)) {
            return Protection::Free { overridden: false };
        }
        seen.push(parent);
        if let Some(words) = overridden(parent, method) {
            // An override of a package method may stay at package access.
            let needed = words.iter().any(|m| m == "protected" || m == "public");
            return if needed { Protection::Required } else { Protection::Free { overridden: true } };
        }
        current = parent;
    }
}

/// A protected member of a final class, unless it overrides. An `@Override` method is reported only
/// when the file declares the method it overrides with less than protected access; another method
/// that may override one of a superclass from another file is reported with low certainty.
pub const PROTECTED_IN_FINAL: Find = |root, _| {
    let classes = LocalClasses::of(root);
    let mut hits = Vec::new();
    for visit in visits(root, &|k| k == "classDeclaration") {
        let wrapper = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| a.kind == "classBodyDeclaration" || a.kind == "typeDeclaration");
        if !wrapper.is_some_and(|w| modifier_words(w).iter().any(|m| m == "final")) {
            continue;
        }
        let members = members::body(visit.node)
            .map(members::members)
            .unwrap_or_default();
        for member in members {
            let words = modifier_words(member);
            if !words.iter().any(|m| m == "protected") {
                continue;
            }
            let found = declared_method(member).map_or(Protection::Free { overridden: false }, |method| protection(&classes, &visit.ancestors, visit.node, method));
            let annotated = words.iter().any(|m| m == "@Override" || m == "@java.lang.Override");
            match found {
                Protection::Free { overridden } if overridden || !annotated => hits.push(Hit::at(member.span)),
                Protection::Unproven if !annotated => hits.push(Hit { low: true, ..Hit::at(member.span) }),
                // An override keeps at least the access of the method it overrides.
                Protection::Required | Protection::Free { .. } | Protection::Unproven => {}
            }
        }
    }
    hits
};
