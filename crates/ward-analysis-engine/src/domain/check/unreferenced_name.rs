//! Reports an import whose last name no token of the file (or a doc-comment reference) uses.
use super::{COMMENT_KIND, RuleCheck, leaves, text, visits};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

// A pattern that fails to compile is `None` and matches nothing; `the_patterns_compile` guards them.
static JAVADOC_REFERENCE: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new(r"(?:\{@(?:link|linkplain|value)|@see|@throws|@exception)\s+((?:[\w.$]+)?(?:#[\w$]+(?:\([^)]*\))?)?)").ok());
static KDOC_REFERENCE: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(r"\[([\w.$]+)]").ok());
/// The operator and delegate names Kotlin calls without naming them.
static CONVENTION_NAME: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(
        "getValue|setValue|provideDelegate|component\\d+|plus|minus|times|div|rem|mod|rangeTo|rangeUntil|unaryPlus|unaryMinus|not|inc|dec|get|set|contains|invoke|iterator|hasNext|next|compareTo|equals|assign|plusAssign|minusAssign|timesAssign|divAssign|remAssign",
    )
    .ok()
});

/// The name a leaf of a tree can use: none for a comment or the text of a string, and the name
/// after the dollar sign for a `$name` of a Kotlin string template.
#[must_use]
pub fn code_name(leaf: &SyntaxNode) -> Option<&str> {
    let text = leaf.fields.get("text")?;
    match leaf.kind.as_str() {
        COMMENT_KIND | "LineStrText" | "LineStrEscapedChar" | "MultiLineStrText" | "MultiLineStrEscapedChar" | "MultiLineStringQuote" => None,
        "LineStrRef" | "MultiLineStrRef" => Some(text.trim_start_matches('$')),
        // Kotlin's lexer reads an annotation such as @Test as one token.
        _ => Some(text.strip_prefix('@').unwrap_or(text)),
    }
}

/// The check, for the Java grammar or (with `kotlin`) the Kotlin one.
pub struct UnreferencedNameCheck {
    /// The message; `{value}` is the imported name.
    pub message: String,
    /// Whether the tree is a Kotlin one.
    pub kotlin: bool,
}

impl UnreferencedNameCheck {
    fn import_kind(&self) -> &'static str {
        if self.kotlin { "importHeader" } else { "importDeclaration" }
    }

    fn name_kind(&self) -> &'static str {
        if self.kotlin { "simpleIdentifier" } else { "identifier" }
    }

    fn last_name(&self, import: &SyntaxNode) -> Option<String> {
        let names = visits(import, &|kind| kind == self.name_kind());
        names.iter().rfind(|visit| !std::ptr::eq(visit.node, import)).map(|visit| text(visit.node))
    }

    fn used(&self, root: &SyntaxNode) -> BTreeSet<String> {
        let mut tokens = Vec::new();
        self.collect_tokens(root, &mut tokens);
        let mut used = BTreeSet::new();
        let mut after_dot = false;
        for node in tokens {
            let text = node.fields.get("text").map_or("", String::as_str);
            if node.kind == COMMENT_KIND {
                self.doc_names(text, &mut used);
                continue;
            }
            if self.kotlin {
                used.extend(code_name(node).map(str::to_owned));
            } else if !after_dot {
                used.insert(text.to_owned());
            }
            after_dot = text == ".";
        }
        used
    }

    fn doc_names(&self, comment: &str, used: &mut BTreeSet<String>) {
        if !comment.starts_with("/**") {
            return;
        }
        add_references(JAVADOC_REFERENCE.as_ref(), comment, used);
        if self.kotlin {
            add_references(KDOC_REFERENCE.as_ref(), comment, used);
        }
    }

    fn collect_tokens<'a>(&self, node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
        if node.kind == self.import_kind() {
            // A comment after the last import can sit inside it; the import's own names are no use.
            out.extend(visits(node, &|kind| kind == COMMENT_KIND).into_iter().map(|visit| visit.node).filter(|found| !std::ptr::eq(*found, node)));
            return;
        }
        if node.children.is_empty() {
            out.push(node);
            return;
        }
        node.children.iter().for_each(|child| self.collect_tokens(child, out));
    }
}

fn add_references(pattern: Option<&JavaRegex>, comment: &str, used: &mut BTreeSet<String>) {
    let Some(pattern) = pattern else { return };
    for captures in pattern.captures_all(comment) {
        used.extend(captures.text(1).split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map(str::to_owned));
    }
}

impl RuleCheck for UnreferencedNameCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let used = self.used(root);
        visits(root, &|kind| kind == self.import_kind())
            .into_iter()
            .filter_map(|visit| {
                let name = self.last_name(visit.node)?;
                let star = leaves(visit.node).iter().any(|leaf| leaf.fields.get("text").is_some_and(|t| t == "*"));
                let convention = self.kotlin && CONVENTION_NAME.as_ref().is_some_and(|pattern| pattern.is_whole_match(&name));
                (!used.contains(&name) && !star && !convention).then(|| RuleMatch::at(visit.node.span, self.message.replace("{value}", &name).replace("{max}", "")))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, Span};

    #[test]
    fn the_patterns_compile() {
        assert!(JAVADOC_REFERENCE.is_some() && KDOC_REFERENCE.is_some() && CONVENTION_NAME.is_some());
    }

    fn at(line: usize) -> Span {
        Span::new(line, 1, line, 2, 0, 1).expect("span")
    }

    fn token(kind: &str, text: &str, line: usize) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), at(line));
        node.fields.insert("text", text.to_owned());
        node
    }

    fn branch(kind: &str, line: usize, children: Vec<SyntaxNode>) -> SyntaxNode {
        SyntaxNode { children: children.into(), ..SyntaxNode::leaf(kind.to_owned(), at(line)) }
    }

    fn name(text: &str, line: usize) -> SyntaxNode {
        branch("simpleIdentifier", line, vec![token("Identifier", text, line)])
    }

    /// `import demo.<last>` on `line`.
    fn import(last: &str, line: usize) -> SyntaxNode {
        let path = if last == "*" {
            vec![name("demo", line), token("DOT", ".", line), token("MULT", "*", line)]
        } else {
            vec![name("demo", line), token("DOT", ".", line), name(last, line)]
        };
        branch("importHeader", line, vec![token("IMPORT", "import", line), branch("identifier", line, path)])
    }

    #[test]
    fn the_kotlin_dialect_counts_names_after_a_dot_annotations_kdoc_and_conventions() {
        let tree = branch(
            "kotlinFile",
            1,
            vec![
                import("Used", 1),
                import("Unused", 2),
                import("getValue", 3),
                import("*", 4),
                import("Documented", 5),
                import("Test", 6),
                token(COMMENT_KIND, "/** Reads [Documented]. */", 7),
                token("AT_PRE_WS", "@Test", 8),
                token("Identifier", "holder", 9),
                token("DOT", ".", 9),
                token("Identifier", "Used", 9),
            ],
        );
        let unit = SourceUnit::new("a.kt", AnalysisLanguage::Kotlin, "x").expect("unit");
        let check = UnreferencedNameCheck { message: "import of '{value}' is never used".to_owned(), kotlin: true };
        let found: Vec<(usize, String)> = check.matches(&tree, &unit).into_iter().map(|hit| (hit.span.map_or(0, |span| span.start_line()), hit.message)).collect();
        assert_eq!(found, [(2, "import of 'Unused' is never used".to_owned())]);
    }
}
