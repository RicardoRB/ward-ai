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

impl Framework {
    /// Whether the framework serves HTTP, so a project of it may publish an OpenAPI spec.
    pub fn serves_http(self) -> bool {
        matches!(self, Framework::SpringBoot | Framework::Quarkus | Framework::Micronaut | Framework::Helidon | Framework::Dropwizard | Framework::Javalin | Framework::Ktor | Framework::Django | Framework::FastApi | Framework::Flask | Framework::Next | Framework::Nest | Framework::Fastify | Framework::Express)
    }
}

/// The family of build tools a project belongs to; init and doctor choose their support by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Toolchain {
    Jvm,
    Node,
    Python,
    Go,
    Rust,
    Dotnet,
    Swift,
    None,
}

impl BuildTool {
    pub fn toolchain(self) -> Toolchain {
        match self {
            BuildTool::Maven | BuildTool::Gradle => Toolchain::Jvm,
            BuildTool::Npm | BuildTool::Pnpm | BuildTool::Yarn | BuildTool::Bun => Toolchain::Node,
            BuildTool::Uv | BuildTool::Poetry | BuildTool::Pdm | BuildTool::Hatch | BuildTool::Pip => Toolchain::Python,
            BuildTool::Go => Toolchain::Go,
            BuildTool::Cargo => Toolchain::Rust,
            BuildTool::Dotnet => Toolchain::Dotnet,
            BuildTool::SwiftPm | BuildTool::Xcode | BuildTool::Tuist | BuildTool::XcodeGen => Toolchain::Swift,
            BuildTool::None => Toolchain::None,
        }
    }

    /// The executable on PATH that runs this build tool; the display name when 0.12.x names none.
    pub fn executable(self) -> &'static str {
        match self {
            BuildTool::Maven => "mvn",
            BuildTool::Gradle => "gradle",
            BuildTool::SwiftPm => "swift",
            BuildTool::Xcode | BuildTool::Tuist | BuildTool::XcodeGen => "xcodebuild",
            BuildTool::None => "",
            BuildTool::Yarn => "yarn",
            BuildTool::Bun => "bun",
            other => other.display_name(),
        }
    }
}

/// The tool that runs the per-package tasks of a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRunner {
    None,
    Turbo,
    /// A member of a Turborepo workspace, whose root installs its dependencies.
    TurboMember,
}

impl TaskRunner {
    /// The name `ward detect` shows; none for a project without a task runner.
    pub fn display_name(self) -> Option<&'static str> {
        match self {
            TaskRunner::None => Option::None,
            TaskRunner::Turbo | TaskRunner::TurboMember => Some("Turborepo"),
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
    /// The nearest enclosing directory with a `.git` entry, else the project root.
    pub repository_root: PathBuf,
    /// The Xcode scheme `ward init --scheme` names, instead of the one shared scheme.
    pub xcode_scheme: Option<String>,
}

impl Project {
    pub fn new(root: PathBuf, language: Language, build_tool: BuildTool, framework: Framework) -> Project {
        Project {
            language,
            build_tool,
            framework,
            language_version: String::new(),
            wrapper: false,
            languages: vec![language],
            task_runner: TaskRunner::None,
            repository_root: root.clone(),
            root,
            xcode_scheme: None,
        }
    }

    /// The project with its root moved into `directory`, a `/` path below it; `self` when none.
    pub fn within(&self, directory: Option<&str>) -> Project {
        match directory {
            Some(path) => Project { root: path.split('/').fold(self.root.clone(), |root, part| root.join(part)), ..self.clone() },
            None => self.clone(),
        }
    }

    /// The wrapper when the project has one, else the build tool's executable on PATH.
    pub fn build_executable(&self) -> &'static str {
        match self.build_tool {
            BuildTool::Maven if self.wrapper => "./mvnw",
            BuildTool::Gradle if self.wrapper => "./gradlew",
            tool => tool.executable(),
        }
    }

    /// The `/`-separated path of the project below its repository root; empty at the root.
    pub fn project_path(&self) -> String {
        self.root.strip_prefix(&self.repository_root).map(|path| path.to_string_lossy().replace('\\', "/")).unwrap_or_default()
    }

    /// Whether the project sits below the repository root rather than at it.
    pub fn nested(&self) -> bool {
        !self.project_path().is_empty()
    }

    /// Where a tool that installs `at_repository_root` puts its files for this project.
    pub fn install_root(&self, at_repository_root: bool) -> &Path {
        if at_repository_root && self.nested() { &self.repository_root } else { &self.root }
    }

    /// The project path a tool installed at [`Project::install_root`] needs, or empty.
    pub fn install_path(&self, at_repository_root: bool) -> String {
        if at_repository_root && self.nested() { self.project_path() } else { String::new() }
    }
}

/// `path` as a file-name fragment: lower case, runs of other characters as one `-`.
pub fn slug(path: &str) -> String {
    let mut out = String::new();
    for character in path.to_lowercase().chars() {
        if character.is_ascii_lowercase() || character.is_ascii_digit() {
            out.push(character);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

/// The projects nested below a project root, each with a build file of its own.
pub trait ProjectDiscovery {
    /// The projects below `root`, not `root` itself, sorted by path.
    fn nested(&self, root: &Path) -> Vec<Project>;

    /// The members of the Node workspace at `root` that hold another language's build file, as
    /// that language's projects.
    fn own_language_members(&self, _root: &Path) -> Vec<Project> {
        Vec::new()
    }

    /// Every project of the repository containing `start`, each rooted at its outermost build, with
    /// how many build modules were grouped under it; empty when the discovery cannot scan.
    fn discover(&self, _start: &Path) -> Vec<DiscoveredProject> {
        Vec::new()
    }
}

/// A project found by repository discovery, with the build modules grouped under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredProject {
    pub project: Project,
    pub module_count: usize,
}

/// Whether a path is a directory or a regular file.
pub trait PathKinds {
    fn is_directory(&self, path: &Path) -> bool;
    fn is_file(&self, path: &Path) -> bool;
}

/// Finds the project that contains a directory.
pub trait ProjectInspection {
    fn detect(&self, start: &Path) -> Option<Project>;
}
