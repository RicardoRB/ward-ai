//! The tree queries the symbol checks share: calls with their arguments, function arguments, and the
//! names of declarations.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, visits};

const FUNCTION_KINDS: [&str; 5] =
    ["arrowFunctionDeclaration", "functionDeclaration", "anonymousFunction", "propertyMemberDeclaration", "functionExpression"];

/// A call `callee(arguments)` whose callee is a name or a dotted name.
pub struct Call<'t> {
    /// The callee as written: `useEffect` or `React.useEffect`.
    pub callee: String,
    /// Where the callee starts.
    pub callee_span: Span,
    /// The argument expressions.
    pub arguments: Vec<&'t SyntaxNode>,
    /// The nodes above the call node, root first.
    pub ancestors: Vec<&'t SyntaxNode>,
}

/// Every call under `root`, in source order.
pub fn calls(root: &SyntaxNode) -> Vec<Call<'_>> {
    visits(root, &|kind| kind == "arguments")
        .into_iter()
        .filter_map(|visit| {
            let call = visit.parent()?;
            let callee = call.children.first()?;
            let name = dotted_name(callee)?;
            let span = first_leaf_span(callee)?;
            let arguments = visit
                .node
                .children
                .iter()
                .flat_map(|child| match child.kind.as_str() {
                    // the TypeScript tree wraps the arguments in a list, the JavaScript tree does not
                    "argumentList" => child.children.iter().collect::<Vec<_>>(),
                    _ => vec![child],
                })
                .filter(|argument| argument.kind == "argument")
                .filter_map(|argument| argument.children.iter().find(|child| child.kind == "singleExpression"))
                .collect();
            let mut ancestors = visit.ancestors;
            ancestors.pop();
            Some(Call { callee: name, callee_span: span, arguments, ancestors })
        })
        .collect()
}

fn first_leaf_span(node: &SyntaxNode) -> Option<Span> {
    ward_analysis_engine::domain::check::first_leaf(node).map(|leaf| leaf.span)
}

/// `a` or `a.b.c` when `node` is exactly that.
pub fn dotted_name(node: &SyntaxNode) -> Option<String> {
    // `useState<string>` and `React.useState<string>` are the callee with its type arguments beside it
    if let Some((last, rest)) = node.children.split_last()
        && matches!(last.kind.as_str(), "typeArguments" | "typeGeneric")
    {
        if let [inner] = rest {
            return dotted_name(inner);
        }
        return dotted_text(rest.iter().map(ward_analysis_engine::domain::check::text).collect());
    }
    dotted_text(ward_analysis_engine::domain::check::text(node))
}

fn dotted_text(text: String) -> Option<String> {
    let valid = !text.is_empty()
        && text.split('.').all(|part| {
            let mut chars = part.chars();
            chars.next().is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$')
                && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        });
    valid.then_some(text)
}

/// The function an argument expression is, when it is an arrow function or a function expression.
pub fn function_of(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    argument.children.iter().find(|child| child.kind == "anonymousFunction")
}

/// Whether the node is a function-like construct.
pub fn is_function(node: &SyntaxNode) -> bool {
    FUNCTION_KINDS.contains(&node.kind.as_str())
}

/// The name a `variableDeclaration` or `functionDeclaration` binds, when it binds one name.
pub fn declared_name(node: &SyntaxNode) -> Option<String> {
    // the JavaScript tree holds the pattern of a declaration in `assignable`, the TypeScript tree in
    // `identifierOrKeyWord` when it is a plain name
    let holder = match node.kind.as_str() {
        "variableDeclaration" => node.children.iter().find(|child| matches!(child.kind.as_str(), "identifierOrKeyWord" | "assignable"))?,
        "functionDeclaration" => node.children.iter().find(|child| child.kind == "identifier")?,
        _ => return None,
    };
    let leaves = ward_analysis_engine::domain::check::leaves(holder);
    (leaves.len() == 1).then(|| leaf_text(leaves[0]).to_owned())
}

/// Whether `name` is a hook name: `use` followed by an uppercase letter.
pub fn is_hook_name(name: &str) -> bool {
    name.strip_prefix("use").and_then(|rest| rest.chars().next()).is_some_and(char::is_uppercase)
}
