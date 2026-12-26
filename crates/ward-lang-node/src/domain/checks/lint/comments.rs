//! The checks of directive comments: `@ts-<directive>` comments, triple-slash references, and
//! files whose only content is comments, where a triple-slash directive counts as content.

use super::text::{COMMENT, first_code_line, java_length, java_trim, leaves, nodes_of, text_of};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::{Captures, JavaRegex};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The length of the delimiters of a block comment: `/*` and `*/`.
const BLOCK_DELIMITERS_LENGTH: usize = 4;

static PRAGMA: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("^//\\/?\\s*@ts-(check|nocheck)(.*)$")
});
static LINE: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("(?s)^/*\\s*@ts-(expect-error|ignore)(.*)$")
});
static BLOCK: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("^\\s*(?:/|\\*)*\\s*@ts-(expect-error|ignore)(.*)$")
});

/// The characters Java's `\R` breaks a line at, one by one.
const LINE_BREAKS: [char; 7] = [
    '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}',
];

/// Reports a `@ts-<directive>` comment that the options ban, or that lacks a description.
#[derive(Debug, Clone)]
pub struct BanTsCommentCheck {
    options: BTreeMap<String, String>,
    minimum_description_length: usize,
    description_format: Option<JavaRegex>,
    message: String,
}

impl BanTsCommentCheck {
    /// The check; `options` maps each directive to `true`, `false` or the description rule. No
    /// `description_format` leaves the description to the minimum length alone.
    #[must_use]
    pub const fn new(
        options: BTreeMap<String, String>,
        minimum_description_length: usize,
        description_format: Option<JavaRegex>,
        message: String,
    ) -> Self {
        Self {
            options,
            minimum_description_length,
            description_format,
            message,
        }
    }

    /// The directive of a comment with its description, if the comment is one.
    fn directive_of(text: &str, comment: &SyntaxNode, first_code: usize) -> Option<Captures> {
        if let Some(rest) = text.strip_prefix("//") {
            if let Some(pragma) = PRAGMA.whole_captures(text) {
                let late = first_code <= comment.span.start_line();
                return (pragma.text(1) != "nocheck" || !late).then_some(pragma);
            }
            return LINE.whole_captures(rest);
        }
        let body = if java_length(text) >= BLOCK_DELIMITERS_LENGTH {
            text.get(2..text.len() - 2).unwrap_or_default()
        } else {
            ""
        };
        let last_line = body.rsplit(LINE_BREAKS).next().unwrap_or_default();
        BLOCK.whole_captures(last_line)
    }

    fn is_reported(&self, directive: &str, description: &str) -> bool {
        match self.options.get(directive).map_or("false", String::as_str) {
            "true" => true,
            "allow-with-description" => !self.has_description(java_trim(description)),
            _ => false,
        }
    }

    /// Whether a description matches the format, or reaches the minimum length without one.
    fn has_description(&self, description: &str) -> bool {
        self.description_format.as_ref().map_or_else(
            || java_length(description) >= self.minimum_description_length,
            |format| format.is_match(description),
        )
    }

    fn fill(&self, name: &str) -> String {
        self.message
            .replace("{directive}", name)
            .replace("{minimum}", &self.minimum_description_length.to_string())
    }
}

impl RuleCheck for BanTsCommentCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let first_code = first_code_line(root);
        let mut out = Vec::new();
        for comment in nodes_of(root, COMMENT) {
            let Some(found) = Self::directive_of(&text_of(comment), comment, first_code) else {
                continue;
            };
            let name = found.text(1);
            if self.is_reported(&format!("ts-{name}"), found.text(2)) {
                out.push(RuleMatch::at(comment.span, self.fill(name)));
            }
        }
        out
    }
}

static REFERENCE: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("^///\\s*<reference\\s+(types|path|lib)\\s*=\\s*[\"']([^\"']*)[\"']")
});
static QUOTED: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("^[\"'](.*)[\"']$"));

/// Reports a triple-slash reference in the header of a file, as typescript-eslint does: a `lib` or
/// `path` reference by its option, and a `types` reference only when the file also imports that
/// module under `prefer-import`.
#[derive(Debug, Clone)]
pub struct TripleSlashReferenceCheck {
    lib: Option<String>,
    path: Option<String>,
    types: Option<String>,
    message: String,
}

impl TripleSlashReferenceCheck {
    /// The check with the value of each reference kind's option and the message.
    #[must_use]
    pub const fn new(
        lib: Option<String>,
        path: Option<String>,
        types: Option<String>,
        message: String,
    ) -> Self {
        Self {
            lib,
            path,
            types,
            message,
        }
    }

    fn is_reported(&self, kind: &str, module: &str, imported: &BTreeSet<String>) -> bool {
        let setting = match kind {
            "lib" => self.lib.as_deref(),
            "path" => self.path.as_deref(),
            _ => self.types.as_deref(),
        };
        setting == Some("never") || (setting == Some("prefer-import") && imported.contains(module))
    }
}

/// The modules the file imports, as the quoted source of each import statement.
fn imported_modules(root: &SyntaxNode) -> BTreeSet<String> {
    nodes_of(root, "importStatement")
        .into_iter()
        .filter_map(|statement| {
            leaves(statement)
                .into_iter()
                .find_map(|leaf| QUOTED.whole_captures(&text_of(leaf)))
                .map(|quoted| quoted.text(1).to_owned())
        })
        .collect()
}

impl RuleCheck for TripleSlashReferenceCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let first_code = first_code_line(root);
        let imported = imported_modules(root);
        nodes_of(root, COMMENT)
            .into_iter()
            .filter(|comment| comment.span.start_line() < first_code)
            .filter_map(|comment| {
                let reference = REFERENCE.captures(&text_of(comment))?;
                self.is_reported(reference.text(1), reference.text(2), &imported)
                    .then(|| {
                        RuleMatch::at(
                            comment.span,
                            self.message.replace("{module}", reference.text(2)),
                        )
                    })
            })
            .collect()
    }
}

/// A triple-slash directive: a `///` line comment that holds a `reference`, `amd-module` or
/// `amd-dependency` tag, which the compiler reads although the parser keeps it as a comment.
static DIRECTIVE: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("^///\\s*<(reference|amd-module|amd-dependency)\\b")
});

/// Reports a file that holds no code, only comments or nothing. A triple-slash directive is the
/// content of a declaration file that only loads ambient types (#1258), so a file with one is not
/// empty.
#[derive(Debug, Clone)]
pub struct EmptySourceCheck {
    message: String,
}

impl EmptySourceCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// Whether the file has a child that is neither a comment nor the end of the file.
    fn has_code(root: &SyntaxNode) -> bool {
        root.children
            .iter()
            .any(|child| child.kind != COMMENT && child.kind != END_OF_FILE)
    }

    /// Whether a comment of the file is a triple-slash directive.
    fn has_directive(root: &SyntaxNode) -> bool {
        nodes_of(root, COMMENT)
            .into_iter()
            .any(|comment| DIRECTIVE.is_match(&text_of(comment)))
    }
}

/// The kind of the token that ends a file.
const END_OF_FILE: &str = "EOF";

impl RuleCheck for EmptySourceCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        if Self::has_code(root) || Self::has_directive(root) {
            return Vec::new();
        }
        vec![RuleMatch::at(root.span, self.message.clone())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn comment(text: &str) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(COMMENT, Span::NOWHERE);
        node.fields.insert("text", text.to_owned());
        node
    }

    #[test]
    fn a_block_comment_reads_its_last_line() {
        let text = "/*\n * @ts-ignore because */";
        let found = BanTsCommentCheck::directive_of(text, &comment(text), usize::MAX);
        assert_eq!(
            found.map(|f| f.text(2).to_owned()).as_deref(),
            Some(" because ")
        );
    }

    #[test]
    fn a_late_nocheck_pragma_is_no_directive() {
        let text = "// @ts-nocheck";
        assert!(BanTsCommentCheck::directive_of(text, &comment(text), 0).is_none());
        assert!(BanTsCommentCheck::directive_of(text, &comment(text), usize::MAX).is_some());
    }

    fn file(comments: &[&str], code: bool) -> SyntaxNode {
        let mut children: Vec<SyntaxNode> = comments.iter().map(|text| comment(text)).collect();
        if code {
            children.push(SyntaxNode::leaf("sourceElements", Span::NOWHERE));
        }
        children.push(SyntaxNode::leaf(END_OF_FILE, Span::NOWHERE));
        let mut root = SyntaxNode::leaf("program", Span::NOWHERE);
        root.children = children.into();
        root
    }

    fn reported(root: &SyntaxNode) -> bool {
        let unit = SourceUnit::new("a.ts", ward_analysis_api::domain::ir::AnalysisLanguage::TypeScript, "")
            .expect("unit");
        !EmptySourceCheck::new("empty".to_owned()).matches(root, &unit).is_empty()
    }

    #[test]
    fn a_file_of_ordinary_comments_is_empty() {
        assert!(reported(&file(&[], false)));
        assert!(reported(&file(&["// a note", "/* a block */"], false)));
        assert!(reported(&file(&["// <reference types=\"node\" />", "/// a note"], false)));
        assert!(reported(&file(&["/* /// <reference lib=\"dom\" /> */"], false)));
    }

    #[test]
    fn a_triple_slash_directive_or_code_is_content() {
        assert!(!reported(&file(&["/// <reference types=\"node\" />"], false)));
        assert!(!reported(&file(&["// header", "///<reference path=\"./a.d.ts\"/>"], false)));
        assert!(!reported(&file(&["/// <amd-module name=\"shared\" />"], false)));
        assert!(!reported(&file(&["/// <amd-dependency path=\"./legacy\" />"], false)));
        assert!(!reported(&file(&["// a note"], true)));
    }
}
