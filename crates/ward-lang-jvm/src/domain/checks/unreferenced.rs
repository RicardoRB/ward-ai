//! The import that no name of the file refers to, in Java and Kotlin.
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, leaves, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const JAVADOC_REFERENCE: &str =
    "(?:\\{@(?:link|linkplain|value)|@see|@throws|@exception)\\s+([\\w.$]+)";
const KDOC_REFERENCE: &str = "\\[([\\w.$]+)]";
const CONVENTION_NAME: &str = "getValue|setValue|provideDelegate|component\\d+|plus|minus|times|div\
    |rem|mod|rangeTo|rangeUntil|unaryPlus|unaryMinus|not|inc|dec|get|set|contains|invoke|iterator\
    |hasNext|next|compareTo|equals|plusAssign|minusAssign|timesAssign|divAssign|remAssign";

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).expect("a valid built-in pattern")
}

fn token_text(node: &SyntaxNode) -> String {
    node.fields.get("text").cloned().unwrap_or_default()
}

/// An import whose last name no token, doc comment reference or annotation of the file uses;
/// `{value}` is the name. Kotlin also spares the names an operator convention looks up.
pub fn unreferenced_name(kotlin: bool) -> FindBoxed {
    let import_kind = if kotlin { "importHeader" } else { "importDeclaration" };
    let name_kind = if kotlin { "simpleIdentifier" } else { "identifier" };
    Box::new(move |root, _| {
        let used = used_names(root, import_kind, kotlin);
        let convention = pattern(CONVENTION_NAME);
        visits(root, &|kind| kind == import_kind)
            .into_iter()
            .map(|visit| visit.node)
            .filter_map(|node| {
                let name = last_name(node, name_kind)?;
                let star = leaves(node).iter().any(|leaf| token_text(leaf) == "*");
                let spared = kotlin && convention.is_whole_match(&name);
                (!used.contains(&name) && !star && !spared).then(|| Hit::with(node.span, name))
            })
            .collect()
    })
}

fn last_name(import: &SyntaxNode, name_kind: &str) -> Option<String> {
    all_descendants(import)
        .into_iter()
        .rfind(|node| node.kind == name_kind)
        .map(|node| leaves(node).iter().map(|l| token_text(l)).collect())
}

fn used_names(root: &SyntaxNode, import_kind: &str, kotlin: bool) -> BTreeSet<String> {
    let mut tokens = Vec::new();
    collect_tokens(root, import_kind, &mut tokens);
    let mut used = BTreeSet::new();
    let mut after_dot = false;
    for node in tokens {
        let text = token_text(node);
        if node.kind == COMMENT_KIND {
            doc_names(&text, kotlin, &mut used);
            continue;
        }
        if kotlin || !after_dot {
            used.insert(text.strip_prefix('@').unwrap_or(&text).to_owned());
        }
        after_dot = text == ".";
    }
    used
}

fn doc_names(comment: &str, kotlin: bool, used: &mut BTreeSet<String>) {
    if !comment.starts_with("/**") {
        return;
    }
    let mut patterns = vec![pattern(JAVADOC_REFERENCE)];
    if kotlin {
        patterns.push(pattern(KDOC_REFERENCE));
    }
    for found in patterns.iter().flat_map(|p| p.captures_all(comment)) {
        let reference = found.text(1);
        used.extend(
            reference
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .filter(|word| !word.is_empty())
                .map(str::to_owned),
        );
    }
}

fn collect_tokens<'a>(node: &'a SyntaxNode, import_kind: &str, out: &mut Vec<&'a SyntaxNode>) {
    if node.kind == import_kind {
        out.extend(all_descendants(node).into_iter().filter(|d| d.kind == COMMENT_KIND));
    } else if node.children.is_empty() {
        out.push(node);
    } else {
        node.children
            .iter()
            .for_each(|child| collect_tokens(child, import_kind, out));
    }
}
