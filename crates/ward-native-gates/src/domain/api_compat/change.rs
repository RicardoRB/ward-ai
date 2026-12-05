//! One incompatible change.

use ward_analysis_api::domain::api::ApiLocation;

/// The marker of a declaration the revision no longer has.
pub(super) const REMOVED: &str = "removed";

/// An incompatible change: its kind (the rule suffix), the declaration it hits and the signatures
/// before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiChange {
    /// The kind, such as `member-removed`.
    pub kind: String,
    /// The qualified name of the type.
    pub type_name: String,
    /// The member name, empty for a change of the type.
    pub member: String,
    /// The signature before.
    pub before: String,
    /// The signature after.
    pub after: String,
    /// Where the change is reported.
    pub location: ApiLocation,
}

impl ApiChange {
    /// The message: `Type#member: before -> after`.
    #[must_use]
    pub fn message(&self) -> String {
        let owner = if self.member.is_empty() {
            self.type_name.clone()
        } else {
            format!("{}#{}", self.type_name, self.member)
        };
        format!("{owner}: {} -> {}", self.before, self.after)
    }
}
