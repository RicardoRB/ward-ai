//! The eslint check of `'use strict'` directives.

use super::tree::{child_of, is_module, is_string_element, leaf_text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const SOURCE_ELEMENTS: &str = "sourceElements";
const ARROW: &str = "arrowFunctionDeclaration";
const COMPLEX_PARAMETER_MARKS: [&str; 4] = ["=", "...", "[", "{"];
const COMMONJS_EXTENSIONS: [&str; 2] = [".cjs", ".cts"];
const FUNCTION: &str = "function";
const GLOBAL: &str = "global";
const NEVER: &str = "never";
const MODULE: &str = "module";
const MULTIPLE: &str = "multiple";
const UNNECESSARY: &str = "unnecessary";
const UNNECESSARY_IN_CLASSES: &str = "unnecessaryInClasses";
const NON_SIMPLE: &str = "nonSimpleParameterList";
const WRAP: &str = "wrap";

/// The ESLint message ids of the strict rule, each with the rule key of its message.
pub const STRICT_MESSAGE_KEYS: [(&str, &str); 9] = [
    (FUNCTION, "message-function"),
    (GLOBAL, "message-global"),
    (MULTIPLE, "message-multiple"),
    (NEVER, "message-never"),
    (UNNECESSARY, "message-unnecessary"),
    (MODULE, "message-module"),
    (UNNECESSARY_IN_CLASSES, "message-unnecessary-in-classes"),
    (NON_SIMPLE, "message-non-simple-parameter-list"),
    (WRAP, "message-wrap"),
];

/// The modes of the strict rule, as ESLint names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrictMode {
    /// No directive anywhere.
    Never,
    /// One directive at the top of the source.
    Global,
    /// One directive in each outermost function.
    Function,
    /// `function` for a script, which a commonjs source reads as `global`.
    Safe,
}

impl StrictMode {
    /// The mode with the given option name, case ignored.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "never" => Some(Self::Never),
            "global" => Some(Self::Global),
            "function" => Some(Self::Function),
            "safe" => Some(Self::Safe),
            _ => None,
        }
    }
}

/// Reports `'use strict'` directives, like ESLint `strict`. A module is strict already, so each
/// of its directives is unnecessary. A script follows the mode: `global` wants the directive at
/// the top of the source, `function` wants it in each function that is not nested in a strict
/// one, `never` forbids it, and `safe` is `global` for a commonjs source.
#[derive(Debug, Clone)]
pub struct StrictDirectiveCheck {
    mode: StrictMode,
    messages: BTreeMap<String, String>,
}

impl StrictDirectiveCheck {
    /// The check, with the message of each ESLint message id, keyed by the id.
    #[must_use]
    pub const fn new(mode: StrictMode, messages: BTreeMap<String, String>) -> Self {
        Self { mode, messages }
    }

    /// Walks a source. A source with an import or export is a module, and so is any file that is
    /// not commonjs; a commonjs source follows the mode, with `safe` read as `global`.
    fn walk(&self, root: &SyntaxNode, commonjs_path: bool) -> Vec<RuleMatch> {
        let commonjs = commonjs_path && !is_module(root);
        let effective = commonjs.then(|| {
            if self.mode == StrictMode::Safe {
                StrictMode::Global
            } else {
                self.mode
            }
        });
        let mut walk = DirectiveWalk {
            check: self,
            effective,
            scopes: Vec::new(),
            class_depth: 0,
            matches: Vec::new(),
        };
        if let Some(elements) = child_of(root, SOURCE_ELEMENTS) {
            walk.program(elements);
            for element in &elements.children {
                walk.visit(element);
            }
        }
        walk.matches
    }

    fn message(&self, id: &str) -> String {
        self.messages.get(id).cloned().unwrap_or_default()
    }
}

impl RuleCheck for StrictDirectiveCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let path = unit.path();
        self.walk(
            root,
            COMMONJS_EXTENSIONS
                .iter()
                .any(|extension| path.ends_with(extension)),
        )
    }
}

/// The message id of a mode, for a directive that the mode does not allow.
const fn message_of(current: Option<StrictMode>) -> &'static str {
    match current {
        None => MODULE,
        Some(StrictMode::Never) => NEVER,
        Some(StrictMode::Global) => GLOBAL,
        Some(StrictMode::Function | StrictMode::Safe) => FUNCTION,
    }
}

/// The walk over one unit: the scope stack of functions, and the depth of class bodies.
struct DirectiveWalk<'c> {
    check: &'c StrictDirectiveCheck,
    /// The mode a commonjs source follows, or none for a module.
    effective: Option<StrictMode>,
    scopes: Vec<bool>,
    class_depth: usize,
    matches: Vec<RuleMatch>,
}

impl DirectiveWalk<'_> {
    fn visit(&mut self, node: &SyntaxNode) {
        if is_function(node) {
            self.function(node);
        } else if node.kind == "classDeclaration" || node.kind == "classExpression" {
            self.class_depth += 1;
            self.children(node);
            self.class_depth -= 1;
        } else {
            self.children(node);
        }
    }

    fn children(&mut self, node: &SyntaxNode) {
        for child in &node.children {
            self.visit(child);
        }
    }

    fn program(&mut self, elements: &SyntaxNode) {
        let found = directives(elements);
        if self.effective == Some(StrictMode::Global) {
            if let Some(first) = elements.children.first()
                && found.is_empty()
            {
                self.report(first, GLOBAL);
            }
            self.all_except_first(&found, MULTIPLE);
        } else {
            self.all(&found, message_of(self.effective));
        }
    }

    fn function(&mut self, function: &SyntaxNode) {
        let found = body_directives(function);
        match self.effective {
            Some(StrictMode::Function) => {
                self.function_mode(function, &found);
                let strict = self.scopes.last().copied().unwrap_or(false) || !found.is_empty();
                self.scopes.push(strict);
                self.children(function);
                self.scopes.pop();
            }
            None => {
                self.all(&found, MODULE);
                self.children(function);
            }
            current => {
                if !found.is_empty() {
                    self.report_or_non_simple(function, &found, message_of(current));
                }
                self.children(function);
            }
        }
    }

    fn function_mode(&mut self, function: &SyntaxNode, found: &[&SyntaxNode]) {
        let simple = simple_parameters(function);
        if found.is_empty() {
            if self.scopes.is_empty() && self.class_depth == 0 {
                self.report(function, if simple { FUNCTION } else { WRAP });
            }
        } else {
            self.strict_function(found, simple);
        }
    }

    fn strict_function(&mut self, found: &[&SyntaxNode], simple: bool) {
        if simple {
            self.unnecessary(found[0]);
        } else {
            self.report(found[0], NON_SIMPLE);
        }
        self.all_except_first(found, MULTIPLE);
    }

    /// A strict directive inside a function that is already strict, or inside a class.
    fn unnecessary(&mut self, directive: &SyntaxNode) {
        if self.scopes.last().copied().unwrap_or(false) {
            self.report(directive, UNNECESSARY);
        } else if self.class_depth > 0 {
            self.report(directive, UNNECESSARY_IN_CLASSES);
        }
    }

    fn report_or_non_simple(&mut self, function: &SyntaxNode, found: &[&SyntaxNode], id: &str) {
        if simple_parameters(function) {
            self.all(found, id);
        } else {
            self.report(found[0], NON_SIMPLE);
            self.all_except_first(found, MULTIPLE);
        }
    }

    fn all(&mut self, found: &[&SyntaxNode], id: &str) {
        for directive in found {
            self.report(directive, id);
        }
    }

    fn all_except_first(&mut self, found: &[&SyntaxNode], id: &str) {
        for directive in found.iter().skip(1) {
            self.report(directive, id);
        }
    }

    fn report(&mut self, node: &SyntaxNode, id: &str) {
        self.matches
            .push(RuleMatch::at(node.span, self.check.message(id)));
    }
}

/// The directives at the start of the source elements that hold the directive text.
fn directives(elements: &SyntaxNode) -> Vec<&SyntaxNode> {
    elements
        .children
        .iter()
        .take_while(|element| is_string_element(element))
        .filter(|element| leaf_text(element).replace(['"', '\'', ';'], "") == "use strict")
        .collect()
}

/// The directives of a function body, which is a block with source elements.
fn body_directives(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    find_body(function)
        .and_then(|body| child_of(body, SOURCE_ELEMENTS))
        .map(directives)
        .unwrap_or_default()
}

/// The function body that belongs to a function, not to a nested one.
fn find_body(node: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &node.children {
        if child.kind == "functionBody" {
            return Some(child);
        }
        if !is_function(child)
            && let Some(deeper) = find_body(child)
        {
            return Some(deeper);
        }
    }
    None
}

/// Whether a function's parameters are simple: plain names, without defaults, rest or patterns.
fn simple_parameters(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .filter(|c| c.kind == "formalParameterList" || c.kind == "arrowFunctionParameters")
        .all(|c| {
            let text = leaf_text(c);
            COMPLEX_PARAMETER_MARKS
                .iter()
                .all(|mark| !text.contains(mark))
        })
}

fn is_function(node: &SyntaxNode) -> bool {
    node.kind == "functionDeclaration"
        || node.kind == ARROW
        || (node.kind == "anonymousFunction" && child_of(node, ARROW).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::typescript::TypeScriptFrontend;

    fn lines(path: &str, text: &str) -> Vec<usize> {
        let unit = SourceUnit::new(path, AnalysisLanguage::TypeScript, text).unwrap();
        let tree = TypeScriptFrontend.parse(&unit).tree;
        let check = StrictDirectiveCheck::new(StrictMode::Safe, BTreeMap::new());
        check.matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
    }

    #[test]
    fn a_commonjs_typescript_source_with_an_export_declaration_is_a_module() {
        assert!(lines("a.cts", "export const answer = 42;\n").is_empty());
        assert!(lines("a.cts", "#!/usr/bin/env node\nexport function f(): void {}\n").is_empty());
        assert_eq!(lines("a.cts", "const answer = 42;\n"), [1]);
    }
}
