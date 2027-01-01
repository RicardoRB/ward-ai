//! The typed checks of the Rust rules: each walks the file with the impl or trait around a node,
//! its function and the typed locals of that function.
use super::ascii;
use super::locals;
use super::names::{SEQUENCE, UNKNOWN, classify, declared_text, element, impl_type, is_impl};
use super::returns::{ReceiverTypes, ReturnTypes};
use crate::domain::trees::{child, children, count_tokens, find, name, text};
use ward_analysis_engine::domain::regex::StdBuiltin;
use regex::Captures;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The capture groups of the two names in `|x| *x` and in `|x| x.clone()`.
const DEREF_CLOSURE_GROUPS: (usize, usize) = (3, 4);
const CLONE_CLOSURE_GROUPS: (usize, usize) = (5, 6);

/// The impl or trait around a node, its function, and the typed locals of that function.
#[derive(Clone, Default)]
struct Context {
    owner: String,
    function: String,
    locals: BTreeMap<String, String>,
}

/// The receiver of a call: its classified type, the type text the source wrote, and where.
struct Receiver {
    ty: String,
    written: String,
    function: String,
}

/// What a check may ask about the place of the node it inspects.
struct Scope<'a> {
    root: &'a SyntaxNode,
    types: &'a ReceiverTypes,
    returns: &'a ReturnTypes,
    context: &'a Context,
}

impl Scope<'_> {
    /// The receiver `head` followed by the field `path` (empty or `.a.b`).
    fn receiver(&self, head: &str, path: &str) -> Receiver {
        let function = self.context.function.clone();
        if head == "self" {
            let ty = if path.is_empty() {
                self.context.owner.clone()
            } else {
                self.types.field_type(&self.context.owner, &path[1..])
            };
            return Receiver {
                ty: self.returns.aliased(&ty),
                written: UNKNOWN.to_owned(),
                function,
            };
        }
        match self.context.locals.get(head).filter(|_| path.is_empty()) {
            None => Receiver {
                ty: UNKNOWN.to_owned(),
                written: UNKNOWN.to_owned(),
                function,
            },
            Some(written) => Receiver {
                ty: self.returns.aliased(&classify(written)),
                written: written.clone(),
                function,
            },
        }
    }
}

/// Picks the span to report for a node, or none.
trait Target: Send + Sync {
    fn target(&self, node: &SyntaxNode, scope: &Scope) -> Option<Span>;
}

/// A typed check: a message and the target it reports.
struct TypedCheck<T> {
    message: String,
    target: T,
}

impl<T: Target> RuleCheck for TypedCheck<T> {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let types = ReceiverTypes::new(root);
        let returns = ReturnTypes::new(root);
        let mut walk = Walk {
            root,
            types: &types,
            returns: &returns,
            target: &self.target,
            seen: BTreeSet::new(),
            found: Vec::new(),
        };
        walk.visit(root, &Context::default());
        walk.found
            .into_iter()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

struct Walk<'a, T> {
    root: &'a SyntaxNode,
    types: &'a ReceiverTypes,
    returns: &'a ReturnTypes,
    target: &'a T,
    seen: BTreeSet<Span>,
    found: Vec<Span>,
}

impl<T: Target> Walk<'_, T> {
    fn visit(&mut self, node: &SyntaxNode, outer: &Context) {
        let entered = self.enter(node, outer);
        let context = entered.as_ref().unwrap_or(outer);
        let scope = Scope {
            root: self.root,
            types: self.types,
            returns: self.returns,
            context,
        };
        if let Some(span) = self.target.target(node, &scope)
            && self.seen.insert(span)
        {
            self.found.push(span);
        }
        node.children.iter().for_each(|c| self.visit(c, context));
    }

    fn enter(&self, node: &SyntaxNode, outer: &Context) -> Option<Context> {
        if is_impl(node) {
            return Some(Context {
                owner: impl_type(node),
                ..outer.clone()
            });
        }
        (node.kind == "function_").then(|| Context {
            owner: outer.owner.clone(),
            function: child(node, "identifier").map(name).unwrap_or_default(),
            locals: locals::of(node, &outer.owner, self.returns),
        })
    }
}

/// Reports an expression whose text matches one of the patterns, group 1 the receiver name and
/// group 2 its field path, when the receiver is typed as `accepts` wants.
struct ReceiverTarget {
    patterns: Vec<&'static LazyLock<StdBuiltin>>,
    accepts: fn(&Receiver, &Captures) -> bool,
}

impl Target for ReceiverTarget {
    fn target(&self, node: &SyntaxNode, scope: &Scope) -> Option<Span> {
        if node.kind != "expression" {
            return None;
        }
        let text = text(node);
        self.patterns.iter().find_map(|pattern| {
            let call = pattern.captures(&text)?;
            (self.accepts)(&scope.receiver(&call[1], &call[2]), &call).then_some(node.span)
        })
    }
}

static GET_FIRST: LazyLock<StdBuiltin> =
    LazyLock::new(|| ascii(r"^([A-Za-z_]\w*)((?:\.\w+)*)\.get\(0\)$"));
const LEN: &str = r"([A-Za-z_]\w*)((?:\.\w+)*)\.len\(\)";
static LEN_FIRST: LazyLock<StdBuiltin> =
    LazyLock::new(|| ascii(&format!("^{LEN}(?:==0|!=0|>0|>=1|<1)$")));
static ZERO_FIRST: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(&format!("^0(?:==|!=|<){LEN}$")));
// Java's `\3` and `\4` back references, which the `regex` crate lacks, are checked by `same_item`.
static MAP_CLONE: LazyLock<StdBuiltin> = LazyLock::new(|| {
    ascii(
        r"^([A-Za-z_]\w*)((?:\.\w+)*)\.iter\(\)\.map\((?:Clone::clone|ToOwned::to_owned|\|(\w+)\|\*(\w+)|\|(\w+)\|(\w+)\.clone\(\))\)$",
    )
});
static TYPE_PARAMETER: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^[A-Z]$"));
const WITH_IS_EMPTY: [&str; 7] = [
    SEQUENCE, "String", "str", "HashMap", "HashSet", "BTreeMap", "BTreeSet",
];

fn same_item(call: &Captures) -> bool {
    let pair = |(a, b): (usize, usize)| match (call.get(a), call.get(b)) {
        (Some(x), Some(y)) => Some(x.as_str() == y.as_str()),
        _ => None,
    };
    pair(DEREF_CLOSURE_GROUPS).or_else(|| pair(CLONE_CLOSURE_GROUPS)).unwrap_or(true)
}

fn typed(message: String, target: impl Target + 'static) -> Box<dyn RuleCheck> {
    Box::new(TypedCheck { message, target })
}

/// Reports `receiver.get(0)` where the receiver is a slice, array, `Vec` or `VecDeque`, as
/// Clippy's `get_first` does. The receiver's type is what the source states: a parameter, a `let`,
/// a loop or closure item, `self`, or a field of `self`.
pub struct GetFirstCheck;

impl GetFirstCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(
            message,
            ReceiverTarget {
                patterns: vec![&GET_FIRST],
                accepts: |receiver, _| receiver.ty == SEQUENCE,
            },
        )
    }
}

/// Reports a comparison of `receiver.len()` with zero where the receiver is a type of the standard
/// library that has `is_empty`, except in the body of an `is_empty` function.
pub struct LenZeroCheck;

impl LenZeroCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(
            message,
            ReceiverTarget {
                patterns: vec![&LEN_FIRST, &ZERO_FIRST],
                accepts: |receiver, _| {
                    WITH_IS_EMPTY.contains(&receiver.ty.as_str()) && receiver.function != "is_empty"
                },
            },
        )
    }
}

/// Reports `receiver.iter().map(..)` that only clones or dereferences its item, where the receiver
/// is a collection whose item type the source states. An item that is itself a reference, or a
/// bare type parameter, is left alone.
pub struct MapCloneCheck;

impl MapCloneCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(
            message,
            ReceiverTarget {
                patterns: vec![&MAP_CLONE],
                accepts: |receiver, call| {
                    let item = element(&receiver.written);
                    same_item(call)
                        && !item.is_empty()
                        && !item.starts_with('&')
                        && !TYPE_PARAMETER.is_match(&item)
                },
            },
        )
    }
}

static KEY_OR_VALUE_ONLY: LazyLock<StdBuiltin> =
    LazyLock::new(|| ascii(r"^\((?:_,[A-Za-z]\w*|[A-Za-z]\w*,_)\)$"));
static MAP_SOURCE: LazyLock<StdBuiltin> = LazyLock::new(|| {
    ascii(r"^(?:&(?:mut)?\*?([A-Za-z_]\w*)((?:\.\w+)*)|([A-Za-z_]\w*)((?:\.\w+)*)\.(?:iter|iter_mut)\(\))$")
});
const MAPS: [&str; 2] = ["HashMap", "BTreeMap"];

/// Reports `for (_, v) in map.iter()` and `for (k, _) in &map` where the source is a map that the
/// file states: a loop over a `Vec` of pairs, a slice or a map of another library has no `values`.
pub struct ForKvMapCheck;

impl ForKvMapCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(message, KvMapTarget)
    }
}

struct KvMapTarget;

impl Target for KvMapTarget {
    fn target(&self, node: &SyntaxNode, scope: &Scope) -> Option<Span> {
        if node.kind != "iteratorLoopExpression" {
            return None;
        }
        KEY_OR_VALUE_ONLY.is_match(&text(child(node, "pattern")?)).then_some(())?;
        let source = text(child(node, "expression")?);
        let call = MAP_SOURCE.captures(&source)?;
        let (head, path) = call.get(1).map_or_else(|| (&call[3], &call[4]), |head| (head.as_str(), &call[2]));
        MAPS.contains(&scope.receiver(head, path).ty.as_str()).then_some(node.span)
    }
}

static ITER_KV_MAP: LazyLock<StdBuiltin> = LazyLock::new(|| {
    ascii(
        r"^([A-Za-z_]\w*)((?:\.\w+)*)(?:\.clone\(\))?\.(?:iter|into_iter|iter_mut)\(\)\.map\(\|\((?:_,([A-Za-z]\w*)|([A-Za-z]\w*),_)\)\|([A-Za-z]\w*)\)$",
    )
});
/// Capture groups of `ITER_KV_MAP`: the name kept by `|(_, v)|`, by `|(k, _)|`, and the name returned.
const VALUE_BINDING_GROUP: usize = 3;
const KEY_BINDING_GROUP: usize = 4;
const RESULT_GROUP: usize = 5;
const KEYED: [&str; 3] = ["HashMap", "BTreeMap", "IndexMap"];

/// Reports `map.iter().map(|(_, v)| v)` and `map.iter().map(|(k, _)| k)` where the receiver is a
/// map that the file states: a `Vec` of pairs or a slice of tuples has no `values` or `keys`.
pub struct IterKvMapCheck;

impl IterKvMapCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(
            message,
            ReceiverTarget {
                patterns: vec![&ITER_KV_MAP],
                accepts: |receiver, call| {
                    let bound = call.get(VALUE_BINDING_GROUP).or_else(|| call.get(KEY_BINDING_GROUP)).map(|m| m.as_str());
                    bound == Some(&call[RESULT_GROUP]) && KEYED.contains(&receiver.ty.as_str())
                },
            },
        )
    }
}

static MANUAL_CONTAINS: LazyLock<StdBuiltin> = LazyLock::new(|| {
    ascii(
        r"^([A-Za-z_]\w*)((?:\.\w+)*)\.iter\(\)\.any\(\|([A-Za-z_]\w*)\|(&?)([A-Za-z_]\w*)==(&?)([A-Za-z_]\w*)\)$",
    )
});

/// Reports `items.iter().any(|x| x == wanted)` where the file states the item type of `items` and
/// the type of `wanted`, and `wanted` is a reference to an item: `contains` takes `&T`, so a
/// `Vec<String>` searched for a `&str` has no `contains` call to write.
pub struct ManualContainsCheck;

impl ManualContainsCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(message, ContainsTarget)
    }
}

struct ContainsTarget;

impl Target for ContainsTarget {
    fn target(&self, node: &SyntaxNode, scope: &Scope) -> Option<Span> {
        if node.kind != "expression" {
            return None;
        }
        let text = text(node);
        let call = MANUAL_CONTAINS.captures(&text)?;
        let (borrow, other) = if call[3] == call[5] && call[4].is_empty() {
            (&call[6], &call[7])
        } else if call[3] == call[7] && call[6].is_empty() {
            (&call[4], &call[5])
        } else {
            return None;
        };
        let item = element(&scope.receiver(&call[1], &call[2]).written);
        let wanted = scope.receiver(other, "").written;
        (!item.is_empty() && wanted != UNKNOWN && format!("{borrow}{wanted}") == format!("&{item}")).then_some(node.span)
    }
}

const CALLEE: &str = r"([A-Za-z_]\w*)";
static ANNOTATED: LazyLock<StdBuiltin> =
    LazyLock::new(|| ascii(&format!(r"^\|(\w+):([^|]+)\|{CALLEE}\((\w+)\)$")));
static ITEM: LazyLock<StdBuiltin> = LazyLock::new(|| {
    ascii(&format!(
        r"^([A-Za-z_]\w*)\.(iter|into_iter)\(\)\.(?:map|for_each|filter_map|flat_map|any|all)\(\|(\w+)\|{CALLEE}\((\w+)\)\)$"
    ))
});

/// Reports a closure that only passes its argument to a function of the file when the argument
/// has the type that the function takes, so that the function itself can be passed.
pub struct RedundantClosureCheck;

impl RedundantClosureCheck {
    /// The check with the message of each finding.
    pub fn boxed(message: String) -> Box<dyn RuleCheck> {
        typed(message, ClosureTarget)
    }
}

struct ClosureTarget;

impl Target for ClosureTarget {
    fn target(&self, node: &SyntaxNode, scope: &Scope) -> Option<Span> {
        if node.kind != "expression" {
            return None;
        }
        let text = text(node);
        // The two shapes start differently (`|` or a name), so at most one matches.
        let (argument, callee) = if let Some(annotated) = ANNOTATED.captures(&text) {
            (annotated[1] == annotated[4])
                .then(|| (annotated[2].to_owned(), annotated[3].to_owned()))?
        } else {
            let item = ITEM.captures(&text)?;
            (item[3] == item[5]).then(|| (item_type(&item, scope), item[4].to_owned()))?
        };
        let closure = find(node, "closureExpression")?;
        let same = !argument.is_empty()
            && free_functions(scope.root).get(&callee) == Some(&argument);
        same.then_some(closure.span)
    }
}

fn item_type(item: &Captures, scope: &Scope) -> String {
    let written = scope.receiver(&item[1], "").written;
    let element = element(&written);
    if element.is_empty() || written.starts_with("&mut") {
        return UNKNOWN.to_owned();
    }
    let borrowed = &item[2] != "into_iter" || written.starts_with('&');
    if borrowed { format!("&{element}") } else { element }
}

/// The type of the one parameter of each function of the file that is not a method.
fn free_functions(root: &SyntaxNode) -> BTreeMap<String, String> {
    let mut types = BTreeMap::new();
    collect(root, &mut types, &mut BTreeSet::new());
    types
}

/// Whether the attribute is `track_caller`, alone or under a `cfg_attr`; a string or a comment that says it is not.
fn tracks_caller(attribute: &SyntaxNode) -> bool {
    let Some(attr) = child(attribute, "attr") else { return false };
    let path = child(attr, "simplePath").map(text).unwrap_or_default();
    path == "track_caller" || path == "cfg_attr" && count_tokens(attr, "NON_KEYWORD_IDENTIFIER", "track_caller") > 0
}

fn collect(node: &SyntaxNode, types: &mut BTreeMap<String, String>, names: &mut BTreeSet<String>) {
    if is_impl(node) || node.kind == "trait_" {
        return;
    }
    // A function that reports where it is called from moves that place when it is passed instead of called.
    if node.kind == "item" && children(node, "outerAttribute").any(tracks_caller) {
        if let Some(function_name) = find(node, "function_").and_then(|f| child(f, "identifier")) {
            let key = name(function_name);
            types.remove(&key);
            names.insert(key);
        }
        return;
    }
    if node.kind == "function_" {
        record(node, types, names);
    }
    node.children.iter().for_each(|c| collect(c, types, names));
}

fn record(function: &SyntaxNode, types: &mut BTreeMap<String, String>, names: &mut BTreeSet<String>) {
    let Some(function_name) = child(function, "identifier") else {
        return;
    };
    let key = name(function_name);
    if !names.insert(key.clone()) {
        types.remove(&key);
        return;
    }
    let Some(parameters) = child(function, "functionParameters") else {
        return;
    };
    let params: Vec<&SyntaxNode> = children(parameters, "functionParam").collect();
    if params.len() == 1 && child(parameters, "selfParam").is_none()
        && let Some(pattern) = child(params[0], "functionParamPattern")
    {
        types.insert(key, declared_text(pattern));
    }
}
