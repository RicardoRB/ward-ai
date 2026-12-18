//! The TypeScript lint checks, ports of typescript-eslint rules: assertions, type constituents,
//! declarations, directive comments and the checks that read type facts.

mod assertions;
mod comments;
mod constituents;
mod decimal;
mod declarations;
mod text;
mod typed;

pub use assertions::{ExtraNonNullAssertionCheck, NonNullOptionalChainCheck, PreferAsConstCheck};
pub use comments::{BanTsCommentCheck, TripleSlashReferenceCheck};
pub use constituents::{DuplicateConstituentsCheck, RedundantConstituentsCheck};
pub use declarations::{
    DeclarationMergingCheck, DuplicateEnumValuesCheck, MisusedNewCheck, NoExplicitAnyCheck,
    NoNamespaceCheck, ThisAliasCheck,
};
pub use typed::{
    AwaitThenableCheck, BaseToStringCheck, BooleanLiteralCompareCheck, EnumComparisonCheck, FloatingPromiseCheck,
    MisusedPromiseCheck, NoArrayDeleteCheck, NoForInArrayCheck, OnlyThrowErrorCheck, OperandPolicy,
    RestrictOperandsCheck, RestrictTemplateCheck, TemplatePolicy, Typed, TypedFind,
    UnaryMinusCheck, UnboundMethodCheck, UnnecessaryAssertionCheck, UnsafeAnyCheck, UnsafeSite,
};
