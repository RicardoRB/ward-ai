//! The build policy: what the build files declare, the six rules over it and the reading of the
//! build files by tool.

pub mod gradle_core;
pub mod maven_lifecycle;
pub mod model;
pub mod rule;
pub mod rules;
pub mod versions;

pub use model::{BuildEcosystem, BuildFileError, BuildFiles, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag, ToolVersion};
pub use rule::{BuildPolicyFinding, BuildRule};
pub use rules::{check, BuildPolicyInput};
