//! Calls whose result has a known type although the method declares a wider one.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::casts::cast_classes::named_class;
use crate::domain::checks::casts::held_types::{holds, same};
use crate::domain::checks::jnodes::{kid, name, parameter_types};
use crate::domain::checks::casts::known_conditions::{bare, parts};
use crate::domain::checks::finder_checks::descendants;
use crate::domain::checks::type_compat::{EXPRESSION, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

const CLASS: &str = "java.lang.Class";

/// Whether the call `operand` is known to return a value of type `to`.
pub(super) fn proven_result(operand: &SyntaxNode, ancestors: &[&SyntaxNode], to: &TypeRef, types: &UnitTypeFacts) -> bool {
    let call = bare(operand);
    let result = Result { call, ancestors, to, types };
    if result.copies_receiver() {
        return true;
    }
    types.call_target(&call.span).is_some_and(|target| {
        reads_checked(target, to) || result.keeps_array(target) || result.returns_argument(target)
    })
}

/// `ObjectInputStream.readObject()`, `Method.invoke()` and `Field.get()`, whose class only the cast can check, and
/// `ParameterizedType.getRawType()`, which is always a class.
fn reads_checked(target: &CallTarget, to: &TypeRef) -> bool {
    let declared = target.declaring_type.as_ref().map(|ty| ty.name.as_str());
    match (declared, target.name.as_str()) {
        (Some("java.io.ObjectInputStream"), "readObject")
        | (Some("java.lang.reflect.Method"), "invoke")
        | (Some("java.lang.reflect.Field"), "get") => true,
        (Some("java.lang.reflect.ParameterizedType"), "getRawType") => to.name == CLASS && to.array_depth == 0,
        _ => false,
    }
}

/// The call that a cast converts.
struct Result<'a> {
    call: &'a SyntaxNode,
    ancestors: &'a [&'a SyntaxNode],
    to: &'a TypeRef,
    types: &'a UnitTypeFacts,
}

impl Result<'_> {
    /// `value.clone()` and `super.clone()`, which give the class of the receiver, and `super.copy()`
    /// in the override of `copy`, both with a receiver of the cast type.
    fn copies_receiver(&self) -> bool {
        let Some(receiver) = receiver_of(self.call) else {
            return false;
        };
        let count = call_arguments(self.call).len();
        let method = invoked_name(self.call);
        let clones = method == "clone" && count == 0;
        if text(receiver) != "super" {
            return clones && holds(receiver, self.to, self.types);
        }
        self.is_own_type() && (clones || self.overrides(&method, count))
    }

    /// Whether the class around the call is the cast type or a subtype.
    fn is_own_type(&self) -> bool {
        const TYPES: [&str; 4] = ["classDeclaration", "enumDeclaration", "recordDeclaration", "creator"];
        self.ancestors
            .iter()
            .rfind(|node| TYPES.contains(&node.kind.as_str()))
            .is_some_and(|class| class.kind == "classDeclaration" && holds(class, self.to, self.types))
    }

    fn overrides(&self, called: &str, count: usize) -> bool {
        self.ancestors
            .iter()
            .rfind(|node| node.kind == "methodDeclaration")
            .is_some_and(|method| name(method) == called && parameter_types(method).len() == count)
    }

    /// An array method that takes and returns `Object` and is given an array of the cast type, or
    /// the class of its elements. The result of a generic class, such as a map, is no such array.
    fn keeps_array(&self, target: &CallTarget) -> bool {
        self.to.array_depth > 0
            && target.declaring_type_parameters.is_empty()
            && call_arguments(self.call).into_iter().enumerate().any(|(at, argument)| {
                let passed_on = target.parameters.get(at).zip(target.return_type.as_ref())
                    .is_some_and(|(parameter, returned)| same(parameter, returned));
                passed_on && self.layers(argument).any(|ty| same(ty, self.to)) || self.names_element(argument)
            })
    }

    /// `long.class`, `Long.TYPE` or a `Class<E>` where the cast is to an array of that element.
    fn names_element(&self, argument: &SyntaxNode) -> bool {
        let named = named_class(argument, self.types).or_else(|| {
            let class = self.types.type_of(&argument.span).filter(|ty| ty.name == CLASS && ty.array_depth == 0)?;
            class.arguments.first().cloned()
        });
        named.is_some_and(|element| {
            element.name == self.to.name
                && element.primitive == self.to.primitive
                && element.array_depth < self.to.array_depth
        })
    }

    /// `(Sub) same((Base) sub)` of `<T extends Base> T same(T value)`: every argument that can be
    /// the result is an upcast value of the cast type.
    fn returns_argument(&self, target: &CallTarget) -> bool {
        let Some(returned) = target.return_type.as_ref().filter(|_| !target.type_parameters.is_empty()) else {
            return false;
        };
        let candidates: Vec<&SyntaxNode> = call_arguments(self.call)
            .into_iter()
            .enumerate()
            .filter(|(at, _)| target.parameters.get(*at).is_some_and(|parameter| same(parameter, returned)))
            .filter(|(at, _)| self.may_return(target, *at))
            .map(|(_, argument)| argument)
            .collect();
        !candidates.is_empty() && candidates.into_iter().all(|argument| self.is_upcast(argument))
    }

    /// Whether the declaration of the method, when it is in this file, writes one type parameter as
    /// the type of the parameter `at` and as the result.
    fn may_return(&self, target: &CallTarget, at: usize) -> bool {
        let mut declared = self
            .ancestors
            .first()
            .map(|root| descendants(root, "methodDeclaration"))
            .unwrap_or_default()
            .into_iter()
            .filter(|method| name(method) == target.name && parameter_types(method).len() == target.parameters.len())
            .peekable();
        declared.peek().is_none()
            || declared.any(|method| {
                kid(method, "typeTypeOrVoid").map(text).is_some_and(|returned| {
                    target.type_parameters.contains(&returned) && parameter_types(method).get(at) == Some(&returned)
                })
            })
    }

    fn is_upcast(&self, argument: &SyntaxNode) -> bool {
        inner(argument).is_some_and(|value| holds(bare(value), self.to, self.types))
    }

    /// The static types of `argument` and of what it casts.
    fn layers<'a>(&'a self, argument: &'a SyntaxNode) -> impl Iterator<Item = &'a TypeRef> {
        std::iter::successors(Some(argument), |outer| inner(outer)).filter_map(|value| self.types.type_of(&value.span))
    }
}

/// The operand of a cast, none for any other expression.
fn inner(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    match parts(bare(expression)).as_slice() {
        [_, ty, _, operand] if ty.kind == "typeType" && operand.kind == EXPRESSION => {
            Some(*operand)
        }
        _ => None,
    }
}
