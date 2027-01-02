//! A parameter, or `self`, that a function uses only to pass it on to its own recursive calls.
//!
//! shortcut: only a free function, an inherent method or an associated function, called by `name(..)`,
//! `self.name(..)` or `Self::name(..)`; a parameter passed in another position, or wrapped, counts as used; upgrade
//! with the call graph when mutual recursion is worth finding. In a trait impl the type may have an inherent method
//! of the same name, so only the call by the trait's path counts there; upgrade by resolving the call with the facts.
//! A `use`, nested function or `let` of the function's name in the body hides it from the call.
use super::Found;
use crate::domain::trees::{child, children, count_tokens, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Attributes that leave the body of a function as it is written; another attribute may expand it into uses of the
/// parameters.
const PLAIN_ATTRIBUTES: [&str; 10] =
    ["inline", "must_use", "cfg", "allow", "warn", "deny", "expect", "doc", "track_caller", "deprecated"];

/// A parameter that a function uses only in its own recursive calls.
pub(crate) fn only_used_in_recursion(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, Impls::Everywhere, &Holder::Nothing, true, &mut |function, holder, plain| {
        found.extend(unused_parameters(function, holder, plain));
    });
    found
}

/// A `self` that a method uses only in its own recursive calls.
pub(crate) fn self_only_used_in_recursion(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, Impls::Inherent, &Holder::Nothing, true, &mut |function, holder, plain| {
        found.extend(unused_self(function, holder, plain));
    });
    found
}

/// Which impls the functions come from: a trait fixes the signature of its methods, so `self` stays there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Impls {
    Everywhere,
    Inherent,
}

/// What holds a function.
#[derive(Clone, PartialEq, Eq)]
enum Holder {
    Nothing,
    /// An inherent impl or a trait, whose own methods a call by `Self::name` reaches.
    Own,
    /// An impl of the trait written here.
    TraitImpl(String),
}

/// Calls `check` for each function, with what holds it and whether the attributes of its item leave its body alone.
fn visit(node: &SyntaxNode, impls: Impls, holder: &Holder, plain: bool, check: &mut impl FnMut(&SyntaxNode, &Holder, bool)) {
    let in_trait = matches!(node.kind.as_str(), "trait_" | "traitImpl");
    if in_trait && impls == Impls::Inherent {
        return;
    }
    let plain = if matches!(node.kind.as_str(), "item" | "associatedItem") { is_plain(node) } else { plain };
    if node.kind == "function_" {
        check(node, holder, plain);
    }
    let inside = match node.kind.as_str() {
        "function_" => Holder::Nothing,
        "traitImpl" => Holder::TraitImpl(child(node, "typePath").map(text).unwrap_or_default()),
        "trait_" | "inherentImpl" => Holder::Own,
        _ => holder.clone(),
    };
    node.children.iter().for_each(|c| visit(c, impls, &inside, plain, check));
}

/// Whether the outer attributes of an item (they are children of the item, not of its function) leave its body alone.
fn is_plain(item: &SyntaxNode) -> bool {
    children(item, "outerAttribute").all(|attribute| {
        let written = text(attribute);
        let head = written.trim_start_matches("#[").split(['(', ']', ' ', '=']).next().unwrap_or("");
        PLAIN_ATTRIBUTES.contains(&head)
    })
}

/// The function name and its body, for a function whose attributes leave the body alone.
fn recursive_parts(function: &SyntaxNode, plain: bool) -> Option<(String, &SyntaxNode)> {
    let own = name(child(function, "identifier")?);
    plain.then_some(())?;
    let body = child(function, "blockExpression")?;
    (!hides(body, &own)).then_some(())?;
    Some((own, body))
}

/// Whether the body brings another thing named `own` into scope: a `use` of it, a nested function or a `let`, so a
/// call by that name may not reach the function.
fn hides(node: &SyntaxNode, own: &str) -> bool {
    let hidden = match node.kind.as_str() {
        "useDeclaration" => count_tokens(node, "NON_KEYWORD_IDENTIFIER", own) > 0,
        "function_" => child(node, "identifier").is_some_and(|n| name(n) == own),
        "letStatement" => child(node, "patternNoTopAlt").is_some_and(|p| text(p) == own),
        _ => false,
    };
    hidden || node.children.iter().any(|c| hides(c, own))
}

/// The parameters bound to a plain name, with their position among the parameters after `self`.
fn parameters(function: &SyntaxNode) -> Vec<(usize, String, &SyntaxNode)> {
    let list = child(function, "functionParameters").into_iter().flat_map(|p| children(p, "functionParam"));
    list.enumerate()
        .filter_map(|(position, param)| {
            let pattern = child(child(param, "functionParamPattern")?, "pattern")?;
            let plain = child(child(pattern, "patternNoTopAlt")?, "patternWithoutRange")?;
            let binding = child(plain, "identifierPattern")?;
            Some((position, name(child(binding, "identifier")?), binding))
        })
        .collect()
}

fn unused_parameters(function: &SyntaxNode, holder: &Holder, plain: bool) -> Vec<Found> {
    let Some((own, body)) = recursive_parts(function, plain) else { return Vec::new() };
    let method = child(function, "functionParameters").is_some_and(|p| child(p, "selfParam").is_some());
    let shape = Shape { own: &own, method, holder };
    parameters(function)
        .into_iter()
        .filter(|(_, spelled, _)| !spelled.starts_with('_'))
        .filter(|(position, spelled, _)| {
            let mut tally = Tally::default();
            tally.walk(body, &shape, &Wanted::Parameter { position: *position, spelled });
            tally.recursive > 0 && tally.other == 0
        })
        .map(|(_, _, binding)| Found::sure(binding.span))
        .collect()
}

fn unused_self(function: &SyntaxNode, holder: &Holder, plain: bool) -> Vec<Found> {
    let Some((own, body)) = recursive_parts(function, plain) else { return Vec::new() };
    let selfish = child(function, "functionParameters").and_then(|p| child(p, "selfParam"));
    let Some(selfish) = selfish.filter(|_| *holder != Holder::Nothing) else { return Vec::new() };
    let mut tally = Tally::default();
    tally.walk(body, &Shape { own: &own, method: true, holder }, &Wanted::SelfValue);
    if tally.recursive > 0 && tally.other == 0 { vec![Found::sure(selfish.span)] } else { Vec::new() }
}

/// How the function can be called by name.
struct Shape<'a> {
    own: &'a str,
    method: bool,
    holder: &'a Holder,
}

/// What a tally looks for.
enum Wanted<'a> {
    Parameter { position: usize, spelled: &'a str },
    SelfValue,
}

/// The uses of a name in a body: in a recursive call at its own place, and anywhere else.
#[derive(Default)]
struct Tally {
    recursive: usize,
    other: usize,
}

impl Tally {
    fn walk(&mut self, node: &SyntaxNode, shape: &Shape<'_>, wanted: &Wanted<'_>) {
        if let Some(call) = recursive_call(node, shape) {
            return self.call(&call, shape, wanted);
        }
        if node.children.is_empty() {
            self.other += usize::from(is_use(node, wanted));
        }
        let mut previous: Option<&SyntaxNode> = None;
        for c in &node.children {
            let member = previous.is_some_and(|p| p.kind == "'.'") && matches!(c.kind.as_str(), "identifier" | "pathExprSegment");
            if !member {
                self.walk(c, shape, wanted);
            }
            previous = Some(c);
        }
    }

    /// The arguments of a recursive call are checked at their place; the callee is not a use.
    fn call(&mut self, call: &Call<'_>, shape: &Shape<'_>, wanted: &Wanted<'_>) {
        for (position, argument) in call.arguments.iter().enumerate() {
            match wanted {
                Wanted::Parameter { position: at, spelled } if position == *at && is_name(argument, spelled) => {
                    self.recursive += 1;
                }
                _ => self.walk(argument, shape, wanted),
            }
        }
        self.recursive += usize::from(matches!(wanted, Wanted::SelfValue));
    }
}

/// Whether a leaf is a use of what a tally looks for.
fn is_use(leaf: &SyntaxNode, wanted: &Wanted<'_>) -> bool {
    match wanted {
        Wanted::Parameter { spelled, .. } => match leaf.kind.as_str() {
            "NON_KEYWORD_IDENTIFIER" => text(leaf) == *spelled,
            "STRING_LITERAL" => inline_use(&text(leaf), spelled),
            _ => false,
        },
        Wanted::SelfValue => leaf.kind == "'self'",
    }
}

/// The arguments of a call that reaches the function itself, after the receiver.
struct Call<'a> {
    arguments: Vec<&'a SyntaxNode>,
}

/// The call that `node` is, when it reaches the function by `self.name(..)`, `Self::name(self, ..)` or, for a plain
/// function, `name(..)`, and for an associated function `Self::name(..)`.
fn recursive_call<'a>(node: &'a SyntaxNode, shape: &Shape<'_>) -> Option<Call<'a>> {
    if node.kind != "expression" {
        return None;
    }
    match node.children.as_slice() {
        [receiver, dot, segment, open, rest @ ..] if dot.kind == "'.'" && open.kind == "'('" => {
            let reaches = shape.method
                && !matches!(shape.holder, Holder::TraitImpl(_))
                && text(segment) == shape.own
                && text(receiver) == "self";
            reaches.then(|| Call { arguments: arguments(rest) })
        }
        [callee, open, rest @ ..] if open.kind == "'('" => {
            let spelled = text(callee);
            let reaches = reaches_by_path(&spelled, shape);
            let mut arguments = arguments(rest);
            if shape.method {
                (arguments.first().is_some_and(|first| text(first) == "self")).then_some(())?;
                arguments.remove(0);
            }
            reaches.then_some(Call { arguments })
        }
        _ => None,
    }
}

/// Whether a callee written as `spelled` surely names the function: by its name for a free function, by `Self::` in an
/// inherent impl or a trait, and by the trait's path in an impl of it.
fn reaches_by_path(spelled: &str, shape: &Shape<'_>) -> bool {
    match shape.holder {
        Holder::Nothing => spelled == shape.own,
        Holder::Own => spelled == format!("Self::{}", shape.own),
        Holder::TraitImpl(interface) => {
            spelled == format!("{interface}::{}", shape.own) || spelled == format!("<Selfas{interface}>::{}", shape.own)
        }
    }
}

fn arguments(rest: &[SyntaxNode]) -> Vec<&SyntaxNode> {
    rest.iter().find(|c| c.kind == "callParams").map(|p| children(p, "expression").collect()).unwrap_or_default()
}

/// Whether an expression is the bare name.
fn is_name(node: &SyntaxNode, spelled: &str) -> bool {
    node.children.len() == 1 && node.children[0].kind == "pathExpression" && text(node) == spelled
}

/// Whether a string literal names the variable in a format placeholder.
fn inline_use(literal: &str, spelled: &str) -> bool {
    ["}", ":"].iter().any(|end| literal.contains(&format!("{{{spelled}{end}")))
}
