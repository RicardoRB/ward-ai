//! Java checks on the braces, bodies and lines of statements.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const STATEMENT: &str = "statement";
const BLOCK: &str = "block";
const IF: &str = "'if'";
const ELSE: &str = "'else'";
const SEMICOLON: &str = "';'";

fn first_kind(node: &SyntaxNode) -> Option<&str> {
    node.children.first().map(|c| c.kind.as_str())
}

fn needs_braces(keyword: &str, body: &SyntaxNode, allow_empty_loop: bool) -> bool {
    if first_kind(body) == Some(BLOCK) || (keyword == ELSE && first_kind(body) == Some(IF)) {
        return false;
    }
    let empty = body.children.len() == 1 && first_kind(body) == Some(SEMICOLON);
    !(allow_empty_loop && empty && keyword != IF && keyword != ELSE)
}

fn unbraced(statement: &SyntaxNode, allow_empty_loop: bool) -> Vec<&SyntaxNode> {
    const KEYWORDS: [&str; 5] = [IF, ELSE, "'for'", "'while'", "'do'"];
    let parts = &statement.children;
    if !first_kind(statement).is_some_and(|k| KEYWORDS.contains(&k)) {
        return Vec::new();
    }
    let mut keyword = &parts[0];
    let mut found = Vec::new();
    for part in &parts[1..] {
        if part.kind == ELSE {
            keyword = part;
        } else if part.kind == STATEMENT && needs_braces(&keyword.kind, part, allow_empty_loop) {
            found.push(keyword);
        }
    }
    found
}

/// The keyword of an `if`, `else`, `for`, `while` or `do` whose body is not a block.
pub fn need_braces(allow_empty_loop: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .flat_map(|visit| unbraced(visit.node, allow_empty_loop))
            .map(|keyword| Hit::at(keyword.span))
            .collect()
    })
}

/// A block that stands alone in a block.
pub fn avoid_nested_blocks(allow_in_switch_case: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == BLOCK)
            .into_iter()
            .filter(|v| {
                let up = &v.ancestors;
                up.len() >= 2 && nested(up) && !(allow_in_switch_case && only_in_case(up))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn nested(up: &[&SyntaxNode]) -> bool {
    let parent = up[up.len() - 1];
    parent.kind == STATEMENT
        && parent.children.len() == 1
        && up[up.len() - 2].kind == "blockStatement"
}

fn only_in_case(up: &[&SyntaxNode]) -> bool {
    const GROUP_DEPTH: usize = 3;
    up.len() >= GROUP_DEPTH
        && up[up.len() - GROUP_DEPTH].kind == "switchBlockStatementGroup"
        && up[up.len() - GROUP_DEPTH]
            .children
            .iter()
            .filter(|c| c.kind == "blockStatement")
            .count()
            == 1
}

fn slice<'a>(span: &Span, source: &'a str) -> &'a str {
    span.byte_range(source).map_or("", |range| &source[range])
}

fn body_blocks(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    const KEYWORDS: [&str; 5] = [IF, "'while'", "'for'", "'do'", "'try'"];
    let direct = |c: &'_ SyntaxNode| c.kind == BLOCK;
    if node.kind == STATEMENT && first_kind(node).is_some_and(|k| KEYWORDS.contains(&k)) {
        return node
            .children
            .iter()
            .filter_map(|child| {
                let inner = if child.kind == STATEMENT {
                    child.children.first()
                } else {
                    Some(child)
                };
                inner.filter(|c| direct(c))
            })
            .collect();
    }
    if node.kind == "finallyBlock" || node.kind == "classBodyDeclaration" {
        return node.children.iter().filter(|c| direct(c)).collect();
    }
    Vec::new()
}

/// An empty block of a statement, `finally` or initializer; with `text_allowed`, a comment fills it.
pub fn empty_block(text_allowed: bool) -> FindBoxed {
    Box::new(move |root, unit| {
        let mut nodes = vec![root];
        nodes.extend(all_descendants(root));
        nodes
            .into_iter()
            .flat_map(body_blocks)
            .filter(|block| !block.children.iter().any(|c| c.kind == "blockStatement"))
            .filter(|block| {
                let inner = slice(&block.span, unit.text());
                !text_allowed || !(inner.contains("//") || inner.contains("/*"))
            })
            .map(|block| Hit::at(block.span))
            .collect()
    })
}

/// The body of each declaration of kind `owner` (a method or a constructor) that holds no
/// statement and no comment.
pub fn uncommented_empty_body(owner: String) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == owner)
            .into_iter()
            .filter_map(|visit| declaration_block(visit.node))
            .filter(|block| block.children.iter().all(|c| c.kind.starts_with('\'')))
            .map(|block| Hit::at(block.span))
            .collect()
    })
}

fn declaration_block(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    declaration
        .children
        .iter()
        .find_map(|child| match child.kind.as_str() {
            BLOCK => Some(child),
            "methodBody" => child.children.iter().find(|c| c.kind == BLOCK),
            _ => None,
        })
}

fn first_comment(inner: &str) -> Option<&str> {
    let line = inner.find("//");
    let block = inner.find("/*");
    match (line, block) {
        (None, None) => None,
        (Some(at), other) if other.is_none_or(|b| at < b) => {
            let rest = &inner[at + 2..];
            Some(rest.find('\n').map_or(rest, |stop| &rest[..stop]).trim())
        }
        (_, Some(at)) => {
            let rest = &inner[at + 2..];
            Some(rest.find("*/").map_or(rest, |stop| &rest[..stop]).trim())
        }
        _ => None,
    }
}

fn inner_text<'a>(block: &SyntaxNode, source: &'a str) -> &'a str {
    let whole = slice(&block.span, source);
    whole.get(1..whole.len().saturating_sub(1)).unwrap_or("")
}

/// A `catch` with an empty block, unless a comment matching `comment` or the variable name excuses it.
pub fn empty_catch(comment: JavaRegex, variable: JavaRegex) -> FindBoxed {
    Box::new(move |root, unit| {
        visits(root, &|k| k == "catchClause")
            .into_iter()
            .map(|v| v.node)
            .filter(|clause| {
                let Some(block) = clause.children.last().filter(|b| b.kind == BLOCK) else {
                    return false;
                };
                let empty = !block.children.iter().any(|c| c.kind == "blockStatement");
                let excused = first_comment(inner_text(block, unit.text()))
                    .is_some_and(|c| comment.is_match(c));
                let exempt = clause
                    .children
                    .iter()
                    .find(|c| c.kind == "identifier")
                    .is_some_and(|name| variable.is_match(&text(name)));
                empty && !excused && !exempt
            })
            .map(|clause| Hit::at(clause.span))
            .collect()
    })
}

fn terminators<'a>(
    node: &'a SyntaxNode,
    in_resources: bool,
    treat_resources: bool,
    out: &mut Vec<&'a SyntaxNode>,
) {
    match node.kind.as_str() {
        "forControl" => {}
        "resource" => {
            if treat_resources {
                out.push(node);
            }
        }
        SEMICOLON => {
            if !in_resources {
                out.push(node);
            }
        }
        // an empty statement (a stray `;`) is no statement
        _ if matches!(node.children.as_slice(), [only] if only.kind == SEMICOLON) => {}
        "lambdaExpression" => {
            // the only statement of a lambda body belongs to the line of the statement around it
            let mut inner = Vec::new();
            for child in &node.children {
                terminators(child, in_resources, treat_resources, &mut inner);
            }
            if inner.len() > 1 {
                out.extend(inner);
            }
        }
        kind => {
            let resources = in_resources || matches!(kind, "resourceSpecification" | "resources");
            let members = matches!(
                kind,
                "classBodyDeclaration" | "interfaceBodyDeclaration" | "enumBodyDeclarations"
            );
            for child in node
                .children
                .iter()
                .filter(|c| !(members && c.kind == SEMICOLON))
            {
                terminators(child, resources, treat_resources, out);
            }
        }
    }
}

/// A statement that ends on the line where the previous one ended.
pub fn one_statement_per_line(treat_resources: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut ends = Vec::new();
        terminators(root, false, treat_resources, &mut ends);
        let mut previous = None;
        let mut hits = Vec::new();
        for end in ends {
            let line = end.span.end_line();
            if previous == Some(line) {
                hits.push(Hit::at(end.span));
            }
            previous = Some(line);
        }
        hits
    })
}
