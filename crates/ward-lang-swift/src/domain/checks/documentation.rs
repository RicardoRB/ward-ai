//! Checks of initializer grouping, import order and documentation comments, as the shared
//! `ConstructorGroupCheck`, `ImportSortCheck`, `JavadocMethodCheck` and `DocSummaryCheck` of 0.12.x
//! find them; only Swift rules use them. The patterns spell out Java's ASCII `\s` and `\w`.
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, previous_siblings, text, visits};

const SPACE: &str = r"[ \t\n\x0B\f\r]";

/// The pattern, or none if it does not compile (the constants do).
fn compile(pattern: &str) -> Option<Regex> {
    let ascii = pattern.replace(r"\s", SPACE).replace(r"\w", "[A-Za-z0-9_]");
    Regex::new(&ascii).ok()
}

fn hit(pattern: Option<&Regex>, text: &str) -> bool {
    pattern.is_some_and(|pattern| pattern.is_match(text))
}

static INITIALIZER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    compile(r"^(@\w+(\([^)]*\))?)*(public|open|internal|fileprivate|private|required|convenience|override|final)*init[?!]?\(")
});
static SENTENCE_END: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r#"[.!?]([\s`*_)"']|$)"#));
static PARAGRAPH_END: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"^([-+>#]|\* ).*$"));
static DOC_PREFIX: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"^(///|/\*\*|\*/|\*)"));

/// `swift-constructor-group`: an initializer of a type body that comes after another member that
/// follows an earlier initializer.
#[must_use]
pub fn constructor_group(root: &SyntaxNode) -> Vec<(Span, String)> {
    let bodies = visits(root, &|kind| matches!(kind, "class_body" | "struct_body" | "extension_body" | "protocol_body"));
    let mut found = Vec::new();
    for body in bodies {
        let (mut initialized, mut left_group) = (false, false);
        // a comment between two initializers is not a member that ends their group
        for member in body.node.children.iter().filter(|member| member.kind != COMMENT_KIND) {
            let initializer = hit(INITIALIZER.as_ref(), &text(member));
            if initializer && left_group {
                found.push((member.span, "init".to_owned()));
            }
            if initializer {
                initialized = true;
            } else if initialized {
                left_group = true;
            }
        }
    }
    found
}

/// `swift-import-sort`: an import whose module sorts before the previous import of the same
/// conditional-compilation branch. The `@testable` imports are a group of their own.
#[must_use]
pub fn import_sort(root: &SyntaxNode) -> Vec<(Span, String)> {
    let mut found = Vec::new();
    let mut previous: BTreeMap<bool, (String, Option<usize>)> = BTreeMap::new();
    for visit in visits(root, &|kind| kind == "import_declaration") {
        let whole = text(visit.node);
        let testable = whole.starts_with("@testable");
        let name = whole.find("import").map_or(whole.as_str(), |at| &whole[at + "import".len()..]).to_owned();
        let branch = visit.ancestors.iter().rev().find(|a| a.kind.ends_with("_directive_clause")).map(|a| a.span.start_offset());
        if previous.get(&testable).is_some_and(|(before, before_branch)| *before_branch == branch && utf16_less(&name, before)) {
            found.push((visit.node.span, name.clone()));
        }
        previous.insert(testable, (name, branch));
    }
    found
}

/// Java's `String.compareTo`: by UTF-16 code unit.
fn utf16_less(left: &str, right: &str) -> bool {
    left.encode_utf16().lt(right.encode_utf16())
}

/// `swift-javadoc-method`: a documented function whose documentation lacks a `- Parameter`,
/// `- Returns:` or `- Throws:` tag its signature needs; the value is the missing tag.
#[must_use]
pub fn javadoc_method(root: &SyntaxNode) -> Vec<(Span, String)> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "function_declaration") {
        let mut comments: Vec<&SyntaxNode> = previous_siblings(&visit, &BTreeSet::new()).into_iter().take_while(|s| is_doc(s)).collect();
        if comments.is_empty() {
            continue;
        }
        comments.reverse();
        let comment = lines(&comments).join("\n");
        for signature in visit.node.children.iter().filter(|child| child.kind == "function_signature") {
            found.extend(missing_tags(signature, &comment, is_operator(visit.node)).into_iter().map(|tag| (visit.node.span, tag)));
        }
    }
    found
}

/// Whether the function is an operator, whose operands (`lhs`, `rhs`) need no parameter tags.
fn is_operator(function: &SyntaxNode) -> bool {
    function.children.iter().any(|child| child.kind == "function_name" && child.children.iter().any(|name| name.kind == "operator_"))
}

fn missing_tags(signature: &SyntaxNode, comment: &str, operator: bool) -> Vec<String> {
    let parameters = visits(signature, &|kind| kind == "parameter")
        .into_iter()
        .flat_map(|parameter| parameter.node.children.iter().filter(|c| c.kind == "local_parameter_name").map(text).collect::<Vec<_>>())
        .filter(|name| !operator && !has_parameter(comment, name))
        .map(|name| format!("- Parameter {name}:"));
    let mut missing: Vec<String> = parameters.collect();
    for (kind, tag) in [("function_result", "Returns"), ("throws_clause", "Throws")] {
        // A `throws` inside a parameter or the result type belongs to a function type, not to the function.
        let own = visits(signature, &|k| k == kind)
            .iter()
            .any(|visit| !visit.ancestors.iter().any(|a| matches!(a.kind.as_str(), "parameter" | "function_type" | "function_result")));
        let rethrows = kind == "throws_clause" && signature.children.iter().any(|child| child.kind == "'rethrows'");
        if (own || rethrows) && !has_tag(comment, tag) {
            missing.push(format!("- {tag}:"));
        }
    }
    missing
}

fn has_parameter(comment: &str, name: &str) -> bool {
    let quoted = regex::escape(name);
    has_tag(comment, &format!(r"Parameter\s*{quoted}")) || (has_tag(comment, "Parameters") && has_tag(comment, &quoted))
}

fn has_tag(comment: &str, tag: &str) -> bool {
    hit(compile(&format!(r"(?i)-\s*{tag}\s*:")).as_ref(), comment)
}

/// `swift-doc-summary`: a run of documentation comments whose first paragraph does not end a
/// sentence.
#[must_use]
pub fn doc_summary(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    collect_runs(root, &mut found);
    found
}

fn collect_runs(node: &SyntaxNode, found: &mut Vec<Span>) {
    let mut run: Vec<&SyntaxNode> = Vec::new();
    for child in &node.children {
        if is_doc(child) {
            run.push(child);
        } else {
            check_run(&run, found);
            run.clear();
            collect_runs(child, found);
        }
    }
    check_run(&run, found);
}

fn check_run(run: &[&SyntaxNode], found: &mut Vec<Span>) {
    let Some(first) = run.first() else {
        return;
    };
    let summary = summary(&lines(run));
    if !summary.is_empty() && !hit(SENTENCE_END.as_ref(), &summary) {
        found.push(first.span);
    }
}

fn summary(lines: &[String]) -> String {
    let mut summary = String::new();
    for line in lines {
        let ends = line.is_empty() || hit(PARAGRAPH_END.as_ref(), line);
        if ends && !summary.is_empty() {
            break;
        }
        if !ends {
            summary.push_str(line);
            summary.push(' ');
        }
    }
    summary.trim().to_owned()
}

fn is_doc(node: &SyntaxNode) -> bool {
    let text = node.fields.get("text").map_or("", String::as_str);
    node.kind == COMMENT_KIND && (text.starts_with("///") || text.starts_with("/**"))
}

/// The lines of the comments with their markers taken off (`DocComments.lines`).
fn lines(comments: &[&SyntaxNode]) -> Vec<String> {
    comments
        .iter()
        .flat_map(|comment| comment.fields.get("text").map_or("", String::as_str).split('\n'))
        .map(|line| {
            let line = line.trim();
            let rest = DOC_PREFIX.as_ref().and_then(|prefix| prefix.find(line)).map_or(line, |marker| &line[marker.end()..]);
            rest.replace("*/", "").trim().to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_ends_at_the_first_blank_or_list_line() {
        let lines: Vec<String> = ["Does a thing", "well.", "", "More."].map(str::to_owned).to_vec();
        assert_eq!(summary(&lines), "Does a thing well.");
        assert!(hit(SENTENCE_END.as_ref(), "Done."));
        assert!(!hit(SENTENCE_END.as_ref(), "Done"));
    }

    #[test]
    fn tags_and_imports_compare_like_java() {
        assert!(has_tag("- Parameter x: the x", r"Parameter\s*x"));
        assert!(has_parameter("- Parameters:\n  - x: the x", "x"));
        assert!(!has_tag("Returns the x", "Returns"));
        assert!(has_tag("- returns: the x", "Returns") && has_parameter("- parameter x: the x", "x"));
        assert!(utf16_less("Alpha", "Beta") && !utf16_less("b", "B"));
    }
}
