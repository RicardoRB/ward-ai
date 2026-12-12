//! The project a native gate reads: the root and the build tool that resolves its dependencies.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildTool {
    Maven,
    Gradle,
    Npm,
    Pnpm,
    Yarn,
    Bun,
    Uv,
    Poetry,
    Pip,
    Cargo,
    SwiftPm,
    Xcode,
    Dotnet,
}

impl BuildTool {
    /// The command of the tool, as `install` hints name it.
    pub fn executable(self) -> &'static str {
        match self {
            BuildTool::Maven => "mvn",
            BuildTool::Gradle => "gradle",
            BuildTool::Npm => "npm",
            BuildTool::Pnpm => "pnpm",
            BuildTool::Yarn => "yarn",
            BuildTool::Bun => "bun",
            BuildTool::Uv => "uv",
            BuildTool::Poetry => "poetry",
            BuildTool::Pip => "pip",
            BuildTool::Cargo => "cargo",
            BuildTool::SwiftPm => "swift",
            BuildTool::Xcode => "xcodebuild",
            BuildTool::Dotnet => "dotnet",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    /// The Git top-level that holds the project, or the root outside a repository; a lockfile is
    /// looked for between the two.
    pub repository_root: PathBuf,
    pub build_tool: BuildTool,
    /// Whether `./mvnw` (or `./gradlew`) exists, which replaces the executable on `PATH`.
    pub wrapper: bool,
}

impl Project {
    /// A project that is its own repository.
    pub fn new(root: PathBuf, build_tool: BuildTool, wrapper: bool) -> Project {
        Project { repository_root: root.clone(), root, build_tool, wrapper }
    }

    /// The executable that runs the build: the wrapper when the project has one.
    pub fn build_executable(&self) -> &'static str {
        match (self.build_tool, self.wrapper) {
            (BuildTool::Maven, true) => "./mvnw",
            (BuildTool::Maven, false) => "mvn",
            (BuildTool::Gradle, true) => "./gradlew",
            (BuildTool::Gradle, false) => "gradle",
            (other, _) => other.executable(),
        }
    }
}

/// Reads the name a build file gives the project; the SBOM root component takes it.
pub trait ProjectNameReader {
    fn read(&self, project: &Project) -> Option<String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_build_tool_names_its_executable() {
        let tools = [BuildTool::Maven, BuildTool::Gradle, BuildTool::Npm, BuildTool::Pnpm, BuildTool::Yarn, BuildTool::Bun, BuildTool::Uv, BuildTool::Poetry, BuildTool::Pip, BuildTool::Cargo, BuildTool::SwiftPm, BuildTool::Xcode, BuildTool::Dotnet];
        let names = tools.map(BuildTool::executable);
        assert_eq!(names, ["mvn", "gradle", "npm", "pnpm", "yarn", "bun", "uv", "poetry", "pip", "cargo", "swift", "xcodebuild", "dotnet"]);
    }
}
