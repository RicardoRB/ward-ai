//! Type facts a resolver answers for the spans of a file.

mod asked;
mod callables;
mod facts;
mod nullness;
mod refs;
mod unit;

pub use asked::AskedSpans;
pub use callables::{DeclaredCallable, DeclaredParameter, ProjectCallables};
pub use facts::{Accessibility, BodyFacts, BuildTargets, CallTarget, ConstantValue, EqualsBody, FactKind, FieldRef, Lambdas, More, MoreFacts, ParameterModifier, ProjectProperties, Resolved, ResultHolds, SpanFacts, TypeComponent, TypeInstances, TypeMembers, TypeReach};
pub use nullness::{Nullness, nullness_of};
pub use refs::{TypeKind, TypeRef, TypeShape};
pub use unit::UnitTypeFacts;
