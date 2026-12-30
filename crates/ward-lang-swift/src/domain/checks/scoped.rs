//! The Swift checks that read the scopes, as `SwiftUnusedParameterCheck`,
//! `SwiftUnusedClosureParameterCheck`, `SwiftHiddenFieldCheck` and `SwiftCaptureVariableCheck` find
//! them. The patterns spell out Java's ASCII `\s` and `\w`.
use super::trees::{child, descendants, has_token, leaves, token, utf8_offset};
use regex::Regex;
use std::cell::OnceCell;
use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, Scope, ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews, is_unused_parameter};
use ward_analysis_engine::domain::rule::RuleMatch;

/// A function declaration that no fixed signature constrains: only plain modifiers come first.
static PLAIN_FUNCTION: LazyLock<Option<Regex>> =
    LazyLock::new(|| compile(r"^(?:(?:private|fileprivate|internal|static|final|mutating|nonmutating)\s+)*func\s"));
/// An initializer declaration, after any attributes and modifiers.
static INITIALIZER: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r#"^(?:@?\w+(?:\((?:[^)"]|"[^"]*")*\))?\s+)*init[?!]?\s*[(<]"#));

/// The pattern, or none if it does not compile (it is a constant that does).
fn compile(pattern: &str) -> Option<Regex> {
    let ascii = pattern.replace(r"\s", r"[ \t\n\x0B\f\r]").replace(r"\w", "[A-Za-z0-9_]");
    Regex::new(&ascii).ok()
}

fn looking_at(pattern: Option<&Regex>, scope: &Scope, unit: &SourceUnit) -> bool {
    let text = unit.text();
    let start = utf8_offset(text, scope.span.start_offset());
    start <= text.len() && pattern.is_some_and(|pattern| pattern.is_match(&text[start..]))
}

/// Whether the function's declaration starts with a keyword and no attribute, for
/// `swift-unused-parameter`.
#[must_use]
pub fn plain_function(function: &Scope, unit: &SourceUnit) -> bool {
    looking_at(PLAIN_FUNCTION.as_ref(), function, unit)
}

/// `swift-unused-closure-parameter`: a closure parameter that is never read and not named `_…`.
pub struct UnusedClosureParameter {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for UnusedClosureParameter {
    /// Finds nothing: the check reads the scopes.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes();
        let closures = OnceCell::new();
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| scope.kind == ScopeKind::Lambda)
            .flat_map(|scope| scope.bindings.iter())
            .filter(|binding| is_unused_parameter(binding, scopes))
            .filter(|binding| !read_as_another_spelling(closures.get_or_init(|| descendants(root, "closure_expression")), binding))
            .map(|binding| RuleMatch::at(binding.declaration, self.message.clone()))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

/// The name without the `$` of a projected value and the backticks of an escaped identifier.
fn bare(name: &str) -> &str {
    name.trim_start_matches('$').trim_matches('`')
}

/// Whether the closure that declares `binding` reads it under another spelling, which the scopes do
/// not resolve: `$name` read as `name` or `$name`, `` `name` `` read as `name`, or the reverse.
fn read_as_another_spelling(closures: &[&SyntaxNode], binding: &Binding) -> bool {
    let at = binding.declaration.start_offset();
    // the closures are in document order, so the last one that starts before the name and holds it
    // is the one that declares it
    let before = closures.partition_point(|closure| closure.span.start_offset() <= at);
    let Some(closure) = closures[..before].iter().rfind(|closure| at < closure.span.end_offset()) else { return false };
    let tokens: Vec<(&str, usize)> = leaves(closure).into_iter().filter_map(|leaf| Some((token(leaf)?, leaf.span.start_offset()))).collect();
    let projected = binding.name.starts_with('$');
    // a closure inside that names the same parameter reads its own
    let rebinding: Vec<&&SyntaxNode> = closures[before..]
        .iter()
        .take_while(|inner| inner.span.start_offset() < closure.span.end_offset())
        .filter(|inner| {
            child(inner, "closure_signature")
                .is_some_and(|signature| leaves(signature).into_iter().filter_map(token).any(|name| bare(name) == bare(&binding.name)))
        })
        .collect();
    let own = |offset: usize| rebinding.iter().any(|inner| inner.span.start_offset() <= offset && offset < inner.span.end_offset());
    tokens.iter().enumerate().any(|(index, &(name, offset))| {
        let member = index > 0 && tokens[index - 1].0 == ".";
        let label = tokens.get(index + 1).is_some_and(|next| next.0 == ":");
        offset != at && !own(offset) && !member && !label && bare(name) == bare(&binding.name) && (projected || name != binding.name)
    })
}

/// `swift-hidden-field`: a local variable, constant or parameter, other than an initializer
/// parameter, named like a variable or constant of the enclosing type.
pub struct HiddenField {
    /// The rule's message; `{value}` is the name.
    pub message: String,
}

impl RuleCheck for HiddenField {
    /// Finds nothing: the check reads the scopes.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes();
        let statics = Statics::of(root);
        let rebound = same_name_bindings(root);
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Block))
            .flat_map(|scope| scope.bindings.iter().filter(|binding| hides(binding, scope, scopes, unit, &statics)))
            .filter(|binding| !rebound.contains(&binding.declaration.start_offset()))
            .map(|binding| RuleMatch::at(binding.declaration, self.message.replace("{value}", &binding.name)))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

/// The offsets of the names that an optional binding rebinds to what it unwraps under the same name:
/// `if let x = x`, `guard let x = self.x` and the shorthand `if let x`. The shorthand rule asks for
/// that spelling, so the binding is no hidden field.
fn same_name_bindings(root: &SyntaxNode) -> HashSet<usize> {
    descendants(root, "optional_binding_condition")
        .into_iter()
        .filter_map(|condition| {
            let name = child(condition, "pattern").and_then(|pattern| descendants(pattern, "declaration_identifier").into_iter().next())?;
            let text = token_text(name);
            let unwrapped = child(condition, "initializer").is_none_or(|initializer| unwraps(initializer, &text));
            unwrapped.then(|| name.span.start_offset())
        })
        .collect()
}

fn token_text(node: &SyntaxNode) -> String {
    leaves(node).into_iter().filter_map(token).collect()
}

/// Whether `initializer` (`= name` or `= self.name`) reads the property `name`.
fn unwraps(initializer: &SyntaxNode, name: &str) -> bool {
    let tokens: Vec<&str> = leaves(initializer).into_iter().filter_map(token).collect();
    matches!(tokens.as_slice(), ["=", only] | ["=", "self", ".", only] if *only == name)
}

/// The `static` and `class` members of a file. Only a property of the same level as the code is in
/// scope unqualified: a static one in a static member, an instance one elsewhere.
struct Statics {
    /// The spans of the static functions and properties, the code that runs with no instance.
    spans: Vec<(usize, usize)>,
    /// The offsets of the names that the static properties declare.
    names: HashSet<usize>,
}

impl Statics {
    fn of(root: &SyntaxNode) -> Self {
        let members: Vec<(&str, &SyntaxNode)> = [
            ("function_declaration", "function_head"),
            ("variable_declaration", "variable_declaration_head"),
            ("constant_declaration", "constant_declaration"),
        ]
        .into_iter()
        .flat_map(|(kind, head)| descendants(root, kind).into_iter().map(move |node| (head, node)))
        .filter(|(head, node)| {
            let head = node.children.iter().find(|child| child.kind == *head).unwrap_or(node);
            child(head, "declaration_modifiers").is_some_and(|all| has_token(all, "static") || has_token(all, "class"))
        })
        .collect();
        Self {
            spans: members.iter().map(|(_, node)| (node.span.start_offset(), node.span.end_offset())).collect(),
            names: members
                .iter()
                .filter(|(head, _)| *head != "function_head")
                .flat_map(|(_, node)| descendants(node, "declaration_identifier"))
                .map(|name| name.span.start_offset())
                .collect(),
        }
    }

    /// Whether the code at `offset`, a member of the type `type_` or inside one, is static.
    fn code_at(&self, offset: usize, type_: &Scope) -> bool {
        self.spans.iter().any(|(start, end)| *start >= type_.span.start_offset() && (*start..*end).contains(&offset))
    }
}

fn hides(binding: &Binding, scope: &Scope, scopes: &UnitScopes, unit: &SourceUnit, statics: &Statics) -> bool {
    let parameter = binding.kind == BindingKind::Parameter;
    let local = parameter || matches!(binding.kind, BindingKind::Variable | BindingKind::Constant);
    let initializer = scope.kind == ScopeKind::Function && looking_at(INITIALIZER.as_ref(), scope, unit);
    local && !(parameter && initializer) && has_member(scope, binding, scopes, statics)
}

fn has_member(scope: &Scope, binding: &Binding, scopes: &UnitScopes, statics: &Statics) -> bool {
    let mut ancestor = scopes.parent(scope);
    while let Some(current) = ancestor.filter(|current| current.kind != ScopeKind::Class) {
        ancestor = scopes.parent(current);
    }
    ancestor.is_some_and(|type_| {
        let static_code = statics.code_at(binding.declaration.start_offset(), type_);
        type_.bindings.iter().any(|member| {
            matches!(member.kind, BindingKind::Variable | BindingKind::Constant)
                && member.name == binding.name
                && statics.names.contains(&member.declaration.start_offset()) == static_code
        })
    })
}

/// `swift-capture-variable`: a capture list item that captures, without `=`, a non-lazy `var`
/// declared at file or type level.
pub struct CaptureVariable {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for CaptureVariable {
    /// Finds nothing: the check reads the scopes.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes();
        let lazy = lazy_offsets(root);
        descendants(root, "capture_list_item")
            .into_iter()
            .filter(|item| !["=", "weak", "unowned"].iter().any(|token| has_token(item, token)))
            .filter_map(|item| leaves(item).last().copied())
            .filter(|name| token(name) != Some("self") && is_captured_variable(name, scopes, &lazy))
            .map(|name| RuleMatch::at(name.span, self.message.clone()))
            .collect()
    }
}

fn is_captured_variable(name: &SyntaxNode, scopes: &UnitScopes, lazy: &HashSet<usize>) -> bool {
    let offset = name.span.start_offset();
    let resolved = scopes.references().iter().find(|reference| reference.span.start_offset() == offset).and_then(|reference| reference.resolved.as_ref());
    resolved.is_some_and(|binding| {
        binding.kind == BindingKind::Variable
            && !lazy.contains(&binding.declaration.start_offset())
            && scopes.scopes().iter().any(|scope| scope.id == binding.scope && matches!(scope.kind, ScopeKind::Module | ScopeKind::Class))
    })
}

fn lazy_offsets(root: &SyntaxNode) -> HashSet<usize> {
    descendants(root, "variable_declaration")
        .into_iter()
        .filter(|declaration| has_token(declaration, "lazy"))
        .flat_map(|declaration| descendants(declaration, "declaration_identifier"))
        .map(|identifier| identifier.span.start_offset())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::trees::utf8_offset;
    use super::{INITIALIZER, PLAIN_FUNCTION};

    #[test]
    fn a_utf16_offset_maps_to_its_byte_offset() {
        assert_eq!(utf8_offset("aé😀b", 2), 3);
        assert_eq!(utf8_offset("aé😀b", 4), 7);
        assert_eq!(utf8_offset("ab", 9), 2);
    }

    #[test]
    fn the_declaration_patterns_skip_modifiers_and_attributes() {
        let found = |pattern: &Option<regex::Regex>, text: &str| pattern.as_ref().is_some_and(|p| p.is_match(text));
        assert!(found(&PLAIN_FUNCTION, "private static func f()"));
        assert!(!found(&PLAIN_FUNCTION, "@objc func f()"));
        assert!(found(&INITIALIZER, "@available(iOS 13, *) public init?(x: Int)"));
        assert!(found(&INITIALIZER, "convenience init<T>(x: T)"));
        assert!(found(&INITIALIZER, "@available(*, deprecated, message: \"Use init(_:) instead.\")\n public init(x: Int)"));
        assert!(!found(&INITIALIZER, "func initialize()"));
    }
}
