//! The summary of a Kotlin file: its package and imports, the types and top-level members it
//! declares (with the file facade class when it has top-level members), and the names it reads.
use super::names::{add_external_candidates, dotted, qualify, segments, text_of};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{FileSummary, Reference, SourceUnit, Span, Symbol, SyntaxNode};
use ward_analysis_api::domain::port::FileSummarizer;

const TYPE_DECLARATIONS: [&str; 4] = ["classDeclaration", "objectDeclaration", "companionObject", "typeAlias"];
const MEMBER_DECLARATIONS: [&str; 2] = ["functionDeclaration", "propertyDeclaration"];
const HARD_KEYWORDS: [&str; 28] = [
    "as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object", "package", "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while",
];

/// Summarises Kotlin files; a script (`.kts`) declares and imports nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct KotlinFileSummarizer;

impl FileSummarizer for KotlinFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        if unit.path().ends_with(".kts") {
            return FileSummary::declarations(unit.path(), Vec::new(), Vec::new(), Vec::new());
        }
        let mut scan = Scan { path: unit.path(), declared: Vec::new(), references: Vec::new(), locals: HashSet::new(), top_level_members: false };
        scan.scan(tree)
    }
}

fn reference(specifier: String, span: Span) -> Reference {
    Reference { specifier, span, deferred: false }
}

fn symbol(name: String, span: Span) -> Symbol {
    Symbol { name, span, kind: String::new(), detail: String::new() }
}

struct Scan<'a> {
    path: &'a str,
    declared: Vec<Symbol>,
    references: Vec<Reference>,
    locals: HashSet<String>,
    top_level_members: bool,
}

/// Reading the file and its references.
impl Scan<'_> {
    fn scan(&mut self, root: &SyntaxNode) -> FileSummary {
        let package = self.read_header(root);
        for object in root.children_of("topLevelObject") {
            object.children.iter().for_each(|declaration| self.declare(declaration, &package, true));
        }
        if self.top_level_members {
            self.declared.push(symbol(qualify(&package, &facade_name(root, self.path)), root.span));
        }
        add_external_candidates(&mut self.references, &self.locals, &self.declared);
        FileSummary::declarations(self.path, self.declared.clone(), std::mem::take(&mut self.references), std::mem::take(&mut self.declared))
    }

    fn read_header(&mut self, root: &SyntaxNode) -> String {
        let mut package = String::new();
        for preamble in root.children_of("preamble") {
            for header in preamble.children_of("packageHeader") {
                if let Some(name) = header.children_of("identifier").next() {
                    package = segments(name);
                    self.references.push(reference(format!("package:{package}"), header.span));
                }
            }
            for list in preamble.children_of("importList") {
                list.children_of("importHeader").for_each(|header| self.import(header));
            }
        }
        package
    }

    fn import(&mut self, header: &SyntaxNode) {
        let name = header.children_of("identifier").next().map(segments).unwrap_or_default();
        let on_demand = header.children.iter().any(|child| child.children.is_empty() && text_of(child) == "*");
        if on_demand {
            self.references.push(reference(format!("on-demand:{name}"), header.span));
            return;
        }
        self.references.push(reference(format!("import:{name}"), header.span));
        for alias in header.children_of("importAlias") {
            let simple = alias.children_of("simpleIdentifier").next().map(dotted).unwrap_or_default();
            self.references.push(reference(format!("alias:{simple}={name}"), header.span));
        }
    }

    fn visit(&mut self, node: &SyntaxNode) {
        if ["variableDeclaration", "parameter", "classParameter"].contains(&node.kind.as_str()) {
            self.locals.extend(node.children_of("simpleIdentifier").next().map(dotted));
        }
        if node.kind == "postfixUnaryExpression" {
            self.postfix(node, true);
            return;
        }
        self.reference(node);
        node.children.iter().for_each(|child| self.visit(child));
    }

    fn reference(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "userType" => self.add_name(node, &node.children_of("simpleUserType").map(segments).collect::<Vec<_>>().join(".")),
            "callableReference" if node.children_of("userType").next().is_none() => {
                node.children_of("identifier").for_each(|identifier| self.add_name(node, &segments(identifier)));
            }
            "unescapedAnnotation" => node.children_of("identifier").for_each(|identifier| self.add_name(node, &segments(identifier))),
            "annotation" if node.children_of("annotationUseSiteTarget").next().is_none() => self.add_name(node, &name_chain(node)),
            "LineStrRef" | "MultiLineStrRef" => {
                let text = text_of(node);
                self.add_name(node, text.rsplit('$').next().unwrap_or(text));
            }
            _ => {}
        }
    }

    fn postfix(&mut self, node: &SyntaxNode, named: bool) {
        if named {
            self.add_name(node, &name_chain(node));
        } else if starts_with_call(node) {
            self.add(node, "member", &atom_name(node));
        }
        for child in &node.children {
            if child.kind == "postfixUnaryOperation" {
                for part in &child.children {
                    if part.kind == "postfixUnaryExpression" {
                        self.postfix(part, false);
                    } else {
                        self.visit(part);
                    }
                }
            } else {
                self.visit(child);
            }
        }
    }
}

/// Recording the declared names.
impl Scan<'_> {
    fn declare(&mut self, node: &SyntaxNode, owner: &str, top_level: bool) {
        if TYPE_DECLARATIONS.contains(&node.kind.as_str()) {
            self.declare_type(node, owner);
        } else if MEMBER_DECLARATIONS.contains(&node.kind.as_str()) {
            self.declare_member(node, owner, top_level);
        } else {
            self.visit(node);
        }
    }

    fn declare_type(&mut self, node: &SyntaxNode, owner: &str) {
        let name = node.children_of("simpleIdentifier").next().map_or_else(|| "Companion".to_owned(), dotted);
        let qualified = qualify(owner, &name);
        self.declared.push(symbol(qualified.clone(), node.span));
        for child in &node.children {
            if child.kind == "classBody" || child.kind == "enumClassBody" {
                self.declare_members(child, &qualified);
            } else {
                self.visit(child);
            }
        }
    }

    fn declare_members(&mut self, body: &SyntaxNode, owner: &str) {
        for child in &body.children {
            if child.kind == "classMemberDeclaration" {
                child.children.iter().for_each(|member| self.declare(member, owner, false));
            } else {
                self.visit(child);
            }
        }
    }

    fn declare_member(&mut self, node: &SyntaxNode, owner: &str, top_level: bool) {
        if top_level && let Some(name) = member_name(node) {
            self.declared.push(symbol(qualify(owner, &name), node.span));
            self.top_level_members = true;
        }
        node.children.iter().for_each(|child| self.visit(child));
    }

    fn add_name(&mut self, node: &SyntaxNode, name: &str) {
        self.add(node, "name", name);
    }

    fn add(&mut self, node: &SyntaxNode, kind: &str, name: &str) {
        if !name.is_empty() {
            self.references.push(reference(format!("{kind}:{name}"), node.span));
        }
    }
}

fn member_name(node: &SyntaxNode) -> Option<String> {
    if node.kind == "functionDeclaration" {
        return node.children_of("identifier").next().map(segments);
    }
    node.children_of("variableDeclaration").next().map(|variable| variable.children_of("simpleIdentifier").next().map(dotted).unwrap_or_default())
}

fn starts_with_call(node: &SyntaxNode) -> bool {
    node.children_of("postfixUnaryOperation").next().is_some_and(|operation| operation.children_of("callSuffix").next().is_some())
}

fn atom_name(node: &SyntaxNode) -> String {
    node.children_of("atomicExpression").flat_map(|atom| atom.children_of("simpleIdentifier")).map(dotted).next().unwrap_or_default()
}

/// The dotted name a node starts with: identifiers joined by dots, up to the first other token.
fn name_chain(node: &SyntaxNode) -> String {
    let mut chain = Chain { segments: Vec::new(), expect_identifier: true };
    chain.walk(node);
    chain.segments.join(".")
}

struct Chain {
    segments: Vec<String>,
    expect_identifier: bool,
}

impl Chain {
    /// Whether the chain ended.
    fn walk(&mut self, node: &SyntaxNode) -> bool {
        if node.kind == "comment" {
            return false;
        }
        if node.children.is_empty() {
            return self.accept(text_of(node).trim());
        }
        node.children.iter().any(|child| self.walk(child))
    }

    fn accept(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        if !self.expect_identifier {
            if text == "." {
                self.expect_identifier = true;
                return false;
            }
            return true;
        }
        if self.segments.is_empty() && text == "@" {
            return false;
        }
        let name = if self.segments.is_empty() { text.strip_prefix('@').unwrap_or(text) } else { text };
        if !is_identifier(name) || HARD_KEYWORDS.contains(&name) {
            return true;
        }
        self.segments.push(name.to_owned());
        self.expect_identifier = false;
        false
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The class that holds the top-level members of a file: `@file:JvmName("…")`, or the file name
/// with a capital first letter and `Kt` appended.
fn facade_name(root: &SyntaxNode, path: &str) -> String {
    jvm_name(root).unwrap_or_else(|| {
        let file = path.rsplit('/').next().unwrap_or(path);
        let base = file.strip_suffix(".kt").unwrap_or(file);
        let mut chars = base.chars();
        let first: String = chars.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        format!("{first}{}Kt", chars.as_str())
    })
}

fn jvm_name(root: &SyntaxNode) -> Option<String> {
    root.children_of("preamble")
        .flat_map(|preamble| preamble.children_of("fileAnnotations"))
        .flat_map(|annotations| annotations.children_of("fileAnnotation"))
        .flat_map(|annotation| annotation.children_of("unescapedAnnotation"))
        .find_map(jvm_name_argument)
}

fn jvm_name_argument(annotation: &SyntaxNode) -> Option<String> {
    if !annotation.children_of("identifier").any(|identifier| segments(identifier) == "JvmName") {
        return None;
    }
    annotation.children_of("valueArguments").find_map(|arguments| first_quoted(&dotted(arguments)))
}

/// The first non-empty text between double quotes, as the pattern `"([^"]+)"` finds it.
fn first_quoted(text: &str) -> Option<String> {
    let quotes: Vec<usize> = text.match_indices('"').map(|(index, _)| index).collect();
    quotes.windows(2).find(|pair| pair[1] > pair[0] + 1).map(|pair| text[pair[0] + 1..pair[1]].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_quoted_text_skips_an_empty_pair() {
        assert_eq!(first_quoted(r#"("Names")"#).as_deref(), Some("Names"));
        assert_eq!(first_quoted(r#"("""x")"#).as_deref(), Some("x"));
        assert_eq!(first_quoted("(x)"), None);
    }

    #[test]
    fn identifiers_are_ascii_words() {
        assert!(is_identifier("_a1"));
        assert!(!is_identifier("1a") && !is_identifier("") && !is_identifier("a-b"));
    }
}
