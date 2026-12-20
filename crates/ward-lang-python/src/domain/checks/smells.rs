//! Swallowed exceptions and empty `if` and `else` branches.
use super::helpers::of_kinds;
use super::support::Hit;
use crate::domain::fstring::{is_f_string, names};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves};

/// The types that catch every error: a handler for one of them that only leaves drops failures it
/// never named. A handler for a named type that returns a fallback is the handling of that case.
const BROAD: &[&str] = &["BaseException", "Exception"];

/// A bare `except` or an `except` of `Exception` or `BaseException` whose body is only a `return`,
/// `continue` or `break` and does not read the exception.
#[must_use]
pub fn swallowed_exception(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["try_stmt"]) {
        let kids = &visit.node.children;
        for (at, clause) in kids.iter().enumerate() {
            let body = kids.get(at + 2).filter(|b| b.kind == "block");
            let exit = body.and_then(|b| sole_exit(b));
            if let (true, Some(body), Some(exit)) = (clause.kind == "except_clause", body, exit)
                && catches_broadly(clause)
                && !reads_exception(clause, body)
            {
                found.push(Hit::with(clause.span, exit));
            }
        }
    }
    found
}

/// What the only statement of `body` does when it leaves the handler, if it is one of the three.
fn sole_exit(body: &SyntaxNode) -> Option<&'static str> {
    let only = sole_statement(body)?;
    let flow = only.children.iter().find(|c| c.kind == "flow_stmt")?;
    match flow.children.first()?.kind.as_str() {
        "return_stmt" => Some("returns"),
        "continue_stmt" => Some("continues"),
        "break_stmt" => Some("breaks"),
        _ => None,
    }
}

/// The type each comma-separated part of the clause names, by its last name; a part that calls
/// something, or names nothing as a bare `except` does, has no fixed name and gives an empty one.
fn caught_names(clause: &SyntaxNode) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut called = false;
    for leaf in leaves(clause).into_iter().skip(1) {
        let current = parts.len() - 1;
        match leaf.kind.as_str() {
            "'as'" => break,
            "','" => {
                parts.push(String::new());
                called = false;
            }
            "'('" if !parts[current].is_empty() => called = true,
            "NAME" if !called => leaf_text(leaf).clone_into(&mut parts[current]),
            _ => {}
        }
        if called {
            parts[current].clear();
        }
    }
    parts
}

fn catches_broadly(clause: &SyntaxNode) -> bool {
    let bare = leaves(clause).len() == 1;
    bare || caught_names(clause).iter().any(|p| BROAD.contains(&p.as_str()))
}

/// Whether the handler binds the exception and the body reads that name.
fn reads_exception(clause: &SyntaxNode, body: &SyntaxNode) -> bool {
    let kids = &clause.children;
    let Some(name) = kids
        .iter()
        .position(|c| c.kind == "'as'")
        .and_then(|at| kids.get(at + 1))
        .and_then(|n| first_name(n))
    else {
        return false;
    };
    leaves(body).into_iter().any(|leaf| {
        let token = leaf_text(leaf);
        (leaf.kind == "NAME" && token == name)
            || (leaf.kind == "STRING"
                && is_f_string(token)
                && names(&token.chars().collect::<Vec<_>>()).iter().any(|used| used.name == name))
    })
}

fn first_name(node: &SyntaxNode) -> Option<&str> {
    leaves(node).into_iter().find(|l| l.kind == "NAME").map(leaf_text)
}

/// An `if` or `elif` branch whose whole body is `pass` or `...`, other than the body of an
/// `if TYPE_CHECKING:`, which has its own rule.
#[must_use]
pub fn empty_if_block(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["if_stmt"]) {
        let kids = &visit.node.children;
        for (at, keyword) in kids.iter().enumerate() {
            let branch = matches!(keyword.kind.as_str(), "'if'" | "'elif'");
            let body = kids.get(at + 3).filter(|b| b.kind == "block");
            let empty = body.is_some_and(|b| is_empty_body(b));
            let guard = kids.get(at + 1).is_some_and(is_type_checking);
            if branch && empty && !guard {
                found.push(Hit::at(keyword.span));
            }
        }
    }
    found
}

/// An `else` branch of an `if`, `for`, `while` or `try` whose whole body is `pass` or `...`.
#[must_use]
pub fn empty_else_block(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["if_stmt", "for_stmt", "while_stmt", "try_stmt"]) {
        let kids = &visit.node.children;
        for (at, keyword) in kids.iter().enumerate() {
            let body = kids.get(at + 2).filter(|b| b.kind == "block");
            if keyword.kind == "'else'" && body.is_some_and(|b| is_empty_body(b)) {
                found.push(Hit::at(keyword.span));
            }
        }
    }
    found
}

/// Whether `block` holds one statement, `pass` or `...`.
fn is_empty_body(block: &SyntaxNode) -> bool {
    let Some(mut node) = sole_statement(block) else { return false };
    while node.children.len() == 1 {
        node = &node.children[0];
    }
    matches!(node.kind.as_str(), "'pass'" | "'...'")
}

/// The one statement of `block`, a `simple_stmt` or a compound statement, or none when the block
/// has none or several.
fn sole_statement(block: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut found = Vec::new();
    collect_statements(block, &mut found);
    match found.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

fn collect_statements<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    for child in &node.children {
        match child.kind.as_str() {
            "stmt" | "simple_stmts" => collect_statements(child, found),
            "simple_stmt" | "compound_stmt" => found.push(child),
            _ => {}
        }
    }
}

/// `TYPE_CHECKING` or `typing.TYPE_CHECKING` as the whole condition.
fn is_type_checking(condition: &SyntaxNode) -> bool {
    let tokens: Vec<&str> = leaves(condition).into_iter().map(leaf_text).collect();
    matches!(tokens.as_slice(), ["TYPE_CHECKING"] | ["typing", ".", "TYPE_CHECKING"])
}

#[cfg(test)]
mod tests {
    use super::{empty_else_block, empty_if_block, swallowed_exception};
    use crate::domain::checks::support::{Find, Hit};
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::python::PythonFrontend;

    fn run(find: Find, source: &str) -> Vec<Hit> {
        let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit");
        let tree = PythonFrontend.parse(&unit).tree;
        find(&tree, &unit)
    }

    fn values(source: &str) -> Vec<String> {
        run(swallowed_exception, source).into_iter().map(|hit| hit.value).collect()
    }

    #[test]
    fn a_handler_says_how_it_leaves() {
        let source = "for x in y:\n    try:\n        f()\n    except Exception:\n        continue\n    except BaseException:\n        break\n    except:\n        return 1\n";
        assert_eq!(values(source), ["continues", "breaks", "returns"]);
    }

    #[test]
    fn only_broad_catches_are_reported_and_named_types_are_not() {
        assert_eq!(values("try:\n    f()\nexcept:\n    return 1\n").len(), 1);
        assert_eq!(values("try:\n    f()\nexcept (KeyError, builtins.Exception):\n    return 1\n").len(), 1);
        assert!(values("try:\n    f()\nexcept errors():\n    return 1\n").is_empty());
        assert!(values("try:\n    f()\nexcept (KeyError, OSError):\n    return 1\n").is_empty());
        assert!(values("try:\n    f()\nexcept User.DoesNotExist:\n    return None\n").is_empty());
    }

    #[test]
    fn the_bound_name_read_in_the_value_or_an_f_string_is_not_swallowed() {
        assert!(values("try:\n    f()\nexcept Exception as e:\n    return g(e)\n").is_empty());
        assert!(values("try:\n    f()\nexcept Exception as e:\n    return f\"{e}\"\n").is_empty());
        assert_eq!(values("try:\n    f()\nexcept Exception as e:\n    return \"e\"\n").len(), 1);
    }

    #[test]
    fn a_handler_with_two_statements_is_not_this_rule() {
        assert!(values("try:\n    f()\nexcept Exception:\n    x = 1\n    return x\n").is_empty());
    }

    #[test]
    fn an_empty_branch_is_found_by_its_keyword() {
        let hits = run(empty_if_block, "if a:\n    pass\nelif b:\n    ...\nelse:\n    f()\n");
        let lines: Vec<usize> = hits.iter().map(|hit| hit.span.start_line()).collect();
        assert_eq!(lines, [1, 3]);
        assert!(run(empty_if_block, "if TYPE_CHECKING:\n    pass\n").is_empty());
        assert!(run(empty_if_block, "if typing.TYPE_CHECKING:\n    pass\n").is_empty());
        assert_eq!(run(empty_if_block, "if x.TYPE_CHECKING:\n    pass\n").len(), 1);
    }

    #[test]
    fn an_empty_else_is_found_after_if_for_while_and_try() {
        let source = "if a:\n    f()\nelse:\n    pass\nfor i in j:\n    f()\nelse:\n    ...\nwhile a:\n    f()\nelse:\n    pass\ntry:\n    f()\nexcept E:\n    g()\nelse:\n    pass\n";
        assert_eq!(run(empty_else_block, source).len(), 4);
        assert!(run(empty_else_block, "if a:\n    pass\nelse:\n    f()\n").is_empty());
    }
}
