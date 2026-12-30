//! `swift-unsafe-public-function`: a public function that uses unchecked memory. What only a C
//! callback does is left out: C calls it with the context it was given, so no argument of the
//! public function reaches it.
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const UNSAFE: [&str; 16] = [
    "unsafeBitCast",
    "withUnsafePointer",
    "withUnsafeMutablePointer",
    "withUnsafeBytes",
    "withUnsafeMutableBytes",
    "withMemoryRebound",
    "assumingMemoryBound",
    "bindMemory",
    "unsafeDowncast",
    "takeUnretainedValue",
    "takeRetainedValue",
    "fromOpaque",
    "unsafelyUnwrapped",
    "withUnsafeTemporaryAllocation",
    "withUnsafeBufferPointer",
    "withUnsafeMutableBufferPointer",
];

/// The members of a Core Foundation style context that C calls.
const CONTEXT_CALLBACKS: [&str; 3] = ["retain", "release", "copyDescription"];

/// The check of the rule.
pub struct UnsafePublicFunction {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for UnsafePublicFunction {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let public: Vec<&SyntaxNode> = descendants(root, "function_declaration").into_iter().filter(|f| is_public(f)).collect();
        if public.is_empty() {
            return Vec::new();
        }
        let declared = Declared::of(root);
        public
            .into_iter()
            .filter(|function| {
                child(function, "function_body").is_some_and(|body| uses_unchecked(body, &declared.called_by_c(body)))
            })
            .map(|function| RuleMatch::at(function.span, self.message.clone()).with_certainty(Certainty::Low))
            .collect()
    }
}

fn is_public(function: &SyntaxNode) -> bool {
    child(function, "function_head").and_then(|head| child(head, "declaration_modifiers")).is_some_and(|modifiers| {
        descendants(modifiers, "access_level_modifier").into_iter().any(|level| matches!(compact(level).as_str(), "public" | "open"))
    })
}

/// The type names of the file, which say what a written callback type is.
struct Declared {
    /// Every type the file declares.
    types: HashSet<String>,
    /// The type aliases of the file that are C function types.
    c_functions: HashSet<String>,
}

impl Declared {
    fn of(root: &SyntaxNode) -> Self {
        let mut types = HashSet::new();
        let mut c_functions = HashSet::new();
        for kind in ["class_name", "struct_name", "enum_name", "protocol_name"] {
            types.extend(descendants(root, kind).into_iter().map(compact));
        }
        for alias in descendants(root, "typealias_declaration") {
            let Some(name) = child(alias, "typealias_name").map(compact) else { continue };
            if compact(alias).contains("@convention(c)") {
                c_functions.insert(name.clone());
            }
            types.insert(name);
        }
        Self { types, c_functions }
    }

    /// Whether a written type is a C function: by its convention, or by the name a C framework
    /// gives a callback type, `CFRunLoopObserverCallBack`, which the file does not declare.
    fn is_c_function(&self, written: &str) -> bool {
        let name = written.trim_end_matches(['?', '!']);
        let framework = name.chars().take(2).filter(char::is_ascii_uppercase).count() == 2;
        written.contains("@convention(c)")
            || self.c_functions.contains(name)
            || framework && !self.types.contains(name) && ["CallBack", "Callback"].iter().any(|end| name.ends_with(end))
    }

    /// The values that `node` hands to C as a callback: what a constant of a C function type
    /// starts as, and the callbacks of a context.
    fn callback_value<'a>(&self, node: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        match node.kind.as_str() {
            "pattern_initializer" => {
                let typed = child(node, "pattern")
                    .is_some_and(|pattern| descendants(pattern, "type_annotation").iter().any(|a| child(a, "type_").is_some_and(|t| self.is_c_function(&compact(t)))));
                child(node, "initializer").filter(|_| typed).and_then(|i| child(i, "expression")).into_iter().collect()
            }
            "postfix_expression" => context_callbacks(node),
            _ => Vec::new(),
        }
    }

    /// The parts of `body` that only C calls: the closures it hands over, and the nested functions
    /// it hands over by name.
    fn called_by_c<'a>(&self, body: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        let mut found = Vec::new();
        let mut handed = HashSet::new();
        self.collect_handed(body, &mut found, &mut handed);
        found.extend(descendants(body, "function_declaration").into_iter().filter(|nested| {
            child(nested, "function_name").is_some_and(|name| handed.contains(&compact(name)))
        }));
        found
    }

    fn collect_handed<'a>(&self, node: &'a SyntaxNode, closures: &mut Vec<&'a SyntaxNode>, names: &mut HashSet<String>) {
        for value in self.callback_value(node) {
            let written = compact(value);
            if written.starts_with('{') {
                closures.push(value);
            } else {
                names.insert(written);
            }
        }
        node.children.iter().for_each(|child| self.collect_handed(child, closures, names));
    }
}

/// Whether `node` uses unchecked memory outside the parts in `skipped`.
fn uses_unchecked(node: &SyntaxNode, skipped: &[&SyntaxNode]) -> bool {
    if skipped.iter().any(|part| std::ptr::eq(*part, node)) {
        return false;
    }
    token(node).is_some_and(|text| UNSAFE.contains(&text)) || node.children.iter().any(|child| uses_unchecked(child, skipped))
}

/// The `retain:`, `release:` and `copyDescription:` of a `…Context(version:…)` of a C framework.
fn context_callbacks(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    let [callee, arguments] = call.children.as_slice() else { return Vec::new() };
    if arguments.kind != "function_call_argument_clause" || !compact(callee).ends_with("Context") {
        return Vec::new();
    }
    let arguments = descendants(arguments, "function_call_argument");
    let label = |argument: &SyntaxNode| leaves(argument).first().copied().and_then(token).map(str::to_owned);
    if !arguments.first().is_some_and(|first| label(first).as_deref() == Some("version")) {
        return Vec::new();
    }
    arguments
        .into_iter()
        .filter(|argument| label(argument).is_some_and(|label| CONTEXT_CALLBACKS.contains(&label.as_str())))
        .filter_map(|argument| argument.children.last())
        .collect()
}
