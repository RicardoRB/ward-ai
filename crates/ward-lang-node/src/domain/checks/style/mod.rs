//! The style checks of TypeScript and JavaScript rules: javadoc comments, callbacks, member names,
//! Biome's type and JSX checks, decorated classes and process options.

mod arrow;
mod comment_text;
mod declarations;
mod decorated;
mod javadoc;
mod javadoc_members;
mod javadoc_method;
mod javadoc_tags;
mod members;
mod shell;
mod tree;
mod void_types;

pub use arrow::ArrowCallbackCheck;
pub use comment_text::CommentTextCheck;
pub use declarations::{ImplicitAnyLetCheck, MisleadingInstantiatorCheck};
pub use decorated::{
    ClassCondition, DecoratedClassCheck, DecoratedFilters, MemberCondition, NameCondition,
    NodeCondition, ScopeCondition,
};
pub use javadoc::{JavadocAlignCheck, JavadocPositionCheck, MissingJavadocTypeCheck};
pub use javadoc_members::{MisplacedTagsCheck, MissingMemberDocCheck, Target, TypeParametersCheck};
pub use javadoc_method::{JavadocMethodCheck, JavadocParamOrderCheck};
pub use javadoc_tags::{
    IllegalTagCheck, JavadocEndDelimiterCheck, LinkFirstOccurrenceCheck, TagContinuationCheck,
    ThrowsOrderCheck,
};
pub use members::MemberPropertyCheck;
pub use shell::ShellOptionCheck;
pub use void_types::{ConfusingVoidTypeCheck, VoidTypeReturnCheck};
