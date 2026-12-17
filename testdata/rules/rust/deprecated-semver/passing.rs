#[deprecated(since = "1.2.3", note = "use other")]
pub fn old() {}

#[deprecated(since = "TBD")]
pub fn pending() {}

#[deprecated(note = "gone")]
pub fn plain() {}

// #[deprecated(since = "soon")]
pub fn described() -> &'static str {
    "#[deprecated(since = \"soon\")]"
}
