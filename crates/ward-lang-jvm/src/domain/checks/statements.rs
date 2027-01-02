//! Java checks on loops, parameters, conditions and throws clauses.
use crate::domain::tree_shapes::PARENTHESIZED_PARTS;
use super::shadowing::{declared_types, redefines};
use super::jnodes::{annotation_simple_name, annotation_texts, holder_modifiers, kid, kids};
use super::jsyntax::{annotations_of, assignment_target, assignments};
use super::members;
use crate::domain::checks::numbers::operand_types::Operands;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, spaced_text, text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const STATEMENT: &str = "statement";
const FOR_CONTROL: &str = "forControl";
const EXPRESSION: &str = "expression";
const CLASS: &str = "classDeclaration";
const EXTENDS: &str = "'extends'";
const DENY: &str = "deny";
const FIRST_ONLY: &str = "firstOnly";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// The loop variable of a `for` statement: its name, and whether it is an enhanced `for` variable.
fn loop_variable(statement: &SyntaxNode) -> Option<(String, bool)> {
    let control = kid(statement, FOR_CONTROL)?;
    if let Some(enhanced) = kid(control, "enhancedForControl") {
        let id = kid(enhanced, "variableDeclaratorId")?.children.first()?;
        return Some((text(id), true));
    }
    let declarator = all_descendants(control)
        .into_iter()
        .find(|n| n.kind == "variableDeclarator")?;
    let id = all_descendants(declarator)
        .into_iter()
        .find(|n| n.kind == "identifier")?;
    Some((text(id), false))
}

fn in_first_statement(body: &SyntaxNode, assignment: &SyntaxNode) -> bool {
    all_descendants(body)
        .into_iter()
        .find(|n| n.kind == "blockStatement")
        .is_some_and(|first| {
            all_descendants(first)
                .into_iter()
                .any(|n| std::ptr::eq(n, assignment))
        })
}

fn reassigned_in_loop(statement: &SyntaxNode, modes: (&str, &str)) -> Vec<Hit> {
    let Some((name, enhanced)) = loop_variable(statement) else {
        return Vec::new();
    };
    let mode = if enhanced { modes.1 } else { modes.0 };
    let Some(body) = statement
        .children
        .last()
        .filter(|_| mode == DENY || mode == FIRST_ONLY)
    else {
        return Vec::new();
    };
    assignments(body)
        .into_iter()
        .filter(|a| {
            assignment_target(a) == name && !(mode == FIRST_ONLY && in_first_statement(body, a))
        })
        .map(|a| Hit::with(a.span, name.clone()))
        .collect()
}

/// A loop variable that the loop body assigns; each mode is `allow`, `deny` or (for `for-each`) `firstOnly`.
pub fn avoid_reassigning_loop_variables(for_mode: String, foreach_mode: String) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .flat_map(|v| reassigned_in_loop(v.node, (&for_mode, &foreach_mode)))
            .collect()
    })
}

fn is_main(parameters: &SyntaxNode, owner: Option<&SyntaxNode>) -> bool {
    let named = owner.is_some_and(|m| {
        m.kind == members::METHOD
            && m.children
                .iter()
                .any(|c| c.kind == "identifier" && text(c) == "main")
    });
    named && all_descendants(parameters).iter().all(|n| n.kind != "','")
}

/// The last parameter of a method that is an array and could be varargs.
pub fn array_last_parameter() -> FindBoxed {
    let array = pattern("(?<!byte)\\[\\]\\w+$");
    Box::new(move |root, _| {
        visits(root, &|k| k == "formalParameters")
            .into_iter()
            .filter_map(|visit| {
                let last = all_descendants(visit.node)
                    .into_iter()
                    .rfind(|n| n.kind == "formalParameter")?;
                let owner = visit.parent();
                let overrides = visit
                    .ancestors
                    .iter()
                    .rev()
                    .find(|a| a.kind == "classBodyDeclaration")
                    .is_some_and(|holder| annotations_of(holder).contains("Override"));
                (array.is_match(&text(last)) && !is_main(visit.node, owner) && !overrides)
                    .then(|| Hit::with(last.span, spaced_text(last).replace(" [ ]", "[]")))
            })
            .collect()
    })
}

fn extended(type_node: &SyntaxNode) -> Option<String> {
    let at = type_node.children.iter().position(|c| c.kind == EXTENDS)?;
    type_node.children.get(at + 1).map(text)
}

const NEEDS_STUB: [&str; 4] = [
    "getParameter",
    "getCodeBase",
    "getDocumentBase",
    "getAppletContext",
];

fn needs_stub(call: &SyntaxNode) -> bool {
    kid(call, "identifier").is_some_and(|id| NEEDS_STUB.contains(&text(id).as_str()))
}

/// A call in an applet constructor that needs the applet stub, which is not set yet.
pub fn applet_constructor() -> FindBoxed {
    let applet = pattern("^(?:java\\.applet\\.|javax\\.swing\\.)?J?Applet$");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|v| extended(v.node).is_some_and(|name| applet.is_match(&name)))
            .flat_map(|v| {
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == members::CONSTRUCTOR)
                    .collect::<Vec<_>>()
            })
            .flat_map(all_descendants)
            .filter(|n| n.kind == "methodCall" && needs_stub(n))
            .map(|call| Hit::at(call.span))
            .collect()
    })
}

fn single(node: &SyntaxNode) -> Option<&SyntaxNode> {
    (node.children.len() == 1).then(|| &node.children[0])
}

fn parenthesized(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let primary = single(expression).filter(|_| expression.kind == EXPRESSION)?;
    (primary.kind == "primary" && primary.children.len() == PARENTHESIZED_PARTS).then(|| &primary.children[1])
}

fn unwrap(expression: &SyntaxNode) -> &SyntaxNode {
    let mut current = expression;
    while let Some(inner) = parenthesized(current) {
        current = inner;
    }
    current
}

fn literal_of(operand: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = unwrap(operand);
    let primary = single(inner).filter(|_| inner.kind == EXPRESSION)?;
    let literal = single(primary).filter(|_| primary.kind == "primary")?;
    (literal.kind == "literal").then_some(literal)
}

/// A literal operand of an `if` condition that is not in the ignored list.
pub fn if_literal(ignored: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|s| s.children.len() > 2 && s.children[0].kind == "'if'")
            .flat_map(|s| unwrap(&s.children[2]).children.iter().collect::<Vec<_>>())
            .filter_map(literal_of)
            .filter(|literal| {
                let written = text(literal);
                !matches!(written.as_str(), "null" | "true" | "false")
                    && !ignored.contains(&written)
                    && !ignored.contains(written.trim_end_matches(['l', 'L']))
            })
            .map(|literal| Hit::with(literal.span, text(literal)))
            .collect()
    })
}

const IGNORED_ANNOTATIONS: [&str; 14] = [
    "Override",
    "Test",
    "RepeatedTest",
    "ParameterizedTest",
    "TestFactory",
    "TestTemplate",
    "BeforeEach",
    "AfterEach",
    "BeforeAll",
    "AfterAll",
    "Before",
    "After",
    "BeforeClass",
    "AfterClass",
];

fn is_ignored_member(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rfind(|n| n.kind == members::MEMBER)
        .is_some_and(|member| {
            annotations_of(member)
                .iter()
                .any(|a| IGNORED_ANNOTATIONS.contains(&a.as_str()))
        })
}

/// A method or constructor that declares `Exception` in its throws clause.
pub fn throws_exception() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD || k == members::CONSTRUCTOR)
            .into_iter()
            .filter(|v| !is_ignored_member(&v.ancestors))
            .flat_map(|v| kids(v.node, "qualifiedNameList"))
            .filter(|list| {
                list.children
                    .iter()
                    .any(|c| matches!(text(c).as_str(), "Exception" | "java.lang.Exception"))
            })
            .map(|list| Hit::at(list.span))
            .collect()
    })
}

fn init_names(control: &SyntaxNode) -> BTreeSet<String> {
    kids(control, "forInit")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

fn updated_names(control: &SyntaxNode, write: &Builtin) -> Vec<String> {
    let Some(list) = control
        .children
        .last()
        .filter(|c| c.kind == "expressionList")
    else {
        return Vec::new();
    };
    text(list)
        .split(',')
        .filter_map(|part| {
            let found = write.captures(part)?;
            let name = if found.text(1).is_empty() {
                found.text(2)
            } else {
                found.text(1)
            };
            Some(name.to_owned())
        })
        .collect()
}

/// A `for` loop whose update changes the variable of an enclosing `for` loop.
pub fn jumbled_incrementer() -> FindBoxed {
    let write =
        pattern("^(?:(?:\\+\\+|--)(\\w+)|(\\w+)(?:\\+\\+|--|(?:[-+*/%&|^]|<<|>>>?)?=(?!=)))");
    Box::new(move |root, _| {
        visits(root, &|k| k == FOR_CONTROL)
            .into_iter()
            .filter_map(|visit| {
                let own = init_names(visit.node);
                let (loop_node, enclosing) = visit.ancestors.split_last()?;
                let outer: BTreeSet<String> = enclosing
                    .iter()
                    .flat_map(|a| kids(a, FOR_CONTROL))
                    .flat_map(init_names)
                    .collect();
                updated_names(visit.node, &write)
                    .iter()
                    .any(|name| outer.contains(name) && !own.contains(name))
                    .then(|| Hit::at(loop_node.span))
            })
            .collect()
    })
}

const NAME_SKIPPED: [&str; 5] = [
    "typeTypeOrVoid",
    "typeType",
    "typeParameters",
    "formalParameters",
    "annotation",
];

fn is_run_without_parameters(method: &SyntaxNode) -> bool {
    let skip: BTreeSet<String> = NAME_SKIPPED.iter().map(|s| (*s).to_owned()).collect();
    let name = first_descendant(method, "identifier", &skip);
    all_descendants(method)
        .iter()
        .all(|n| n.kind != "formalParameter")
        && name.is_some_and(|n| text(n) == "run")
}

/// A `run` method declared in a subclass of `Thread`.
pub fn overriding_thread_run() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .filter(|v| {
                is_run_without_parameters(v.node)
                    && v.ancestors
                        .iter()
                        .rfind(|n| n.kind == CLASS)
                        .and_then(|owner| extended(owner))
                        .is_some_and(|name| matches!(name.as_str(), "Thread" | "java.lang.Thread"))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

const ASSERT: &str = "'assert'";

pub(super) fn declares_modifier(ancestors: &[&SyntaxNode], modifier: &str) -> bool {
    ancestors
        .iter()
        .rfind(|n| n.kind == "typeDeclaration" || n.kind == members::MEMBER)
        .is_some_and(|wrapper| wrapper.children.iter().any(|c| text(c) == modifier))
}

fn parameter_names(callable: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(callable)
        .into_iter()
        .filter(|n| n.kind == "formalParameter")
        .flat_map(|p| kids(p, "variableDeclaratorId"))
        .map(text)
        .collect()
}

/// An `assert` in a public or protected method that reads one of its parameters.
pub fn assert_on_parameter() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .filter(|v| v.node.children.len() > 1 && v.node.children[0].kind == ASSERT)
            .filter(|v| {
                declares_modifier(&v.ancestors, "public")
                    || declares_modifier(&v.ancestors, "protected")
            })
            .filter(|v| {
                let callable = v
                    .ancestors
                    .iter()
                    .rfind(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR);
                callable.is_some_and(|callable| {
                    let names = parameter_names(callable);
                    all_descendants(&v.node.children[1])
                        .iter()
                        .any(|n| n.kind == "identifier" && names.contains(&text(n)))
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn type_identifier(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    if declaration.kind != "typeDeclaration" {
        return None;
    }
    let skip: BTreeSet<String> = ["classOrInterfaceModifier", "annotation"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    first_descendant(declaration, "identifier", &skip)
}

/// The last top-level type that should carry the file's name but does not.
pub fn outer_type_filename() -> FindBoxed {
    Box::new(|root, unit| {
        let path = unit.path();
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let Some(expected) = file.strip_suffix(".java") else {
            return Vec::new();
        };
        let types: Vec<&SyntaxNode> = root
            .children
            .iter()
            .filter(|t| type_identifier(t).is_some())
            .collect();
        let mut candidates = Vec::new();
        for (index, declaration) in types.iter().enumerate() {
            let public = declaration
                .children
                .iter()
                .any(|c| c.kind == "classOrInterfaceModifier" && text(c) == "public");
            if index == 0 || public {
                if type_identifier(declaration).is_some_and(|id| text(id) == expected) {
                    return Vec::new();
                }
                candidates.push(*declaration);
            }
        }
        candidates
            .last()
            .and_then(|wrong| type_identifier(wrong))
            .map(|id| Hit::with_limit(id.span, text(id), expected))
            .into_iter()
            .collect()
    })
}

/// A constant of `Modifier`.
static MODIFIER_NAME: LazyLock<Builtin> =
    LazyLock::new(|| pattern("(?:Modifier\\.)?([A-Z]+)"));

fn modifiers_in(annotation: &str) -> BTreeSet<String> {
    let rest = annotation.find('(').map_or("", |at| &annotation[at + 1..]);
    MODIFIER_NAME
        .captures_all(rest)
        .iter()
        .map(|c| c.text(1).to_lowercase())
        .collect()
}

fn required_modifiers_by_annotation(
    root: &SyntaxNode,
) -> std::collections::BTreeMap<String, BTreeSet<String>> {
    let mut required = std::collections::BTreeMap::new();
    for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
        let name = kid(visit.node, "identifier").map(text).unwrap_or_default();
        let Some(holder) = visit.ancestors.last() else {
            continue;
        };
        for written in annotation_texts(holder)
            .iter()
            .filter(|t| annotation_simple_name(t) == "RequiredModifiers")
        {
            required.insert(name.clone(), modifiers_in(written));
        }
    }
    required
}

/// A declaration with an annotation that requires modifiers it does not declare.
pub fn required_modifiers() -> FindBoxed {
    Box::new(|root, _| {
        let required = required_modifiers_by_annotation(root);
        if required.is_empty() {
            return Vec::new();
        }
        visits(root, &|k| k == members::MEMBER || k == "typeDeclaration")
            .into_iter()
            .filter(|v| {
                let held = holder_modifiers(v.node);
                annotation_texts(v.node)
                    .iter()
                    .filter_map(|a| required.get(annotation_simple_name(a)))
                    .any(|wanted| !wanted.iter().all(|w| held.contains(w)))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn open_parenthesis(node: &SyntaxNode) -> ward_analysis_api::domain::ir::Span {
    kids(node, "methodCall")
        .into_iter()
        .flat_map(|c| kids(c, "arguments"))
        .flat_map(|a| kids(a, "'('"))
        .map(|p| p.span)
        .next()
        .unwrap_or(node.span)
}

/// A call such as `value.equals("literal")`, which reads better as `"literal".equals(value)`.
pub fn equals_avoid_null(ignore_case: bool) -> FindBoxed {
    let call =
        pattern("(?s)[^\"]*\\.(equals|equalsIgnoreCase)\\((?:\"(?:[^\"\\\\]|\\\\.)*+\"\\+?)+\\)");
    Box::new(move |root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|n| n.children.iter().any(|c| c.kind == "'.'"))
            .filter(|n| {
                call.whole_captures(&text(n))
                    .is_some_and(|found| !(ignore_case && found.text(1) == "equalsIgnoreCase"))
            })
            .map(|n| Hit::at(open_parenthesis(n)))
            .collect()
    })
}

const CONTROLS: [&str; 4] = ["'if'", "'for'", "'while'", "'do'"];

fn before_body(children: &[SyntaxNode], index: usize) -> usize {
    let mut before = index.saturating_sub(1);
    while before > 0
        && !children[before].kind.starts_with('\'')
        && children[before].kind != STATEMENT
    {
        before -= 1;
    }
    before
}

fn allowed_body(children: &[SyntaxNode], index: usize, else_if: bool) -> bool {
    let parts = &children[index].children;
    let block = parts.first().is_some_and(|p| p.kind == "block");
    let chained = else_if
        && index > 0
        && children[before_body(children, index)].kind == "'else'"
        && parts.first().is_some_and(|p| p.kind == "'if'");
    block || chained
}

fn has_bare_body(node: &SyntaxNode) -> bool {
    let children = &node.children;
    let Some(first) = children
        .first()
        .filter(|f| CONTROLS.contains(&f.kind.as_str()))
    else {
        return false;
    };
    let else_if = first.kind == "'if'";
    (0..children.len())
        .any(|i| children[i].kind == STATEMENT && !allowed_body(children, i, else_if))
}

/// A control statement whose body is not a block.
pub fn control_body_braces() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|n| has_bare_body(n))
            .map(|n| Hit::at(n.span))
            .collect()
    })
}

fn escaped(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_alphanumeric() || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

fn volatile_names(root: &SyntaxNode) -> BTreeSet<String> {
    visits(root, &|k| k == "classBody")
        .into_iter()
        .flat_map(|v| {
            v.node
                .children
                .iter()
                .filter(|m| m.kind == members::MEMBER)
                .collect::<Vec<_>>()
        })
        .filter(|m| {
            m.children
                .iter()
                .any(|c| c.kind == "modifier" && text(c) == "volatile")
        })
        .flat_map(all_descendants)
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

/// An increment, decrement or compound assignment of a volatile field.
pub fn volatile_increment() -> FindBoxed {
    Box::new(|root, _| {
        let names = volatile_names(root);
        if names.is_empty() {
            return Vec::new();
        }
        let alternatives = names
            .iter()
            .map(|n| escaped(n))
            .collect::<Vec<_>>()
            .join("|");
        let update = pattern(&format!(
            "^(?:(?:this\\.)?(?:{alternatives})(?:\\+\\+|--|[-+*/]=)|(?:\\+\\+|--)(?:this\\.)?(?:{alternatives}))$"
        ));
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| update.is_whole_match(&text(v.node)) && !under_lock(&v.ancestors))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// Whether an enclosing block calls `lock()` on something before the statement and releases it
/// after. A read lock is shared, so it guards no update.
fn between_lock_calls(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.windows(2).any(|pair| {
        let [block, statement] = pair else { return false };
        if block.kind != "block" {
            return false;
        }
        let siblings: Vec<String> = block.children.iter().map(written_unqualified).collect();
        let Some(at) = block.children.iter().position(|child| std::ptr::eq(child, *statement)) else {
            return false;
        };
        siblings[..at].iter().enumerate().any(|(taken, earlier)| {
            let Some(key) = earlier.strip_suffix(".lock();").or_else(|| earlier.strip_suffix(".lockInterruptibly();")) else {
                return false;
            };
            let release = format!("{key}.unlock();");
            guards(ancestors, key)
                && !released_on_the_way(ancestors, block, &release)
                && !siblings[taken..at].contains(&release)
                && siblings[at..].iter().any(|later| *later == release || releases_in_finally(later, &release))
        })
    })
}

/// Whether the lock taken as `key` excludes other threads: no read lock, which is shared, and no
/// lock that the method itself creates.
fn guards(ancestors: &[&SyntaxNode], key: &str) -> bool {
    let shared = |written: &str| written.to_ascii_lowercase().contains("read");
    let method = ancestors.iter().rev().find(|a| a.kind == "methodDeclaration");
    let local = method.is_some_and(|method| {
        all_descendants(method)
            .iter()
            .any(|n| n.kind == "localVariableDeclaration" && all_descendants(n).iter().any(|id| id.kind == "variableDeclaratorId" && text(id) == key))
    });
    let stored = ancestors.first().is_some_and(|root| {
        all_descendants(root)
            .iter()
            .any(|n| n.kind == "variableDeclarator" && n.children.first().is_some_and(|id| text(id) == key) && n.children.last().is_some_and(|value| shared(&text(value))))
    });
    !shared(key) && !local && !stored && ancestors.first().is_some_and(|root| is_lock(root, key))
}

/// Whether `key` is a lock of `java.util.concurrent.locks`: the write lock of a pair, or a variable
/// declared as a lock.
fn is_lock(root: &SyntaxNode, key: &str) -> bool {
    let types = declared_types(root, key);
    key.ends_with(".writeLock()")
        || !types.is_empty()
        && types
            .iter()
            .all(|ty| matches!(ty.as_str(), "Lock" | "ReentrantLock" | "WriteLock") && !redefines(root, ty, &["java.util.concurrent.locks", "java.util.concurrent.locks.ReentrantReadWriteLock"]))
}

/// Whether a statement before the code, in a block below `block`, releases the lock again.
fn released_on_the_way(ancestors: &[&SyntaxNode], block: &SyntaxNode, release: &str) -> bool {
    ancestors
        .windows(2)
        .skip_while(|pair| !std::ptr::eq(pair[0], block))
        .skip(1)
        .filter(|pair| pair[0].kind == "block")
        .any(|pair| {
            pair[0]
                .children
                .iter()
                .take_while(|child| !std::ptr::eq(*child, pair[1]))
                .any(|child| written_unqualified(child) == release)
        })
}

fn written_unqualified(node: &SyntaxNode) -> String {
    let written = text(node);
    written.strip_prefix("this.").map(str::to_owned).unwrap_or(written)
}

fn releases_in_finally(written: &str, release: &str) -> bool {
    written.starts_with("try") && written.rfind("finally").is_some_and(|at| written[at..].contains(release))
}

/// Whether the code runs in a `synchronized` method or block, which makes the update atomic.
fn under_lock(ancestors: &[&SyntaxNode]) -> bool {
    let in_block = ancestors.iter().any(|a| {
        a.kind == "statement" && a.children.first().is_some_and(|c| c.kind == "'synchronized'")
    });
    in_block
        || between_lock_calls(ancestors)
        || ancestors
            .iter()
            .rposition(|a| a.kind == "methodDeclaration")
            .and_then(|at| ancestors[..at].iter().rev().find(|a| a.kind == "classBodyDeclaration"))
            .is_some_and(|member| holder_modifiers(member).iter().any(|m| m == "synchronized"))
}

const LOGICAL: [&str; 5] = ["'&&'", "'||'", "'&'", "'|'", "'^'"];
const SCOPES: [&str; 2] = ["lambdaExpression", "classBody"];

const BITWISE: [&str; 3] = ["'&'", "'|'", "'^'"];

/// The logical operators of an expression. An `&`, `|` or `^` over integers is not one.
fn operators(node: &SyntaxNode, operands: &Operands, argument: bool, bits: bool) -> usize {
    let bitwise = node.children.iter().any(|c| BITWISE.contains(&c.kind.as_str()));
    let grouping = node.kind == "primary" || kid(node, "primary").is_some();
    // In the argument of a call, bit operators over named constants combine flags.
    let mask = bitwise && (bits || operands.integer(node) || (argument && !operands.boolean(node) && operands.flags(node)));
    let bits = mask || (bits && grouping);
    let argument = argument || node.kind == "methodCall";
    node.children
        .iter()
        .map(|c| {
            usize::from(LOGICAL.contains(&c.kind.as_str()) && !(mask && BITWISE.contains(&c.kind.as_str())))
                + if SCOPES.contains(&c.kind.as_str()) {
                    0
                } else {
                    operators(c, operands, argument, bits)
                }
        })
        .sum()
}

fn is_chain(node: &SyntaxNode) -> bool {
    node.kind == EXPRESSION
        && node
            .children
            .iter()
            .any(|c| LOGICAL.contains(&c.kind.as_str()))
}

fn chains(node: &SyntaxNode, operands: &Operands, in_chain: bool, argument: bool, max: usize, found: &mut Vec<Hit>) {
    let chain = is_chain(node);
    if chain && !in_chain {
        let count = operators(node, operands, argument, false);
        if count > max {
            found.push(Hit::with(node.span, count.to_string()));
        }
    }
    let below = chain || (in_chain && !SCOPES.contains(&node.kind.as_str()));
    for child in &node.children {
        let passed = node.kind == "methodCall" || (argument && !SCOPES.contains(&node.kind.as_str()));
        chains(child, operands, below, passed, max, found);
    }
}

/// A chain of logical operators longer than the limit.
pub fn boolean_operators(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let mut found = Vec::new();
        chains(root, &Operands::of(root), false, false, max, &mut found);
        found
    })
}
