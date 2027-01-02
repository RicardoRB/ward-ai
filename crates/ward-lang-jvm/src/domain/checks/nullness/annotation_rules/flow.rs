//! What a method says about nullness without a flow analysis: which names it declares nullable, and
//! which of those it checks or reassigns anywhere, so that a check can stay silent about them.
use super::contracts::{ensured_at, required_of_caller};
use super::model::{Method, Param, Type, Shared};
use super::syntax::{self, BINARY, Notes, first, first_descendant};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{text, visits};

/// Calls that test their first argument for null, or throw when it is null.
pub(super) const CHECKS: [&str; 6] = ["requireNonNull", "nonNull", "isNull", "notNull", "assertNotNull", "checkNotNull"];
const EMPTINESS: [&str; 16] = [
    "StringUtil.isBlank",
    "StringUtil.isEmpty",
    "CollectionUtils.isEmpty",
    "CollectionUtils.isNotEmpty",
    "ObjectUtils.isEmpty",
    "ObjectUtils.isNotEmpty",
    "StringUtils.hasText",
    "StringUtils.hasLength",
    "StringUtils.isEmpty",
    "StringUtils.isNotEmpty",
    "StringUtils.isBlank",
    "StringUtils.isNotBlank",
    "MapUtils.isEmpty",
    "MapUtils.isNotEmpty",
    "ArrayUtils.isEmpty",
    "ArrayUtils.isNotEmpty",
];

/// A call: its name, receiver text (empty when unqualified) and arguments.
pub(super) struct Call<'a> {
    pub name: String,
    pub receiver: String,
    pub args: Vec<&'a SyntaxNode>,
    pub node: &'a SyntaxNode,
}

/// Whether a declaration is never null: annotated so, or unannotated in a marked type.
pub(super) fn non_null(notes: &Notes<'_>, marked: bool, primitive: bool) -> bool {
    !primitive && !notes.nullable() && (marked || notes.non_null())
}

/// The call that `expression` is, if it is one.
pub(super) fn call(expression: &SyntaxNode) -> Option<Call<'_>> {
    let parts = &expression.children;
    let last = parts.last()?;
    if expression.kind != "expression" {
        return None;
    }
    let qualified = parts.len() == BINARY && text(&parts[1]) == ".";
    if last.kind != "methodCall" || (parts.len() != 1 && !qualified) {
        return None;
    }
    Some(Call {
        name: first(last, "identifier").map(text).unwrap_or_default(),
        receiver: if qualified {
            text(&parts[0])
        } else {
            String::new()
        },
        args: arguments(last),
        node: expression,
    })
}

/// The argument expressions of a method call or an object creation.
pub(super) fn arguments(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    first_descendant(holder, "arguments", &[])
        .and_then(|args| first(args, "expressionList"))
        .map(|list| {
            list.children
                .iter()
                .filter(|child| child.kind == "expression")
                .collect()
        })
        .unwrap_or_default()
}

/// The names of the parameters and fields that are nullable and never checked.
pub(super) fn nullable_names(ty: &Type<'_>, method: &Method<'_>) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = ty
        .fields
        .iter()
        .filter(|field| field.notes.nullable() && !marks_elements(ty, field.type_node, None))
        .map(|field| field.name.clone())
        .collect();
    for param in &method.params {
        names.remove(&param.name);
    }
    for name in declared(method) {
        names.remove(&name);
    }
    names.extend(
        method
            .params
            .iter()
            .filter(|param| param.notes.nullable() && !marks_param_elements(ty, param))
            .map(|param| param.name.clone()),
    );
    for name in guarded(method) {
        names.remove(&name);
    }
    names
}

/// Whether the `Nullable` of an array or `...` declaration is a type-use one written before the
/// element type, so that the elements may be null and the array may not. `String @Nullable []`
/// marks the array itself.
fn marks_elements(ty: &Type<'_>, type_node: &SyntaxNode, varargs: Option<&SyntaxNode>) -> bool {
    if !ty.type_use || !(syntax::is_array(type_node) || varargs.is_some()) {
        return false;
    }
    let after_element = type_node
        .children
        .iter()
        .skip_while(|child| child.kind != "classOrInterfaceType" && child.kind != "primitiveType")
        .any(|child| child.kind == "annotation");
    let before_dots = varargs.is_some_and(|param| {
        param
            .children
            .iter()
            .skip_while(|child| child.kind != "typeType")
            .any(|child| child.kind == "annotation")
    });
    !after_element && !before_dots
}

fn marks_param_elements(ty: &Type<'_>, param: &Param<'_>) -> bool {
    first(param.node, "typeType")
        .is_some_and(|node| marks_elements(ty, node, param.varargs.then_some(param.node)))
}

fn returns_elements(ty: &Type<'_>, method: &Method<'_>) -> bool {
    first(method.node, "typeTypeOrVoid")
        .and_then(|node| first(node, "typeType"))
        .is_some_and(|node| marks_elements(ty, node, None))
}

/// The names a call hands to a method whose `@Contract` says what a null argument gives, such as
/// `null -> false`: the call is a null check of them.
fn contracted(method: &Method<'_>, facts: &UnitTypeFacts) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for found in syntax::expressions(method.body).into_iter().filter_map(call) {
        let Some(target) = facts.call_target(&found.node.span) else {
            continue;
        };
        let clauses = target
            .annotation_values
            .iter()
            .filter(|(key, _)| {
                key.strip_suffix("#value")
                    .is_some_and(|note| note.rsplit('.').next() == Some("Contract"))
            })
            .flat_map(|(_, values)| values.iter().flat_map(|value| value.split(';')));
        for clause in clauses {
            let constraints = clause.split("->").next().unwrap_or_default().split(',');
            for (constraint, argument) in constraints.zip(&found.args) {
                if matches!(constraint.trim(), "null" | "!null") {
                    names.insert(syntax::name(argument));
                }
            }
        }
    }
    names
}

/// The names of the methods of `ty` that are annotated to return null.
pub(super) fn nullable_calls(ty: &Type<'_>) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = ty
        .methods
        .iter()
        .filter(|method| method.notes.nullable() && !returns_elements(ty, method))
        .map(|method| method.name.clone())
        .collect();
    for method in ty.methods.iter().filter(|method| !method.notes.nullable()) {
        names.remove(&method.name);
    }
    names
}

/// The field that a method does nothing but return, possibly cast: `return (Element) parentNode;`.
fn returned_field(method: &Method<'_>) -> Option<String> {
    let written: String = text(method.body?).chars().filter(|c| !c.is_whitespace()).collect();
    let value = written.strip_prefix("{return")?.strip_suffix(";}")?;
    let value = value.strip_prefix('(').and_then(|rest| rest.split_once(')')).map_or(value, |(_, field)| field);
    let field = value.strip_prefix("this.").unwrap_or(value);
    is_name(field).then(|| field.to_owned())
}

fn shared(ty: &Type<'_>) -> Shared {
    let getters = ty.methods.iter().filter(|getter| getter.params.is_empty()).filter_map(|getter| {
        returned_field(getter).map(|field| (field, format!("{}()", getter.name)))
    });
    Shared { nullable_calls: nullable_calls(ty), getters: getters.collect(), kept: super::null_kept::kept(ty) }
}

/// The names a method looks at, and the calls it can know to return null.
pub(super) struct Known<'t, 'a> {
    ty: &'t Type<'a>,
    body: Option<&'a SyntaxNode>,
    pub names: BTreeSet<String>,
    pub calls: BTreeSet<String>,
    /// What the method compares with null or assigns, as written: `parent()` after `parent() == null`.
    checked: BTreeSet<String>,
    /// The names that may be null before a `@Contract` call counts as their check.
    unchecked: BTreeSet<String>,
    /// The nullable methods that a `@Contract` says give a value for arguments that are not null,
    /// by name and number of parameters, with the positions of those arguments.
    kept: &'t BTreeMap<(String, usize), Vec<usize>>,
}

impl<'t, 'a> Known<'t, 'a> {
    /// What `method` of `ty` may see as null.
    pub fn of(ty: &'t Type<'a>, method: &Method<'a>, facts: &UnitTypeFacts) -> Self {
        let mut checked = guarded(method);
        let contracts = contracted(method, facts);
        checked.extend(contracts.iter().cloned());
        let shared = ty.shared.get_or_init(|| shared(ty));
        let getters = shared.getters.iter().filter(|(field, _)| checked.contains(field)).map(|(_, call)| call.clone());
        let getters: Vec<String> = getters.collect();
        checked.extend(getters);
        let unchecked = &nullable_names(ty, method) - &required_of_caller(method);
        Self {
            ty,
            body: method.body,
            names: &unchecked - &contracts,
            calls: shared.nullable_calls.clone(),
            checked,
            unchecked,
            kept: &shared.kept,
        }
    }

    /// Whether `expression` is a name in the names or a call of a nullable method.
    pub fn nullable(&self, expression: &SyntaxNode) -> bool {
        self.nullable_among(expression, &self.names)
    }

    fn nullable_among(&self, expression: &SyntaxNode, names: &BTreeSet<String>) -> bool {
        let written = syntax::name(expression);
        if is_name(&written) {
            return names.contains(&written) && !self.ensured(expression, &written);
        }
        call(expression).is_some_and(|found| {
            (found.receiver.is_empty() || found.receiver == "this")
                && self.calls.contains(&found.name)
                && !self.checked.contains(&written)
                && !self.gives_a_value(&found)
        })
    }

    /// Whether a method with a postcondition on `name` has run on every way to `expression`.
    fn ensured(&self, expression: &SyntaxNode, name: &str) -> bool {
        self.body.is_some_and(|body| ensured_at(self.ty, body, expression, name))
    }

    /// Whether the call passes no null where its `@Contract` needs none to give a value.
    fn gives_a_value(&self, found: &Call<'_>) -> bool {
        self.kept
            .get(&(found.name.clone(), found.args.len()))
            .is_some_and(|positions| {
                positions.iter().all(|&at| {
                    let argument = found.args[at];
                    !self.may_be_null(argument)
                })
            })
    }

    /// Whether a part that gives the value of the expression is null or may be: through
    /// parentheses, a cast, either side of `?:` and an assignment.
    fn may_be_null(&self, expression: &SyntaxNode) -> bool {
        if syntax::is_null(expression) || self.nullable_among(expression, &self.unchecked) {
            return true;
        }
        let part = |at: &SyntaxNode| self.may_be_null(at);
        match expression.children.as_slice() {
            [primary] if primary.kind == "primary" => {
                matches!(primary.children.as_slice(), [_, inner, _] if part(inner))
            }
            [open, _, _, value] if open.kind == "'('" => part(value),
            [_, question, yes, _, no] if question.kind == "'?'" => part(yes) || part(no),
            [_, assigns, value] if assigns.kind == "'='" => part(value),
            _ => false,
        }
    }

    /// Whether `expression` is the literal null or [`Known::nullable`] says it may be.
    pub fn nullish(&self, expression: &SyntaxNode) -> bool {
        syntax::is_null(expression) || self.nullable(expression)
    }
}

fn is_name(written: &str) -> bool {
    let mut chars = written.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// The return statements of `body` that return a value, as their expressions.
pub(super) fn returned(body: Option<&SyntaxNode>) -> Vec<&SyntaxNode> {
    syntax::scan(body, &["statement"])
        .into_iter()
        .filter_map(|statement| {
            let parts = &statement.children;
            (parts.len() > 1 && text(&parts[0]) == "return" && parts[1].kind == "expression")
                .then(|| &parts[1])
        })
        .collect()
}

/// Whether `body` assigns the field `name`, as `name =` or `this.name =`.
pub(super) fn assigns(body: Option<&SyntaxNode>, name: &str, shadowed: &BTreeSet<String>) -> bool {
    syntax::expressions(body).into_iter().any(|expression| is_assignment_of(expression, name, shadowed))
}

/// Whether the expression is itself `name = ...` or `this.name = ...`.
pub(super) fn is_assignment_of(expression: &SyntaxNode, name: &str, shadowed: &BTreeSet<String>) -> bool {
    syntax::operator(expression) == "=" && {
        let target = text(&expression.children[0]);
        target == format!("this.{name}") || (target == name && !shadowed.contains(name))
    }
}

/// The names that a method checks against null, tests with instanceof or assigns.
pub(super) fn guarded(method: &Method<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for expression in syntax::expressions(method.body) {
        let parts = &expression.children;
        let operator = syntax::operator(expression);
        if operator == "==" || operator == "!=" {
            let side = if syntax::is_null(&parts[2]) { 0 } else { 2 };
            names.insert(syntax::name(&parts[side]));
        } else if is_non_empty_test(&operator, parts) {
            names.extend(["first()".to_owned(), "last()".to_owned()]);
        } else if operator == "=" || (parts.len() > 1 && text(&parts[1]) == "instanceof") {
            names.insert(syntax::name(&parts[0]));
        }
        if let Some(found) = call(expression)
            && checks(&found)
            && let Some(first_arg) = found.args.first()
        {
            names.insert(syntax::name(first_arg));
        }
    }
    names
}

/// `size() > 0`, `size() >= 1` or `size() != 0` on the class itself: `first()` and `last()` then have an element.
fn is_non_empty_test(operator: &str, parts: &[SyntaxNode]) -> bool {
    let [left, _, right] = parts else { return false };
    text(left) == "size()"
        && matches!((operator, text(right).as_str()), (">" | "!=", "0") | (">=", "1"))
}

/// Whether a call tests its first argument for null or for emptiness (which implies it).
fn checks(call: &Call<'_>) -> bool {
    let receiver = call.receiver.rsplit('.').next().unwrap_or_default();
    CHECKS.contains(&call.name.as_str())
        || EMPTINESS.contains(&format!("{receiver}.{}", call.name).as_str())
}

/// The names the body declares as locals, loop variables or lambda parameters.
pub(super) fn declared(method: &Method<'_>) -> BTreeSet<String> {
    method.body.map_or_else(BTreeSet::new, |body| {
        visits(body, &|kind| kind == "variableDeclaratorId")
            .iter()
            .map(|visit| text(visit.node))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::checks::numbers::non_negative::tests::node;
    use crate::domain::checks::nullness::annotation_rules::model::Returns;

    #[test]
    fn the_methods_of_a_type_share_one_answer_of_what_contracts_keep() {
        let root = node("classDeclaration", "", Vec::new());
        let method = |name: &str| Method {
            name: name.to_owned(),
            node: &root,
            body: None,
            params: Vec::new(),
            notes: Notes::default(),
            constructor: false,
            returns: Returns::Nothing,
            is_private: false,
        };
        let ty = Type {
            name: "A".to_owned(),
            node: &root,
            marked: false,
            supertypes: Vec::new(),
            fields: Vec::new(),
            methods: vec![method("a"), method("b")],
            initializers: Vec::new(),
            annotations: BTreeSet::new(),
            type_use: false,
            shared: Default::default(),
        };
        let facts = UnitTypeFacts::default();
        let first = Known::of(&ty, &ty.methods[0], &facts);
        let second = Known::of(&ty, &ty.methods[1], &facts);
        assert!(std::ptr::eq(first.kept, second.kept));
    }
}
