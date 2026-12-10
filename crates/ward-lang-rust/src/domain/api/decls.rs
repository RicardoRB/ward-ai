//! What the files of a Rust crate declare, before visibility and re-exports are applied.

use ward_analysis_api::domain::api::{ApiMember, ApiType};

/// The declarations of every file of a crate.
#[derive(Debug, Default)]
pub(super) struct Decls {
    pub modules: Vec<Module>,
    pub items: Vec<Item>,
    pub impls: Vec<Impl>,
    pub tops: Vec<Top>,
    pub uses: Vec<Use>,
}

/// A module, by dotted path, and whether its declaration is `pub`.
#[derive(Debug)]
pub(super) struct Module {
    pub path: String,
    pub public: bool,
}

/// A type declared in `module`; its name is the simple name.
#[derive(Debug)]
pub(super) struct Item {
    pub module: String,
    pub public: bool,
    pub api: ApiType,
}

/// The members of an inherent `impl` block of the type called `name`.
#[derive(Debug)]
pub(super) struct Impl {
    pub module: String,
    pub name: String,
    pub members: Vec<ApiMember>,
}

/// A free function, constant or static of `module`.
#[derive(Debug)]
pub(super) struct Top {
    pub module: String,
    pub public: bool,
    pub member: ApiMember,
}

/// A `pub use` of the path `target`, visible as `alias` in `module`.
#[derive(Debug)]
pub(super) struct Use {
    pub module: String,
    pub target: Vec<String>,
    pub alias: String,
}
