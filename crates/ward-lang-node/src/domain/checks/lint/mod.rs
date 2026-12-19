//! The TypeScript lint checks, ports of typescript-eslint rules: assertions, type constituents,
//! declarations, directive comments and the checks that read type facts.

mod assertions;
mod comments;
mod constituents;
mod decimal;
mod declarations;
mod text;
mod type_syntax;
mod typed;

pub use assertions::{ExtraNonNullAssertionCheck, NonNullOptionalChainCheck, PreferAsConstCheck};
pub use comments::{BanTsCommentCheck, EmptySourceCheck, TripleSlashReferenceCheck};
pub use constituents::{DuplicateConstituentsCheck, RedundantConstituentsCheck};
pub use declarations::{
    DeclarationMergingCheck, DuplicateEnumValuesCheck, MisusedNewCheck, NoExplicitAnyCheck,
    NoNamespaceCheck, ThisAliasCheck,
};
pub use type_syntax::{
    MisleadingReturnTypeCheck, PromiseFunctionAsyncCheck, ReadonlyParameterTypesCheck,
    UnnecessaryTypeArgumentsCheck, UnnecessaryTypeParametersCheck,
};
pub use typed::{
    ConfusingVoidCheck, EnumAssignmentCheck, NonNullableAssertionStyleCheck, ReturnAwaitCheck,
    StrictBooleanCheck, StrictVoidReturnCheck, SwitchExhaustivenessCheck, UnnecessaryConditionCheck,
    UnsafeTypeAssertionCheck, UseDisposablesCheck,
    AwaitThenableCheck, BaseToStringCheck, BooleanLiteralCompareCheck, EnumComparisonCheck, FloatingPromiseCheck,
    MisusedPromiseCheck, NoArrayDeleteCheck, NoForInArrayCheck, OnlyThrowErrorCheck, OperandPolicy,
    RestrictOperandsCheck, RestrictTemplateCheck, TemplatePolicy, Typed, TypedFind,
    UnaryMinusCheck, UnboundMethodCheck, UnnecessaryAssertionCheck, UnsafeAnyCheck, UnsafeSite,
};
