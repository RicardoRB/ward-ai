//! The checks of JSX elements and their ARIA attributes, mirroring Biome 2.5.15's accessibility
//! rules. The ARIA tables are parsed from text the application layer gives; nothing here reads a
//! file.
pub mod attributes;
mod autofill;
mod condition;
pub mod controls;
pub mod elements;
pub mod forward_ref;
pub mod fragments;
pub mod interactions;
pub mod jsx;
pub mod markup;
pub mod roles;
mod subtags;
pub mod table;

pub use attributes::{
    DuplicatePropsCheck, ElementSpec, HandlerPair, JsxAttributeValueCheck, JsxEmptyElementCheck,
    JsxHandlerPairCheck, JsxRequiredAttributeCheck, MediaCaptionCheck, ValueRule,
    VoidElementChildrenCheck,
};
pub use controls::{AutofocusCheck, BlankTargetCheck, ValidAutocompleteCheck};
pub use forward_ref::ForwardRefCheck;
pub use fragments::UselessFragmentsCheck;
pub use interactions::{
    AriaHiddenOnFocusableCheck, InteractiveToNoninteractiveRoleCheck, NoRedundantRolesCheck,
    NoninteractiveElementInteractionsCheck, NoninteractiveTabindexCheck,
    NoninteractiveToInteractiveRoleCheck, SemanticElementCheck, StaticElementInteractionsCheck,
    SvgTitleCheck, UseFocusableInteractiveCheck,
};
pub use markup::{
    AmbiguousAnchorTextCheck, GoogleFontDisplayCheck, HeaderScopeCheck, LabelWithoutControlCheck,
    MisplacedListElementCheck, RedundantAltCheck, SuspiciousSemicolonCheck,
    UnsafeIframeSandboxCheck, ValidLangCheck,
};
pub use roles::{
    ActivedescendantTabindexCheck, AriaPropsCheck, AriaPropsForRoleCheck,
    AriaPropsSupportedByRoleCheck, AriaRoleCheck, AriaUnsupportedElementsCheck, AriaValuesCheck,
    TableCheck,
};
pub use table::{AriaRoleTable, TableError, TableText};
