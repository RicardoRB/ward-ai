//! The adapters of `ward format`: `.editorconfig` settings, the files to format and the source
//! files themselves.

mod editorconfig;
mod files;
mod targets;

pub use files::FileSystemSourceFiles;
pub use targets::EditorConfigFormatTargets;
