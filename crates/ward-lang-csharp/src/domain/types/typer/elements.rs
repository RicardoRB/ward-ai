//! The elements a collection holds: the value an indexer gives, the variable of a `foreach`, the
//! parameter of a lambda that an `Enumerable` method takes, and `value` in a property's setter.
//! Each is read only from a library collection or an array, whose element type its interface fixes;
//! a collection the project declares may index and enumerate as it likes, so it gives none.

use super::{Ctx, MemberCtx, Typer};
use crate::domain::syntax::{child, children, name_text, text};
use crate::domain::types::model::Library;
use crate::domain::types::resolve::Typed;
use ward_analysis_api::domain::ir::SyntaxNode;

const LIST: [&str; 2] = ["System.Collections.Generic.IList", "System.Collections.Generic.IReadOnlyList"];
const DICTIONARY: [&str; 2] = ["System.Collections.Generic.IDictionary", "System.Collections.Generic.IReadOnlyDictionary"];
const ENUMERABLE: &str = "System.Collections.Generic.IEnumerable";
const ENUMERABLE_CLASS: &str = "System.Linq.Enumerable";

/// The `Enumerable` methods that give one element of what they are called on.
const ELEMENT_RESULTS: [&str; 6] = ["First", "FirstOrDefault", "Last", "LastOrDefault", "Single", "SingleOrDefault"];

/// The `Enumerable` methods whose lambda, when it has one parameter, takes an element.
const ELEMENT_LAMBDAS: [&str; 20] = [
    "Any",
    "All",
    "Where",
    "First",
    "FirstOrDefault",
    "Last",
    "LastOrDefault",
    "Single",
    "SingleOrDefault",
    "Count",
    "LongCount",
    "Select",
    "SelectMany",
    "TakeWhile",
    "SkipWhile",
    "OrderBy",
    "OrderByDescending",
    "ThenBy",
    "ThenByDescending",
    "Sum",
];

impl Typer<'_> {
    /// `collection[index]`, for an array, a list or a dictionary of the library.
    pub(super) fn element_access(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [receiver, open, list, close] = node.children.as_slice() else { return None };
        if text(open) != "[" || text(close) != "]" || list.kind != "argument_list" {
            return None;
        }
        let [argument] = list.children.as_slice() else { return None };
        if argument.kind != "argument" || !matches!(argument.children.as_slice(), [value] if value.kind == "argument_value") {
            return None;
        }
        let owner = self.expression(receiver, ctx, depth)?;
        // A range slices instead of picking one element: a slice of a string is a string.
        if text(argument).contains("..") {
            return (owner.ty.name == "System.String" && owner.ty.array_depth == 0).then_some(owner);
        }
        if owner.ty.array_depth > 0 {
            return self.of_array(&owner);
        }
        self.library_chain(&owner)?;
        let chain = self.index.chain(&owner)?;
        let pick = |names: &[&str], arity: usize| -> Option<Typed> {
            let mut found = chain.iter().filter(|entry| names.contains(&entry.ty.name.as_str()) && entry.ty.arguments.len() == arity);
            let first = found.next()?;
            let element = first.ty.arguments.last()?;
            found.all(|other| other.ty.arguments == first.ty.arguments).then(|| self.index.typed_of(element))
        };
        pick(&LIST, 1).or_else(|| pick(&DICTIONARY, 2))
    }

    /// `values.First()` and the like on an array or a library collection give an element.
    pub(super) fn picked_element(&self, node: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        let [receiver, dot, name] = node.children.first()?.children.as_slice() else { return None };
        if text(dot) != "." || !ELEMENT_RESULTS.contains(&text(name).as_str()) {
            return None;
        }
        self.enumerated(&self.expression(receiver, ctx, depth.checked_sub(1)?)?)
    }

    /// The type of the items a `foreach` over a value of type `owner` declares.
    pub(super) fn enumerated(&self, owner: &Typed) -> Option<Typed> {
        if owner.ty.array_depth > 0 {
            return self.of_array(owner);
        }
        self.library_chain(owner)?;
        let chain = self.index.chain(owner)?;
        let mut found = chain.iter().filter(|entry| entry.ty.name == ENUMERABLE && entry.ty.arguments.len() == 1);
        let first = found.next()?;
        found.all(|other| other.ty.arguments == first.ty.arguments).then(|| self.index.typed_of(&first.ty.arguments[0]))
    }

    fn of_array(&self, array: &Typed) -> Option<Typed> {
        let mut element = array.ty.clone();
        element.array_depth -= 1;
        Some(self.index.typed_of(&element))
    }

    /// Some when the type is the library's, whose indexer and enumerator are the interface's.
    fn library_chain(&self, owner: &Typed) -> Option<()> {
        let decl = self.index.decl(owner.decl.as_deref()?)?;
        (decl.library != Library::Project).then_some(())
    }

    /// The type of the parameter `m` of `receiver.Method(m => ...)`, where the call is an `Enumerable` method.
    pub(super) fn lambda_parameter(&self, call: &SyntaxNode, ctx: Ctx<'_>, depth: usize) -> Option<Typed> {
        // A call that picks no overload still hands its lambda an element of the receiver.
        if self.invocation(call, ctx, depth).is_some_and(|resolved| resolved.target.declaring_type.as_ref().is_none_or(|owner| owner.name != ENUMERABLE_CLASS)) {
            return None;
        }
        let receiver = call.children.first()?.children.first()?;
        self.enumerated(&self.expression(receiver, ctx, depth.checked_sub(1)?)?)
    }

    /// `value` in the `set` or `init` accessor of a property has the type of the property.
    pub(super) fn setter_value(&self, member: &MemberCtx<'_>, ctx: Ctx<'_>) -> Option<Typed> {
        if !ctx.setter {
            return None;
        }
        self.index.resolve(member.value_type.as_ref()?, &Self::at(ctx)?)
    }
}

/// The names of the one-parameter lambdas that the call `node` passes to an `Enumerable` method.
pub(super) fn lambda_parameters(node: &SyntaxNode) -> Vec<String> {
    let [callee, open, list, close] = node.children.as_slice() else { return Vec::new() };
    let named = matches!(callee.children.as_slice(), [_, dot, name] if text(dot) == "." && name.kind == "identifier" && ELEMENT_LAMBDAS.contains(&text(name).as_str()));
    if !named || text(open) != "(" || list.kind != "argument_list" || text(close) != ")" {
        return Vec::new();
    }
    children(list, "argument").filter_map(lambda_of).collect()
}

/// The parameter of the lambda that an argument is, when it has the one parameter and no type.
fn lambda_of(node: &SyntaxNode) -> Option<String> {
    let mut inner = node;
    while inner.kind != "lambda_expression" {
        let [only] = inner.children.as_slice() else { return None };
        inner = only;
    }
    let signature = child(inner, "anonymous_function_signature")?;
    let implicit = child(signature, "implicit_anonymous_function_signature")?;
    let [parameter] = implicit.children.as_slice() else { return None };
    Some(name_text(parameter))
}
