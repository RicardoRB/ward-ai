//! The detected project and the port that detects it.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Java,
    Python,
}

impl Language {
    pub fn name(self) -> &'static str {
        match self {
            Language::Java => "JAVA",
            Language::Python => "PYTHON",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Language::Java => "Java",
            Language::Python => "Python",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildTool {
    Uv,
    Poetry,
    Pdm,
    Hatch,
    Pip,
    None,
}

impl BuildTool {
    pub fn name(self) -> &'static str {
        match self {
            BuildTool::Uv => "UV",
            BuildTool::Poetry => "POETRY",
            BuildTool::Pdm => "PDM",
            BuildTool::Hatch => "HATCH",
            BuildTool::Pip => "PIP",
            BuildTool::None => "NONE",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            BuildTool::Uv => "uv",
            BuildTool::Poetry => "Poetry",
            BuildTool::Pdm => "PDM",
            BuildTool::Hatch => "Hatch",
            BuildTool::Pip => "pip",
            BuildTool::None => "sources only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framework {
    Django,
    FastApi,
    Flask,
    None,
}

impl Framework {
    pub fn name(self) -> &'static str {
        match self {
            Framework::Django => "DJANGO",
            Framework::FastApi => "FASTAPI",
            Framework::Flask => "FLASK",
            Framework::None => "NONE",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Framework::Django => "Django",
            Framework::FastApi => "FastAPI",
            Framework::Flask => "Flask",
            Framework::None => "None",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub language: Language,
    pub build_tool: BuildTool,
    pub framework: Framework,
    /// The target language version, such as `3.12`; empty when none is detected.
    pub language_version: String,
}

impl Project {
    pub fn new(root: PathBuf, language: Language, build_tool: BuildTool, framework: Framework) -> Project {
        Project { root, language, build_tool, framework, language_version: String::new() }
    }
}

/// The projects nested below a project root, each with a build file of its own.
pub trait ProjectDiscovery {
    /// The projects below `root`, not `root` itself, sorted by path.
    fn nested(&self, root: &Path) -> Vec<Project>;
}

/// Finds the project that contains a directory.
pub trait ProjectInspection {
    fn detect(&self, start: &Path) -> Option<Project>;
}
