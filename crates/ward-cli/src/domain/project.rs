//! The detected project and the port that detects it.

use std::path::{Path, PathBuf};

/// Declares an enum whose constants carry the constant name of 0.12.x (`name`) and the name shown
/// to users (`display_name`).
macro_rules! named_enum {
    ($(#[$meta:meta])* $enum:ident { $($variant:ident => ($name:literal, $display:literal)),+ $(,)? }) => {
        $(#[$meta])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $enum {
            $($variant),+
        }

        impl $enum {
            pub fn name(self) -> &'static str {
                match self {
                    $($enum::$variant => $name),+
                }
            }

            pub fn display_name(self) -> &'static str {
                match self {
                    $($enum::$variant => $display),+
                }
            }
        }
    };
}

named_enum!(
    /// The primary language of a project.
    Language {
        Java => ("JAVA", "Java"),
        Kotlin => ("KOTLIN", "Kotlin"),
        TypeScript => ("TYPESCRIPT", "TypeScript"),
        JavaScript => ("JAVASCRIPT", "JavaScript"),
        Python => ("PYTHON", "Python"),
        Go => ("GO", "Go"),
        Rust => ("RUST", "Rust"),
        CSharp => ("CSHARP", "C#"),
        Swift => ("SWIFT", "Swift"),
    }
);

named_enum!(
    /// The build tool that defines a project; `None` is a directory with only a `ward.toml`.
    BuildTool {
        Maven => ("MAVEN", "Maven"),
        Gradle => ("GRADLE", "Gradle"),
        Npm => ("NPM", "npm"),
        Pnpm => ("PNPM", "pnpm"),
        Yarn => ("YARN", "Yarn"),
        Bun => ("BUN", "Bun"),
        Uv => ("UV", "uv"),
        Poetry => ("POETRY", "Poetry"),
        Pdm => ("PDM", "PDM"),
        Hatch => ("HATCH", "Hatch"),
        Pip => ("PIP", "pip"),
        Go => ("GO", "Go"),
        Cargo => ("CARGO", "Cargo"),
        Dotnet => ("DOTNET", "dotnet"),
        SwiftPm => ("SWIFTPM", "SwiftPM"),
        Xcode => ("XCODE", "Xcode"),
        Tuist => ("TUIST", "Tuist"),
        XcodeGen => ("XCODEGEN", "XcodeGen"),
        None => ("NONE", "sources only"),
    }
);

named_enum!(
    /// The application framework detected in a project.
    Framework {
        SpringBoot => ("SPRING_BOOT", "Spring Boot"),
        Quarkus => ("QUARKUS", "Quarkus"),
        Micronaut => ("MICRONAUT", "Micronaut"),
        Helidon => ("HELIDON", "Helidon"),
        Dropwizard => ("DROPWIZARD", "Dropwizard"),
        Javalin => ("JAVALIN", "Javalin"),
        Ktor => ("KTOR", "Ktor"),
        Vue => ("VUE", "Vue"),
        Svelte => ("SVELTE", "Svelte"),
        Astro => ("ASTRO", "Astro"),
        Angular => ("ANGULAR", "Angular"),
        Next => ("NEXT", "Next.js"),
        Nest => ("NEST", "NestJS"),
        Fastify => ("FASTIFY", "Fastify"),
        Express => ("EXPRESS", "Express"),
        Django => ("DJANGO", "Django"),
        FastApi => ("FASTAPI", "FastAPI"),
        Flask => ("FLASK", "Flask"),
        Android => ("ANDROID", "Android"),
        None => ("NONE", "None"),
    }
);

/// The tool that runs the per-package tasks of a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRunner {
    None,
    Turbo,
}

impl TaskRunner {
    /// The name `ward detect` shows; none for a project without a task runner.
    pub fn display_name(self) -> Option<&'static str> {
        match self {
            TaskRunner::None => Option::None,
            TaskRunner::Turbo => Some("Turborepo"),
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
    /// Whether the project has a wrapper (`./mvnw`, `./gradlew`), a Podfile or a `.venv`.
    pub wrapper: bool,
    /// Every language of the project, the primary one first.
    pub languages: Vec<Language>,
    pub task_runner: TaskRunner,
}

impl Project {
    pub fn new(root: PathBuf, language: Language, build_tool: BuildTool, framework: Framework) -> Project {
        Project {
            root,
            language,
            build_tool,
            framework,
            language_version: String::new(),
            wrapper: false,
            languages: vec![language],
            task_runner: TaskRunner::None,
        }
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
