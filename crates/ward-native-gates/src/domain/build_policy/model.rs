//! What the build files declare: plugins, dependencies and build requirements with their lines,
//! and the build tool versions the wrappers and manifests name.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildEcosystem {
    Maven,
    Gradle,
    Node,
    Python,
    Cargo,
    Dotnet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclarationKind {
    Plugin,
    Dependency,
    BuildRequirement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    None,
    Undeterminable,
    Locked,
    ExternalParent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub ecosystem: BuildEcosystem,
    pub kind: DeclarationKind,
    pub name: String,
    pub version: Option<String>,
    pub section: String,
    pub identity: String,
    pub file: String,
    pub line: usize,
    pub flag: Flag,
}

impl Declaration {
    pub fn versioned(&self) -> bool {
        self.version.as_ref().is_some_and(|version| !version.trim().is_empty())
    }

    pub fn version_text(&self) -> &str {
        self.version.as_deref().unwrap_or("")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolVersion {
    pub tool: String,
    pub version: String,
    pub file: String,
    pub line: usize,
}

/// A named thing of a build file with the line it is written on; `detail` is what the rule that reads it needs
/// (the version of a locked crate, empty otherwise).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub name: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
}

/// The `[package]` table of a Cargo manifest: whether the crate can be published, and the common metadata fields it sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateMetadata {
    pub name: String,
    pub publishable: bool,
    pub present: Vec<String>,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildModel {
    pub declarations: Vec<Declaration>,
    pub tools: Vec<ToolVersion>,
    pub crates: Vec<CrateMetadata>,
    pub features: Vec<Located>,
    pub wildcards: Vec<Located>,
    pub locked: Vec<Located>,
}

impl BuildModel {
    pub fn plus(mut self, other: BuildModel) -> BuildModel {
        self.declarations.extend(other.declarations);
        self.tools.extend(other.tools);
        self.crates.extend(other.crates);
        self.features.extend(other.features);
        self.wildcards.extend(other.wildcards);
        self.locked.extend(other.locked);
        self
    }
}

/// A build file that cannot be read or parsed; the message starts with the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildFileError(pub String);

impl BuildFileError {
    pub fn new(file: &str, detail: &str) -> BuildFileError {
        BuildFileError(format!("{file}: {detail}"))
    }
}

impl std::fmt::Display for BuildFileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Reads the build files of one directory of a project, one reader per build tool.
pub trait BuildModelReader {
    /// The member directories (relative to the root) this directory's build file lists.
    fn modules(&self, root: &std::path::Path, dir: &str) -> Result<Vec<String>, BuildFileError>;

    fn read(&self, root: &std::path::Path, dir: &str) -> Result<BuildModel, BuildFileError>;
}

/// Reads the whole model of a project: every directory its build files reach.
pub trait BuildFiles {
    fn read(&self, root: &std::path::Path) -> Result<BuildModel, BuildFileError>;
}
