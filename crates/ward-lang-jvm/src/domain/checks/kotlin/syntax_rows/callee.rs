//! The declarations of a file that a call can name: the parameters of functions and constructors,
//! and the arguments of a call as they map to them.
use super::{child, has_modifier, has_token, operand};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text};

/// The declarations that hold names; any other node with one child only wraps it.
const DECLARATIONS: [&str; 6] = [
    "functionDeclaration",
    "propertyDeclaration",
    "classDeclaration",
    "objectDeclaration",
    "companionObject",
    "secondaryConstructor",
];

/// One parameter of a declaration.
#[derive(Debug)]
pub(super) struct Param {
    name: String,
    vararg: bool,
    default: bool,
}

/// The parameters of a function or constructor that a call can name.
#[derive(Debug)]
pub(super) struct Signature {
    params: Vec<Param>,
}

/// The arguments of one call.
pub(super) struct Args {
    /// The arguments in the parentheses without a name.
    pub(super) unnamed: usize,
    /// The names of the arguments that have one.
    named: Vec<String>,
    /// Whether a lambda follows the parentheses.
    pub(super) trailing: bool,
}

impl Args {
    /// The arguments of a `callSuffix`.
    pub(super) fn of(suffix: &SyntaxNode) -> Self {
        let mut unnamed = 0;
        let mut named = Vec::new();
        for argument in values(suffix) {
            if has_token(argument, "=") {
                named.push(child(argument, "simpleIdentifier").map(text).unwrap_or_default());
            } else {
                unnamed += 1;
            }
        }
        Self { unnamed, named, trailing: child(suffix, "annotatedLambda").is_some() }
    }

    /// The number of arguments, the trailing lambda included.
    pub(super) fn count(&self) -> usize {
        self.unnamed + self.named.len() + usize::from(self.trailing)
    }
}

/// The `valueArgument` nodes of a `callSuffix`.
pub(super) fn values(suffix: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    child(suffix, "valueArguments")
        .into_iter()
        .flat_map(|list| list.children.iter())
        .filter(|argument| argument.kind == "valueArgument")
}

impl Signature {
    /// Whether a call with `args` can be a call of this declaration.
    pub(super) fn accepts(&self, args: &Args) -> bool {
        if args.named.iter().any(|name| !self.params.iter().any(|p| p.name == *name)) {
            return false;
        }
        let required = self.params.iter().filter(|p| !p.default && !p.vararg && !args.named.contains(&p.name)).count();
        let room = self.params.iter().any(|p| p.vararg) || args.count() <= self.params.len();
        room && required <= args.unnamed + usize::from(args.trailing)
    }

    /// How many of the unnamed arguments of a call could be written with a name: the elements of
    /// a `vararg`, from its position on, cannot.
    pub(super) fn nameable(&self, unnamed: usize) -> usize {
        self.params.iter().position(|p| p.vararg).map_or(unnamed, |at| unnamed.min(at))
    }

    /// Whether the last of `count` unnamed arguments is the one of the last parameter, and that
    /// parameter is no `vararg`: then it can follow the parentheses.
    pub(super) fn takes_last(&self, count: usize) -> bool {
        count == self.params.len() && !self.params.iter().any(|p| p.vararg)
    }
}

/// The declaration below the nodes that only wrap it, with or without its line end.
fn peel(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while !DECLARATIONS.contains(&current.kind.as_str()) {
        let mut parts = current.children.iter().filter(|c| !matches!(c.kind.as_str(), "anysemi" | "semi" | "comment"));
        let (Some(only), None) = (parts.next(), parts.next()) else { break };
        current = only;
    }
    current
}

/// The declarations written directly in `holder`: a file, a block or a class body.
pub(super) fn declarations(holder: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> + Clone {
    holder.children.iter().map(peel).filter(|node| DECLARATIONS.contains(&node.kind.as_str()))
}

/// The simple name of a declaration.
pub(super) fn name_of(declaration: &SyntaxNode) -> String {
    child(declaration, "identifier")
        .or_else(|| child(declaration, "simpleIdentifier"))
        .map(text)
        .unwrap_or_default()
}

fn is_vararg(parameter: &SyntaxNode) -> bool {
    has_modifier(parameter, "vararg")
        || parameter
            .children
            .iter()
            .filter(|c| c.kind == "parameterModifier")
            .flat_map(leaves)
            .any(|leaf| leaf_text(leaf) == "vararg")
}

/// The parameter written by `holder`, whose name is in `named`.
fn param(holder: &SyntaxNode, named: &SyntaxNode) -> Param {
    Param {
        name: child(named, "simpleIdentifier").map(text).unwrap_or_default(),
        vararg: is_vararg(holder),
        default: has_token(holder, "="),
    }
}

/// The parameters of a `functionValueParameters` list.
fn value_parameters(list: &SyntaxNode) -> Vec<Param> {
    list.children
        .iter()
        .filter_map(|part| match part.kind.as_str() {
            "functionValueParameter" => Some(param(part, child(part, "parameter").unwrap_or(part))),
            "parameter" => Some(param(part, part)),
            _ => None,
        })
        .collect()
}

/// The signature of a function declaration.
pub(super) fn function_signature(function: &SyntaxNode) -> Signature {
    Signature { params: child(function, "functionValueParameters").map(value_parameters).unwrap_or_default() }
}

/// The `classParameter` nodes of the primary constructor of a class.
pub(super) fn class_parameters(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(class, "primaryConstructor")
        .unwrap_or(class)
        .children
        .iter()
        .filter(|c| c.kind == "classParameters")
        .flat_map(|list| list.children.iter())
        .filter(|c| c.kind == "classParameter")
        .collect()
}

/// The signatures of the constructors of a class; none for an interface or an object.
pub(super) fn constructors(class: &SyntaxNode) -> Vec<Signature> {
    if class.kind != "classDeclaration" || has_token(class, "interface") {
        return Vec::new();
    }
    let secondary: Vec<Signature> = class_body(class)
        .flat_map(declarations)
        .filter(|declaration| declaration.kind == "secondaryConstructor")
        .map(function_signature)
        .collect();
    let primary = class_parameters(class);
    let has_primary = !primary.is_empty() || child(class, "primaryConstructor").is_some() || secondary.is_empty();
    let primary = has_primary.then(|| Signature { params: primary.into_iter().map(|p| param(p, p)).collect() });
    primary.into_iter().chain(secondary).collect()
}

/// The body of a class, an object or an enum class.
pub(super) fn class_body(class: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    class.children.iter().filter(|c| c.kind == "classBody" || c.kind == "enumClassBody")
}

/// Whether the last argument of a call is an unnamed lambda literal, and no lambda follows.
pub(super) fn ends_in_lambda(suffix: &SyntaxNode) -> bool {
    child(suffix, "annotatedLambda").is_none()
        && values(suffix).last().is_some_and(|argument| {
            argument.children.len() == 1 && operand(&argument.children[0]).kind == "functionLiteral"
        })
}
