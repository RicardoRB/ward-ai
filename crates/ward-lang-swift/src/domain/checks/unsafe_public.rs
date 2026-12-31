//! `swift-unsafe-public-function`: a public function that uses unchecked memory. What only a C
//! callback does is left out: C calls it with the context it was given, so no argument of the
//! public function reaches it. A function that takes a pointer can pass it to C as that context,
//! so nothing of such a function is left out.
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

/// The callback types of the C frameworks of Apple.
const C_CALLBACK_TYPES: [&str; 16] = [
    "SCNetworkReachabilityCallBack",
    "SCDynamicStoreCallBack",
    "SCPreferencesCallBack",
    "CFMachPortCallBack",
    "CFMachPortInvalidationCallBack",
    "CFSocketCallBack",
    "CFRunLoopObserverCallBack",
    "CFRunLoopTimerCallBack",
    "CFNotificationCallback",
    "CFFileDescriptorCallBack",
    "CFMessagePortCallBack",
    "CFReadStreamClientCallBack",
    "CFWriteStreamClientCallBack",
    "FSEventStreamCallback",
    "CGEventTapCallBack",
    "CVDisplayLinkOutputCallback",
];

/// The context structures of those frameworks, whose callbacks C calls.
const C_CONTEXTS: [&str; 12] = [
    "SCNetworkReachabilityContext",
    "SCDynamicStoreContext",
    "SCPreferencesContext",
    "CFRunLoopSourceContext",
    "CFRunLoopObserverContext",
    "CFRunLoopTimerContext",
    "CFSocketContext",
    "CFMachPortContext",
    "CFMessagePortContext",
    "CFFileDescriptorContext",
    "CFStreamClientContext",
    "FSEventStreamContext",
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
                child(function, "function_body").is_some_and(|body| {
                    let left_out = if declared.takes_a_pointer(function) { Vec::new() } else { declared.called_by_c(body) };
                    uses_unchecked(body, &left_out)
                })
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
    /// The type aliases of the file that hold a pointer.
    pointers: HashSet<String>,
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
        Self { types, c_functions, pointers: pointer_aliases(root) }
    }

    /// Whether the written type of a parameter of `function` holds a pointer.
    fn takes_a_pointer(&self, function: &SyntaxNode) -> bool {
        function
            .children
            .iter()
            .filter(|part| part.kind != "function_body")
            .flat_map(|part| descendants(part, "parameter"))
            .any(|parameter| holds_pointer(parameter, &self.pointers))
    }

    /// Whether a written type is a C function: by its convention, by an alias of the file that has
    /// it, or by the name a C framework gives a callback type that the file does not declare.
    fn is_c_function(&self, annotation: &str) -> bool {
        let name = annotation.trim_start_matches(':').trim_end_matches(['?', '!']);
        annotation.contains("@convention(c)")
            || self.c_functions.contains(name)
            || C_CALLBACK_TYPES.contains(&name) && !self.types.contains(name)
    }

    /// The values that `node` hands to C as a callback: what a constant of a C function type
    /// starts as, and the callbacks of a context.
    fn callback_value<'a>(&self, node: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        match node.kind.as_str() {
            "pattern_initializer" => {
                let typed = child(node, "pattern")
                    .is_some_and(|pattern| descendants(pattern, "type_annotation").iter().any(|a| self.is_c_function(&compact(a))));
                child(node, "initializer").filter(|_| typed).and_then(|i| child(i, "expression")).into_iter().collect()
            }
            "postfix_expression" => self.context_callbacks(node),
            _ => Vec::new(),
        }
    }

    /// The parts of `body` that only C calls: the closures it hands over, and the nested functions
    /// it hands over by name. None when the body also calls or keeps one of them, since an argument
    /// of the public function can then reach it.
    fn called_by_c<'a>(&self, body: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        let mut found = Vec::new();
        let mut handed = HashSet::new();
        self.collect_handed(body, &mut found, &mut handed);
        found.extend(descendants(body, "function_declaration").into_iter().filter(|nested| {
            child(nested, "function_name").is_some_and(|name| handed.contains(&compact(name)))
        }));
        let mut names = handed;
        let mut contexts = Vec::new();
        for binding in descendants(body, "pattern_initializer") {
            let Some(value) = child(binding, "initializer").and_then(|i| child(i, "expression")) else { continue };
            let Some(name) = child(binding, "pattern").and_then(|p| leaves(p).first().copied()).and_then(token) else { continue };
            if !self.callback_value(binding).is_empty() {
                names.insert(name.to_owned());
            }
            if C_CONTEXTS.iter().any(|context| compact(value).starts_with(&format!("{context}("))) {
                contexts.push(name.to_owned());
            }
        }
        let written = compact(body);
        let calls_a_member = contexts.iter().any(|context| {
            CONTEXT_CALLBACKS.iter().any(|member| written.contains(&format!("{context}.{member}")))
        });
        if calls_a_member || used_otherwise(body, &found, &names, self) {
            return Vec::new();
        }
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

    /// The `retain:`, `release:` and `copyDescription:` of a context of a C framework.
    fn context_callbacks<'a>(&self, call: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        let [callee, arguments] = call.children.as_slice() else { return Vec::new() };
        let context = compact(callee);
        if arguments.kind != "function_call_argument_clause" || !C_CONTEXTS.contains(&context.as_str()) || self.types.contains(&context) {
            return Vec::new();
        }
        descendants(arguments, "function_call_argument")
            .into_iter()
            .filter(|argument| {
                leaves(argument).first().copied().and_then(token).is_some_and(|label| CONTEXT_CALLBACKS.contains(&label))
            })
            .filter_map(|argument| argument.children.last())
            .collect()
    }
}

/// Whether a token of `node` names a pointer type, or one of the aliases that hold one.
fn holds_pointer(node: &SyntaxNode, aliases: &HashSet<String>) -> bool {
    leaves(node).into_iter().filter_map(token).any(|name| {
        name.contains("Unsafe") && name.ends_with("Pointer")
            || matches!(name, "OpaquePointer" | "Unmanaged" | "CVaListPointer")
            || aliases.contains(name)
    })
}

/// The names of the file's type aliases that hold a pointer, also through another alias.
fn pointer_aliases(root: &SyntaxNode) -> HashSet<String> {
    let declarations = descendants(root, "typealias_declaration");
    let mut found = HashSet::new();
    loop {
        let more: Vec<String> = declarations
            .iter()
            .filter(|alias| holds_pointer(alias, &found))
            .filter_map(|alias| child(alias, "typealias_name").map(compact))
            .filter(|name| !found.contains(name))
            .collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// Whether `node` writes one of `names` other than to declare it, to hand it over as an argument,
/// or to start a C constant with it; the parts that C calls are left aside.
fn used_otherwise(node: &SyntaxNode, skipped: &[&SyntaxNode], names: &HashSet<String>, declared: &Declared) -> bool {
    if skipped.iter().any(|part| std::ptr::eq(*part, node)) {
        return false;
    }
    let handed_over = match node.kind.as_str() {
        "function_call_argument" => node.children.last().is_some_and(|value| names.contains(&compact(value))),
        "pattern" | "function_name" => true,
        "pattern_initializer" => {
            declared.callback_value(node).first().is_some_and(|value| names.contains(&compact(value)))
        }
        _ => false,
    };
    if handed_over {
        return false;
    }
    token(node).is_some_and(|text| names.contains(text)) || node.children.iter().any(|child| used_otherwise(child, skipped, names, declared))
}

/// Whether `node` uses unchecked memory outside the parts in `skipped`.
fn uses_unchecked(node: &SyntaxNode, skipped: &[&SyntaxNode]) -> bool {
    if skipped.iter().any(|part| std::ptr::eq(*part, node)) {
        return false;
    }
    token(node).is_some_and(|text| UNSAFE.contains(&text)) || node.children.iter().any(|child| uses_unchecked(child, skipped))
}
