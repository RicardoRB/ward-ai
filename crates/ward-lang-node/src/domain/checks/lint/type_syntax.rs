//! The syntax checks of type annotations: type parameters and arguments, promise-returning
//! functions, return types wider than the literals returned, and mutable parameter types.

use super::text::{children_of, has_token, is_token, leaves, nodes_of, text_of};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const TYPE_PARAMETERS: &str = "typeParameters";
const TYPE_ANNOTATION: &str = "typeAnnotation";
const ARROW: &str = "arrowFunctionDeclaration";
const ARROW_BODY: &str = "arrowFunctionBody";

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The type parameters of a generic node: each with its name, its node and the nodes that read
/// other types (constraint and default).
fn type_parameters(holder: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    children_of(holder, TYPE_PARAMETERS)
        .into_iter()
        .flat_map(|list| nodes_of(list, "typeParameter"))
        .filter_map(|parameter| parameter.children.first().map(|name| (text_of(name), parameter)))
        .collect()
}

/// Reports a type parameter of a function that its signature uses once, so that it relates
/// nothing to another type.
#[derive(Debug, Clone)]
pub struct UnnecessaryTypeParametersCheck {
    message: String,
}

impl UnnecessaryTypeParametersCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

const TYPE_OPERATORS: [&str; 7] = ["keyof", "typeof", "infer", "extends", "in", "is", "asserts"];

/// How many times the signature of `holder` names `name`: in its parameters, its return type
/// and the constraints and defaults of the type parameters.
fn uses(holder: &SyntaxNode, name: &str) -> usize {
    holder
        .children
        .iter()
        .filter(|child| child.kind != ARROW_BODY)
        .flat_map(|child| nodes_of(child, "typeName"))
        .filter(|reference| text_of(reference) == name)
        .count()
}

/// Whether a parameter passes `name` to a generic type, as `Map<string, T>` does: replacing the
/// parameter there changes what the signature accepts. An array of `T` accepts what an array of
/// `unknown` does.
fn types_a_generic(holder: &SyntaxNode, name: &str) -> bool {
    holder
        .children
        .iter()
        .filter(|child| ![TYPE_ANNOTATION, TYPE_PARAMETERS, ARROW_BODY].contains(&child.kind.as_str()))
        .flat_map(|child| nodes_of(child, "typeReference"))
        .filter(|reference| {
            children_of(reference, "typeName").first().is_none_or(|generic| !["Array", "ReadonlyArray"].contains(&text_of(generic).as_str()))
        })
        .flat_map(|reference| children_of(reference, "typeGeneric"))
        .flat_map(|arguments| nodes_of(arguments, "typeName"))
        .any(|argument| text_of(argument) == name)
}

/// Whether the return type is declared and no parameter has a default value: otherwise the type
/// parameter may be used by the inferred return type or the default, which the signature does not show.
fn is_fully_declared(holder: &SyntaxNode) -> bool {
    !children_of(holder, TYPE_ANNOTATION).is_empty()
        && !["requiredParameter", "optionalParameter", "formalParameterArg"]
            .into_iter()
            .flat_map(|kind| nodes_of(holder, kind))
            .any(|parameter| {
                parameter.children.iter().any(|child| child.kind == "initializer" || is_token(Some(child), "="))
            })
}

/// Whether the signature has a type operator that gives a single use more meaning.
fn has_type_operator(holder: &SyntaxNode) -> bool {
    holder
        .children
        .iter()
        .filter(|child| child.kind != TYPE_PARAMETERS && child.kind != ARROW_BODY)
        .flat_map(leaves)
        .any(|leaf| TYPE_OPERATORS.contains(&text_of(leaf).as_str()))
}

impl RuleCheck for UnnecessaryTypeParametersCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let holders = nodes_of(root, "callSignature").into_iter().chain(nodes_of(root, ARROW));
        holders
            .filter(|holder| is_fully_declared(holder) && !has_type_operator(holder))
            .flat_map(|holder| {
                type_parameters(holder)
                    .into_iter()
                    .filter(move |(name, _)| uses(holder, name) == 1 && !types_a_generic(holder, name))
                    .map(|(_, parameter)| RuleMatch::at(parameter.span, self.message.clone()))
            })
            .collect()
    }
}

/// Reports a type argument equal to the default of its type parameter, for the generic types the
/// file declares.
#[derive(Debug, Clone)]
pub struct UnnecessaryTypeArgumentsCheck {
    message: String,
}

impl UnnecessaryTypeArgumentsCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The defaults of the type parameters of each generic type of the file, by its name; a name
/// declared twice (a merge) has none.
fn defaults(root: &SyntaxNode) -> BTreeMap<String, Vec<Option<String>>> {
    let mut found: BTreeMap<String, Option<Vec<Option<String>>>> = BTreeMap::new();
    for kind in ["interfaceDeclaration", "classDeclaration", "typeAliasDeclaration"] {
        for declaration in nodes_of(root, kind) {
            let Some(name) = children_of(declaration, "identifier").first().map(|name| text_of(name)) else {
                continue;
            };
            let parameters = type_parameters(declaration);
            let names: Vec<&String> = parameters.iter().map(|(name, _)| name).collect();
            let listed = parameters
                .iter()
                .map(|(_, parameter)| {
                    let default = children_of(parameter, "typeArgument").into_iter().next()?;
                    let own = leaves(default).into_iter().any(|leaf| names.contains(&&text_of(leaf)));
                    (!own).then(|| compact(&text_of(default)))
                })
                .collect();
            let merged = found.contains_key(&name);
            found.insert(name, if merged { None } else { Some(listed) });
        }
    }
    found
        .into_iter()
        .filter_map(|(name, listed)| listed.map(|listed| (name, listed)))
        .collect()
}

impl RuleCheck for UnnecessaryTypeArgumentsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let declared = defaults(root);
        nodes_of(root, "typeReference")
            .into_iter()
            .filter_map(|reference| {
                let name = text_of(children_of(reference, "typeName").first()?);
                let list = nodes_of(children_of(reference, "typeGeneric").first()?, "typeArgumentList").into_iter().next()?;
                let arguments = children_of(list, "typeArgument");
                let last = arguments.last()?;
                let default = declared.get(&name)?.get(arguments.len() - 1)?.as_ref()?;
                (compact(&text_of(last)) == *default).then(|| RuleMatch::at(last.span, self.message.clone()))
            })
            .collect()
    }
}

/// The type text a function declares for its return, without the colon, if it has one.
fn declared_return(function: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    let annotation = children_of(function, TYPE_ANNOTATION)
        .into_iter()
        .next()
        .or_else(|| children_of(function, "callSignature").into_iter().find_map(|signature| children_of(signature, TYPE_ANNOTATION).into_iter().next()))?;
    let text = text_of(annotation);
    Some((annotation, text.trim_start_matches(':').trim().to_owned()))
}

fn is_async(function: &SyntaxNode) -> bool {
    has_token(function, "async") || children_of(function, ARROW).iter().any(|arrow| has_token(arrow, "async"))
}

/// The function nodes with a body: declarations, function expressions and arrow functions, and
/// methods; arrow functions are listed once, through their own node.
fn functions(root: &SyntaxNode, methods: bool) -> Vec<&SyntaxNode> {
    let mut found = nodes_of(root, "functionDeclaration");
    found.extend(nodes_of(root, ARROW));
    found.extend(nodes_of(root, "anonymousFunction").into_iter().filter(|anonymous| children_of(anonymous, ARROW).is_empty()));
    if methods {
        found.extend(nodes_of(root, "propertyMemberDeclaration").into_iter().filter(|member| !children_of(member, "callSignature").is_empty()));
    }
    found.into_iter().filter(|function| has_body(function)).collect()
}

fn has_body(function: &SyntaxNode) -> bool {
    !children_of(function, "functionBody").is_empty() || !children_of(function, ARROW_BODY).is_empty()
}

/// Reports a function whose declared return type is a promise and that is not async.
#[derive(Debug, Clone)]
pub struct PromiseFunctionAsyncCheck {
    message: String,
}

impl PromiseFunctionAsyncCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn returns_promise(function: &SyntaxNode) -> bool {
    declared_return(function).is_some_and(|(_, text)| {
        let text = compact(&text);
        text.starts_with("Promise<") && text.ends_with('>') && !text.contains(">|") && !text.contains("|Promise<")
    })
}

fn is_async_member(function: &SyntaxNode) -> bool {
    is_async(function) || children_of(function, "propertyMemberBase").iter().any(|base| has_token(base, "async"))
}

impl RuleCheck for PromiseFunctionAsyncCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        functions(root, true)
            .into_iter()
            .filter(|function| returns_promise(function) && !is_async_member(function) && !has_token(function, "*"))
            .map(|function| RuleMatch::at(function.span, self.message.clone()))
            .collect()
    }
}

/// Reports a function declared to return `string` or `number` whose every return is one of
/// several literals of that type.
#[derive(Debug, Clone)]
pub struct MisleadingReturnTypeCheck {
    message: String,
}

impl MisleadingReturnTypeCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn returned_values(function: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let body = children_of(function, ARROW_BODY).into_iter().chain(children_of(function, "functionBody")).next()?;
    let direct: Vec<&SyntaxNode> = children_of(body, "singleExpression");
    if !direct.is_empty() {
        return Some(direct);
    }
    let mut values = Vec::new();
    collect_returns(body, &mut values)?;
    Some(values)
}

/// The returned expressions of the statements of a body, not those of nested functions; `None`
/// when a return has no value or more than one expression.
fn collect_returns<'a>(node: &'a SyntaxNode, values: &mut Vec<&'a SyntaxNode>) -> Option<()> {
    for child in &node.children {
        if child.kind == "returnStatement" {
            let sequence = children_of(child, "expressionSequence").into_iter().next()?;
            let [value] = sequence.children.as_slice() else {
                return None;
            };
            values.push(value);
        } else if !matches!(child.kind.as_str(), "functionDeclaration" | "anonymousFunction" | ARROW | "propertyMemberDeclaration") {
            collect_returns(child, values)?;
        }
    }
    Some(())
}

/// The kind of literal a returned value is, with its text.
fn literal(value: &SyntaxNode) -> Option<(char, String)> {
    let text = text_of(value);
    let first = text.chars().next()?;
    let kind = match first {
        '\'' | '"' if value.children.first().is_some_and(|child| child.kind == "literal") => 's',
        '0'..='9' if text.chars().all(|c| c.is_ascii_digit()) => 'n',
        _ => return None,
    };
    Some((kind, text))
}

impl RuleCheck for MisleadingReturnTypeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        functions(root, false)
            .into_iter()
            .filter(|function| !is_async(function) && !has_token(function, "*"))
            .filter_map(|function| {
                let (annotation, text) = declared_return(function)?;
                let wanted = match text.as_str() {
                    "string" => 's',
                    "number" => 'n',
                    _ => return None,
                };
                let literals: Vec<(char, String)> = returned_values(function)?.into_iter().map(literal).collect::<Option<_>>()?;
                let distinct = literals.iter().map(|(_, text)| text).collect::<std::collections::BTreeSet<_>>().len();
                (distinct > 1 && literals.iter().all(|(kind, _)| *kind == wanted)).then(|| RuleMatch::at(annotation.span, self.message.clone()))
            })
            .collect()
    }
}

/// Reports a parameter whose declared type is an array, tuple, `Map`, `Set` or object type with a
/// writable property, so that the function may change what its caller passed.
#[derive(Debug, Clone)]
pub struct ReadonlyParameterTypesCheck {
    message: String,
}

impl ReadonlyParameterTypesCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn is_mutable(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "readonlyType" => false,
        "typeReference" => children_of(node, "typeName").first().is_some_and(|name| matches!(text_of(name).as_str(), "Array" | "Map" | "Set")),
        "objectType" => nodes_of(node, "propertySignatur").into_iter().any(|property| !has_token(property, "readonly")),
        "primaryType" => match node.children.as_slice() {
            [element, open, close] if is_token(Some(open), "[") && is_token(Some(close), "]") && element.kind == "primaryType" => true,
            [open, _, close] if is_token(Some(open), "(") && is_token(Some(close), ")") => node.children.iter().any(is_mutable),
            children => children.iter().any(|child| (child.kind == "tupleElementTypes" || is_tuple_open(child)) || is_mutable(child)),
        },
        "type_" | "unionOrIntersectionOrPrimaryType" => node.children.iter().any(is_mutable),
        _ => false,
    }
}

fn is_tuple_open(node: &SyntaxNode) -> bool {
    is_token(Some(node), "[")
}

impl RuleCheck for ReadonlyParameterTypesCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        ["requiredParameter", "optionalParameter", "formalParameterArg"]
            .into_iter()
            .flat_map(|kind| nodes_of(root, kind))
            .filter(|parameter| {
                parameter.children.first().is_none_or(|name| text_of(name) != "this")
                    && children_of(parameter, TYPE_ANNOTATION)
                        .into_iter()
                        .flat_map(|annotation| children_of(annotation, "type_"))
                        .any(is_mutable)
            })
            .map(|parameter| RuleMatch::at(parameter.span, self.message.clone()))
            .collect()
    }
}
