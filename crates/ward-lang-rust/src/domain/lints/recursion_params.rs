//! A parameter, or `self`, that a function uses only to pass it on to its own recursive calls.
//!
//! shortcut: only a free function, an inherent method or an associated function, called by `name(..)`,
//! `self.name(..)` or `Self::name(..)`; a parameter passed in another position, or wrapped, counts as used; upgrade
//! with the call graph when mutual recursion is worth finding.
use super::Found;
use crate::domain::trees::{child, children, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Attributes that leave the body of a function as it is written; another attribute may expand it into uses of the
/// parameters.
const PLAIN_ATTRIBUTES: [&str; 10] =
    ["inline", "must_use", "cfg", "allow", "warn", "deny", "expect", "doc", "track_caller", "deprecated"];

pub(super) fn only_used_in_recursion(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, Impls::Everywhere, false, &mut |function, in_impl| found.extend(unused_parameters(function, in_impl)));
    found
}

pub(super) fn self_only_used_in_recursion(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, Impls::Inherent, false, &mut |function, in_impl| found.extend(unused_self(function, in_impl)));
    found
}

/// Which impls the functions come from: a trait fixes the signature of its methods, so `self` stays there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Impls {
    Everywhere,
    Inherent,
}

/// Calls `check` for each function, with whether an impl or a trait holds it.
fn visit(node: &SyntaxNode, impls: Impls, in_impl: bool, check: &mut impl FnMut(&SyntaxNode, bool)) {
    let in_trait = matches!(node.kind.as_str(), "trait_" | "traitImpl");
    if in_trait && impls == Impls::Inherent {
        return;
    }
    if node.kind == "function_" {
        check(node, in_impl);
    }
    let inside = node.kind != "function_" && (in_impl || in_trait || node.kind == "inherentImpl");
    node.children.iter().for_each(|c| visit(c, impls, inside, check));
}

fn is_plain(function: &SyntaxNode) -> bool {
    children(function, "outerAttribute").all(|attribute| {
        let written = text(attribute);
        let head = written.trim_start_matches("#[").split(['(', ']', ' ', '=']).next().unwrap_or("");
        PLAIN_ATTRIBUTES.contains(&head)
    })
}

/// The function name and its body, for a function whose attributes leave the body alone.
fn recursive_parts(function: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let own = name(child(function, "identifier")?);
    is_plain(function).then_some(())?;
    Some((own, child(function, "blockExpression")?))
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

fn unused_parameters(function: &SyntaxNode, in_impl: bool) -> Vec<Found> {
    let Some((own, body)) = recursive_parts(function) else { return Vec::new() };
    let method = child(function, "functionParameters").is_some_and(|p| child(p, "selfParam").is_some());
    let shape = Shape { own: &own, method, associated: in_impl };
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

fn unused_self(function: &SyntaxNode, in_impl: bool) -> Vec<Found> {
    let Some((own, body)) = recursive_parts(function) else { return Vec::new() };
    let selfish = child(function, "functionParameters").and_then(|p| child(p, "selfParam"));
    let Some(selfish) = selfish.filter(|_| in_impl) else { return Vec::new() };
    let mut tally = Tally::default();
    tally.walk(body, &Shape { own: &own, method: true, associated: true }, &Wanted::SelfValue);
    if tally.recursive > 0 && tally.other == 0 { vec![Found::sure(selfish.span)] } else { Vec::new() }
}

/// How the function can be called by name.
struct Shape<'a> {
    own: &'a str,
    method: bool,
    associated: bool,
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
            let reaches = shape.method && text(segment) == shape.own && text(receiver) == "self";
            reaches.then(|| Call { arguments: arguments(rest) })
        }
        [callee, open, rest @ ..] if open.kind == "'('" => {
            let spelled = text(callee);
            let reaches = if shape.associated { spelled == format!("Self::{}", shape.own) } else { spelled == shape.own };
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
