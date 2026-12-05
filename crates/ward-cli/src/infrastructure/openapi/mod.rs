//! The adapters of the OpenAPI gates: the working tree, Git and the system clock, and the gate
//! factory that wires them.

mod clock;
mod git_revisions;
mod native_gates;
mod project_files;

pub use clock::SystemClock;
pub use git_revisions::GitRevisionFiles;
pub use native_gates::OpenApiNativeGates;
pub use project_files::FileSystemProjectFiles;
