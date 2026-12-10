//! The `.editorconfig` of a project, read as the settings of each file: Ward's own `ward_*` keys
//! and the standard keys that overlap the formatter's options.

mod glob;
mod layout;
mod options;
mod parser;
mod settings;
mod values;

pub(super) use parser::{EditorConfigFile, FILE_NAME, parse};
pub(super) use settings::resolve;
