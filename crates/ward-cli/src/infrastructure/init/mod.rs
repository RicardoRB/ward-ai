//! The adapters of `ward init`: the files it reads and writes.

use crate::domain::init::ToolchainSetup;
use crate::domain::process::CommandExecutor;
use crate::domain::project::Toolchain;
use std::rc::Rc;

mod dotnet;
mod environment;
mod hooks;
mod jvm;
mod node;
mod python;
mod rust;
mod sections;
mod swift;

pub use environment::GitInitEnvironment;
pub use hooks::GitQualityHooks;
pub use dotnet::DotnetSetup;
pub use jvm::{BuildFilePins, JvmSetup};
pub use node::NodeSetup;
pub use rust::RustSetup;

pub use python::PythonSetup;
pub use sections::{FileConfigurationStorage, OwnedSectionWriter};
pub use swift::SwiftSetup;

/// The setup of each toolchain `ward init` configures.
pub fn toolchain_setups(executor: &Rc<dyn CommandExecutor>) -> Vec<(Toolchain, Box<dyn ToolchainSetup>)> {
    vec![
        (Toolchain::Python, Box::new(PythonSetup::new(executor.clone()))),
        (Toolchain::Jvm, Box::new(JvmSetup::new(executor.clone()))),
        (Toolchain::Rust, Box::new(RustSetup)),
        (Toolchain::Dotnet, Box::new(DotnetSetup)),
        (Toolchain::Swift, Box::new(SwiftSetup::new(executor.clone()))),
        (Toolchain::Node, Box::new(NodeSetup::new(executor.clone()))),
    ]
}

/// Whether `executable` is a file the shell would run from PATH.
fn on_path(executable: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|directory| executable_file(&directory.join(executable))))
}

#[cfg(unix)]
fn executable_file(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable_file(path: &std::path::Path) -> bool {
    path.is_file()
}
