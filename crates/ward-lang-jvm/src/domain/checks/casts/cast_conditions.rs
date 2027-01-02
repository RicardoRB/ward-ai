//! The calls that prove the type of a cast operand when they are true: a look-up in a collection,
//! a test of its class and an assertion.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::casts::cast_classes::Origin;
use crate::domain::checks::casts::cast_proofs::{Evidence, STEPS};
use crate::domain::checks::casts::held_types::is_a;
use crate::domain::checks::call_readers::invoked_name;
use crate::domain::checks::type_compat::{only_argument, receiver_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeRef;

const COLLECTION: &str = "java.util.Collection";
const MAP: &str = "java.util.Map";

impl Evidence<'_> {
    /// `collection.contains(operand)` where the elements are values of the cast type, and the same
    /// for the keys and the values of a map.
    pub(super) fn is_element(&self, call: &SyntaxNode) -> bool {
        let (at, holder) = match invoked_name(call).as_str() {
            "contains" => (0, COLLECTION),
            "containsKey" => (0, MAP),
            "containsValue" => (1, MAP),
            _ => return false,
        };
        let (Some(receiver), Some(argument)) = (receiver_of(call), only_argument(call)) else {
            return false;
        };
        let Some(members) = self.types.members_of(&receiver.span) else {
            return false;
        };
        let holds_elements = self.types.type_of(&receiver.span).is_some_and(|ty| ty.name == holder)
            || members.ancestors.iter().any(|above| above.name == holder);
        self.is_operand(argument)
            && holds_elements
            && members.components.get(at).is_some_and(|element| {
                element.ty.as_ref().is_some_and(|ty| is_a(ty, element.members.as_ref(), self.to))
            })
    }

    /// `Sub.class.isInstance(operand)`, `Sub.class.isAssignableFrom(operand.getClass())` and
    /// `kind.isAnnotation()`, `isEnum()` or `isRecord()`.
    pub(super) fn is_instance(&self, call: &SyntaxNode) -> bool {
        let Some(receiver) = receiver_of(call) else {
            return false;
        };
        let argument = only_argument(call);
        let family = match invoked_name(call).as_str() {
            "isInstance" => return argument.is_some_and(|a| self.is_operand(a)) && self.names_subtype(receiver),
            "isAssignableFrom" => {
                let origin = argument.and_then(|a| self.origin(a, STEPS));
                return matches!(origin, Some(Origin::Class | Origin::Given)) && self.names_subtype(receiver);
            }
            "isAnnotation" => "java.lang.annotation.Annotation",
            "isEnum" => "java.lang.Enum",
            "isRecord" => "java.lang.Record",
            _ => return false,
        };
        let origin = self.origin(receiver, STEPS);
        let class = TypeRef::of(family).ok();
        origin.zip(class).is_some_and(|(origin, class)| origin != Origin::Derived && self.fits(&class, origin))
    }

    /// `assertInstanceOf(Sub.class, operand)` and `assertThat(operand).isInstanceOf(Sub.class)`.
    pub(super) fn is_asserted(&self, call: &SyntaxNode) -> bool {
        let arguments = call_arguments(call);
        match (invoked_name(call).as_str(), arguments.as_slice()) {
            ("assertInstanceOf", [class, value, ..]) => self.is_operand(value) && self.names_subtype(class),
            ("isInstanceOf" | "isExactlyInstanceOf", [class]) => {
                receiver_of(call).is_some_and(|subject| self.is_subject(subject)) && self.names_subtype(class)
            }
            // The rest of a chain of assertions: `assertThat(o).isInstanceOf(Sub.class).isNotNull()`.
            _ => receiver_of(call).is_some_and(|before| self.is_asserted(before)),
        }
    }

    /// `assertThat(operand)`, also after assertions that keep their subject.
    pub(super) fn is_subject(&self, call: &SyntaxNode) -> bool {
        match invoked_name(call).as_str() {
            "assertThat" => only_argument(call).is_some_and(|value| self.is_operand(value)),
            "isNotNull" | "as" | "describedAs" => receiver_of(call).is_some_and(|before| self.is_subject(before)),
            _ => false,
        }
    }
}
