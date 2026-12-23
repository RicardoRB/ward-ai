//! Type facts a resolver answers for the spans of a file.

mod facts;
mod nullness;
mod refs;
mod unit;

pub use facts::{Accessibility, CallTarget, ConstantValue, FactKind, FieldRef, ParameterModifier, ProjectProperties, Resolved, ResultHolds, SpanFacts, TypeComponent, TypeInstances, TypeMembers, TypeReach};
pub use nullness::{Nullness, nullness_of};
pub use refs::{TypeKind, TypeRef, TypeShape};
pub use unit::UnitTypeFacts;
