//! Whether a value of one type can be passed where another is wanted.
use super::classes::Classes;
use super::jtype::{JType, OBJECT, widens};

impl Classes {
    /// Whether `from` converts to `to`: by identity or widening, and in the loose phase also by
    /// boxing. An unresolved type variable accepts anything.
    pub(super) fn assignable(&self, from: &JType, to: &JType, loose: bool) -> bool {
        if matches!(from, JType::Var(_)) || matches!(to, JType::Var(_)) {
            return true;
        }
        if from.is_null() {
            return !to.is_primitive();
        }
        if to.is_primitive() {
            let source = if loose { from.unboxed() } else { from.clone() };
            return matches!((&source, to), (JType::Primitive(a), JType::Primitive(b)) if widens(a, b));
        }
        if from.is_primitive() {
            return loose && self.assignable(&from.boxed(), to, false);
        }
        self.reference_assignable(from, to)
    }

    fn reference_assignable(&self, from: &JType, to: &JType) -> bool {
        let target = match to {
            JType::Wildcard { bound: Some(bound), .. } => bound.as_ref(),
            other => other,
        };
        if target.is_named(OBJECT) {
            return true;
        }
        match (from, target) {
            (JType::Array(source), _) => self.array_assignable(source, target),
            (JType::Class { name, .. }, JType::Class { name: wanted, .. }) => self.is_subclass(name, wanted),
            _ => false,
        }
    }

    fn array_assignable(&self, source: &JType, target: &JType) -> bool {
        match target {
            JType::Array(component) if source.is_primitive() => source == component.as_ref(),
            JType::Array(component) => self.assignable(source, component, false),
            JType::Class { name, .. } => name == "java.lang.Cloneable" || name == "java.io.Serializable",
            _ => false,
        }
    }
}
