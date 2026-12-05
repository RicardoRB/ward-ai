//! Reports an import whose last name no token of the file (or a doc-comment reference) uses.
use super::{COMMENT_KIND, RuleCheck, leaves, text, visits};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

static JAVADOC_REFERENCE: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new(r"(?:\{@(?:link|linkplain|value)|@see|@throws|@exception)\s+([\w.$]+)").expect("valid pattern"));
static KDOC_REFERENCE: LazyLock<JavaRegex> = LazyLock::new(|| JavaRegex::new(r"\[([\w.$]+)]").expect("valid pattern"));
/// The operator and delegate names Kotlin calls without naming them.
static CONVENTION_NAME: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new(
        "getValue|setValue|provideDelegate|component\\d+|plus|minus|times|div|rem|mod|rangeTo|rangeUntil|unaryPlus|unaryMinus|not|inc|dec|get|set|contains|invoke|iterator|hasNext|next|compareTo|equals|plusAssign|minusAssign|timesAssign|divAssign|remAssign",
    )
    .expect("valid pattern")
});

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
            if self.kotlin || !after_dot {
                // Kotlin's lexer reads an annotation such as @Test as one token.
                used.insert(text.strip_prefix('@').unwrap_or(text).to_owned());
            }
            after_dot = text == ".";
        }
        used
    }

    fn doc_names(&self, comment: &str, used: &mut BTreeSet<String>) {
        if !comment.starts_with("/**") {
            return;
        }
        add_references(&JAVADOC_REFERENCE, comment, used);
        if self.kotlin {
            add_references(&KDOC_REFERENCE, comment, used);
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

fn add_references(pattern: &JavaRegex, comment: &str, used: &mut BTreeSet<String>) {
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
                let convention = self.kotlin && CONVENTION_NAME.is_whole_match(&name);
                (!used.contains(&name) && !star && !convention).then(|| RuleMatch::at(visit.node.span, self.message.replace("{value}", &name).replace("{max}", "")))
            })
            .collect()
    }
}
