//! The `coverage` and `crap` gates over the file system and the Python, Java, Kotlin, Swift, Rust and C#
//! frontends.

use super::function_measure::measure_functions;
use crate::application::analysis::SourceUnits;
use crate::application::command_gate::CommandQualityGate;
use crate::application::gates::NativeGates;
use crate::domain::partial::Focus;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::minified;
use crate::domain::process::CommandExecutor;
use crate::domain::project::{BuildTool, Project};
use crate::infrastructure::analysis::core_gates::into_result;
use crate::infrastructure::analysis::{csharp_functions, java_functions, kotlin_functions, rust_functions, swift_functions};
use crate::infrastructure::analysis::minimum_gates::{self, CoverageMinimumGate};
use crate::infrastructure::analysis::xcode_test_gate::XcodeTestGate;
use crate::infrastructure::analysis::mutation_gates::{self, MutationScoreGate};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::structural::complexities;
use ward_native_gates::application::coverage::{
    CoverageFiles, CoverageGate, CoverageSettings, CrapGate, CrapSettings, FunctionMeasures, SourceFile, SourceListing,
};
use ward_native_gates::domain::coverage::{Function, LineHits};
use ward_native_gates::infrastructure::coverage as reports;

/// The highest CRAP score a function may have when the gate sets no `crap-max`.
const DEFAULT_CRAP_MAX: u32 = 30;
const PYTHON_REPORT: &str = "coverage.lcov";
const NODE_REPORT: &str = "coverage/lcov.info";

/// The check types this module runs.
const TYPES: [&str; 2] = ["coverage", "crap"];

pub struct FileSystemCoverage;

impl CoverageFiles for FileSystemCoverage {
    fn module_directories(&self, root: &Path) -> Vec<PathBuf> {
        reports::module_directories(root)
    }

    fn matching(&self, root: &Path, glob: &str) -> Vec<PathBuf> {
        reports::matching(root, glob)
    }

    fn is_file(&self, file: &Path) -> bool {
        file.is_file()
    }

    fn modified(&self, file: &Path) -> SystemTime {
        reports::modified(file)
    }

    fn read(&self, path: &Path) -> Result<LineHits, String> {
        reports::read_report(path)
    }
}

/// The Python, Java, Kotlin, Swift, Rust, C#, TypeScript and JavaScript files of the project, and their
/// functions.
pub struct ProjectSources {
    units: Rc<dyn SourceUnits>,
}

/// The languages whose functions the `crap` gate measures.
const MEASURED: [AnalysisLanguage; 8] = [AnalysisLanguage::Python, AnalysisLanguage::Java, AnalysisLanguage::Kotlin, AnalysisLanguage::Swift, AnalysisLanguage::Rust, AnalysisLanguage::CSharp, AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript];

impl ProjectSources {
    pub fn new(units: Rc<dyn SourceUnits>) -> ProjectSources {
        ProjectSources { units }
    }
}

impl SourceListing for ProjectSources {
    fn sources(&self, root: &Path) -> Vec<SourceFile> {
        let units = self.units.read(root, &MEASURED).unwrap_or_default();
        units.iter().filter(|unit| !minified_script(unit)).map(|unit| SourceFile { path: unit.path().to_owned(), text: unit.text().to_owned() }).collect()
    }

    fn members(&self, root: &Path) -> Option<Vec<PathBuf>> {
        crate::infrastructure::project::build_members(root)
    }
}

/// A minified script is build output, as the `ward` gate treats it.
fn minified_script(unit: &SourceUnit) -> bool {
    let name = unit.path().rsplit('/').next().unwrap_or_default();
    matches!(unit.language(), AnalysisLanguage::JavaScript | AnalysisLanguage::TypeScript) && (minified::minified_name(name) || minified::minified_text(unit.text()))
}

impl FunctionMeasures for ProjectSources {
    fn functions(&self, file: &SourceFile) -> Result<Option<Vec<Function>>, String> {
        let (language, frontend): (AnalysisLanguage, &dyn LanguageFrontend) = if file.path.ends_with(".py") {
            (AnalysisLanguage::Python, &PythonFrontend)
        } else if file.path.ends_with(".java") {
            (AnalysisLanguage::Java, &JavaFrontend)
        } else if file.path.ends_with(".kt") {
            (AnalysisLanguage::Kotlin, &KotlinFrontend)
        } else if file.path.ends_with(".swift") {
            (AnalysisLanguage::Swift, &SwiftFrontend)
        } else if file.path.ends_with(".rs") {
            (AnalysisLanguage::Rust, &RustFrontend)
        } else if file.path.ends_with(".cs") {
            (AnalysisLanguage::CSharp, &CSharpFrontend)
        } else if [".ts", ".tsx"].iter().any(|suffix| file.path.ends_with(suffix)) {
            (AnalysisLanguage::TypeScript, &TypeScriptFrontend)
        } else if [".js", ".jsx", ".mjs", ".cjs"].iter().any(|suffix| file.path.ends_with(suffix)) {
            (AnalysisLanguage::JavaScript, &JavaScriptFrontend)
        } else {
            return Ok(None);
        };
        let unit = SourceUnit::new(&file.path, language, &file.text).map_err(|_| "invalid source".to_owned())?;
        let parsed = frontend.parse(&unit);
        if !parsed.diagnostics.is_empty() {
            return Err("syntax errors".to_owned());
        }
        let mut found = Vec::new();
        match language {
            AnalysisLanguage::Java => java_functions::measure(&parsed.tree, &mut found),
            AnalysisLanguage::Kotlin => kotlin_functions::measure(&parsed.tree, &mut found),
            AnalysisLanguage::Swift => swift_functions::measure(&parsed.tree, &mut found),
            AnalysisLanguage::Rust => rust_functions::measure(&parsed.tree, &mut found),
            AnalysisLanguage::CSharp => csharp_functions::measure(&parsed.tree, &mut found),
            AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript => node_functions(&parsed.tree, &mut found),
            _ => measure(&parsed.tree, &mut found),
        }
        Ok(Some(found))
    }
}

/// The functions of `ward:typescript/complexity` and `ward:javascript/complexity`, measured as they do.
fn node_functions(root: &SyntaxNode, found: &mut Vec<Function>) {
    let place = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    found.extend(complexities(root).into_iter().map(|(span, value)| Function {
        start_line: place(span.start_line()),
        end_line: place(span.end_line()),
        start_column: place(span.start_column()),
        complexity: place(value),
    }));
}

/// `measure=decision-points; node=funcdef; name=name` of `ward:python/complexity`.
const NESTED: [&str; 3] = ["funcdef", "classdef", "lambdef"];
const DECISIONS: [&str; 8] = ["if_stmt", "while_stmt", "for_stmt", "except_clause", "case_block", "comp_for", "comp_if", "test>if"];
const TOKEN_DECISIONS: [&str; 3] = ["if_stmt>elif", "and_test>and", "or_test>or"];

fn token_text(node: &SyntaxNode) -> String {
    node.fields.get("text").cloned().unwrap_or_else(|| node.children.iter().map(token_text).collect())
}

fn counts(parent: &SyntaxNode, child: &SyntaxNode) -> u32 {
    let by_text = format!("{}#{}", child.kind, token_text(child));
    let is_token = child.fields.contains_key("text");
    let token = format!("{}>{}", parent.kind, child.kind.replace('\'', ""));
    u32::from(DECISIONS.contains(&child.kind.as_str()) || DECISIONS.contains(&by_text.as_str()) || (is_token && TOKEN_DECISIONS.contains(&token.as_str())))
}

fn decisions(node: &SyntaxNode) -> u32 {
    node.children.iter().filter(|child| !NESTED.contains(&child.kind.as_str())).map(|child| counts(node, child) + decisions(child)).sum()
}

fn measure(node: &SyntaxNode, found: &mut Vec<Function>) {
    measure_functions(node, found, &|node| node.kind == "funcdef", &|node| 1 + decisions(node));
}

pub struct CoverageNativeGates {
    executor: Rc<dyn CommandExecutor>,
    sources: Rc<ProjectSources>,
    others: Box<dyn NativeGates>,
}

impl CoverageNativeGates {
    pub fn new(executor: Rc<dyn CommandExecutor>, units: Rc<dyn SourceUnits>, others: Box<dyn NativeGates>) -> CoverageNativeGates {
        CoverageNativeGates { executor, sources: Rc::new(ProjectSources::new(units)), others }
    }
}

impl NativeGates for CoverageNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        if TYPES.contains(&check.gate_type.as_str()) && check.minimum.is_some() == (check.gate_type == "coverage") {
            return Box::new(ReportGate { check: check.clone(), sources: Rc::clone(&self.sources), executor: Rc::clone(&self.executor) });
        }
        if minimum_gates::TYPES.contains(&check.gate_type.as_str()) && check.minimum.is_some() {
            return Box::new(CoverageMinimumGate::new(check.clone(), Rc::clone(&self.executor)));
        }
        if check.gate_type == "xcodebuild-test" {
            return Box::new(XcodeTestGate::new(check.clone(), Rc::clone(&self.executor)));
        }
        if mutation_gates::TYPES.contains(&check.gate_type.as_str()) && check.minimum.is_some() {
            return Box::new(MutationScoreGate::new(check.clone(), Rc::clone(&self.executor)));
        }
        self.others.create(check, focus)
    }
}

struct ReportGate {
    check: GateConfiguration,
    sources: Rc<ProjectSources>,
    executor: Rc<dyn CommandExecutor>,
}

/// Where the coverage tool of each build tool writes its per-line report, relative to a module; a
/// tool without a conventional location (Swift, Cargo, .NET, Go, sources only) needs `report`.
fn conventional(tool: BuildTool) -> Result<String, String> {
    let path = match tool {
        BuildTool::Maven => "target/site/jacoco/jacoco.xml",
        BuildTool::Gradle => "build/reports/jacoco/test/jacocoTestReport.xml",
        BuildTool::Npm | BuildTool::Pnpm | BuildTool::Yarn | BuildTool::Bun => NODE_REPORT,
        BuildTool::Uv | BuildTool::Poetry | BuildTool::Pdm | BuildTool::Hatch | BuildTool::Pip => PYTHON_REPORT,
        _ => return Err(tool.display_name().to_owned()),
    };
    Ok(path.to_owned())
}

/// What the command of the check did before the reports are read.
enum Ran {
    NoCommand,
    Passed(Box<GateResult>, SystemTime),
    Failed(Box<GateResult>),
}

impl ReportGate {
    /// A check with a `directory` reads the report of a Node package, whatever builds the root.
    fn manager(&self, project: &Project) -> BuildTool {
        if self.check.directory.is_some() { BuildTool::Npm } else { project.build_tool }
    }

    fn ran(&self, project: &Project) -> Ran {
        if self.check.command.is_empty() {
            return Ran::NoCommand;
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        let result = CommandQualityGate::new(&self.check.name, Rc::clone(&self.executor), self.check.command.clone()).execute(project);
        if result.status == GateStatus::Passed {
            Ran::Passed(Box::new(result), SystemTime::UNIX_EPOCH + Duration::from_secs(now))
        } else {
            Ran::Failed(Box::new(result))
        }
    }
}

impl QualityGate for ReportGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let (ran, started) = match self.ran(project) {
            Ran::NoCommand => (None, None),
            Ran::Passed(result, since) => (Some(result), Some(since)),
            Ran::Failed(result) => return *result,
        };
        let files = FileSystemCoverage;
        let settings = &self.check.coverage;
        let outcome = if self.check.gate_type == "crap" {
            let crap = CrapSettings { max: settings.crap_max.unwrap_or(DEFAULT_CRAP_MAX), reports: settings.reports.clone(), conventional: conventional(self.manager(project)) };
            CrapGate { name: self.check.name.clone(), settings: crap, files: &files, sources: &*self.sources, measures: &*self.sources }.execute(&project.root)
        } else {
            let minimum = u64::try_from(self.check.minimum.unwrap_or(0)).unwrap_or(0);
            let cover = CoverageSettings { minimum, minimum_branches: settings.minimum_branches.map(u64::from), reports: settings.reports.clone(), conventional: conventional(self.manager(project)) };
            CoverageGate { name: self.check.name.clone(), settings: cover, files: &files, sources: &*self.sources }.execute(&project.root, started)
        };
        let mut result = into_result(outcome);
        if self.check.gate_type == "coverage" {
            result.errors = None;
            result.warnings = None;
        }
        if let Some(command) = ran {
            result = GateResult { command: command.command, exit_code: command.exit_code, duration: command.duration, stdout: command.stdout, ..result };
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::analysis::UnavailableNativeGates;
    use crate::infrastructure::analysis::FileSystemSourceUnits;
    use crate::infrastructure::process::ProcessCommandExecutor;

    const SOURCE: &str = "def risky(a, b):\n    if a and b:\n        return 1\n    elif a or b:\n        for _ in range(3):\n            pass\n    return [x for x in b if x]\n\n\ndef plain():\n    def inner():\n        if True:\n            pass\n    return 1\n";

    fn sources() -> ProjectSources {
        let executor: Rc<dyn CommandExecutor> = Rc::new(ProcessCommandExecutor);
        ProjectSources { units: Rc::new(FileSystemSourceUnits::new(executor)) }
    }

    #[test]
    fn every_supported_language_has_a_function_measure_or_is_listed_as_not_code() {
        let mut missing = Vec::new();
        for language in ward_analysis_engine::domain::language::all() {
            let key = ward_analysis_engine::domain::language::key(language);
            let (path, text) = match language {
                AnalysisLanguage::Python => ("a.py", "def f():\n    return 1\n"),
                AnalysisLanguage::Java => ("A.java", "class A { void f() {} }"),
                AnalysisLanguage::Kotlin => ("a.kt", "fun f() {}\n"),
                AnalysisLanguage::Swift => ("a.swift", "func f() {}\n"),
                AnalysisLanguage::Rust => ("a.rs", "fn f() {}\n"),
                AnalysisLanguage::CSharp => ("A.cs", "class A { void F() {} }"),
                AnalysisLanguage::TypeScript => ("a.ts", "function f() {}\n"),
                AnalysisLanguage::JavaScript => ("a.js", "function f() {}\n"),
                // Documents and resources, not code with functions.
                AnalysisLanguage::OpenApi | AnalysisLanguage::Android => continue,
            };
            let measured = sources().functions(&SourceFile { path: path.to_owned(), text: text.to_owned() });
            if !MEASURED.contains(&language) || !matches!(measured, Ok(Some(found)) if !found.is_empty()) {
                missing.push(key);
            }
        }
        assert!(missing.is_empty(), "the crap gate measures no function of: {missing:?}");
    }

    #[test]
    fn complexity_counts_decisions_and_leaves_nested_functions_to_themselves() {
        let file = SourceFile { path: "a.py".to_owned(), text: SOURCE.to_owned() };
        let found = sources().functions(&file).expect("parses").expect("python");
        let summary: Vec<(u32, u32)> = found.iter().map(|function| (function.start_line, function.complexity)).collect();
        assert_eq!(summary, [(1, 8), (10, 1), (11, 2)]);
        assert_eq!(sources().functions(&SourceFile { path: "a.txt".to_owned(), text: String::new() }), Ok(None));
        assert!(sources().functions(&SourceFile { path: "b.py".to_owned(), text: "def (".to_owned() }).is_err());
    }

    #[test]
    fn scripts_are_measured_like_their_complexity_rules() {
        let text = "function f(a, b) {\n  if (a && b) { return a ?? b; }\n  const g = () => a ? 1 : 2;\n  return 0;\n}\n";
        for path in ["a.ts", "a.mjs"] {
            let found = sources().functions(&SourceFile { path: path.to_owned(), text: text.to_owned() }).expect("parses").expect("script");
            let summary: Vec<(u32, u32)> = found.iter().map(|function| (function.start_line, function.complexity)).collect();
            // f: if + && + ?? = 4; the arrow function: ?: = 2.
            assert_eq!(summary, [(1, 4), (3, 2)], "{path}");
        }
    }

    #[test]
    fn the_measure_keys_are_the_ones_of_the_python_complexity_rule() {
        let rules = include_str!("../../../../../crates/ward-lang-python/resources/rules/python-structural.toml");
        let decisions = "decisions=if_stmt,while_stmt,for_stmt,except_clause,case_block,comp_for,comp_if,if_stmt>elif,and_test>and,or_test>or,test>if;";
        assert!(rules.contains("nested=funcdef,classdef,lambdef; ") && rules.contains(decisions));
        let all: Vec<&str> = DECISIONS.iter().chain(&TOKEN_DECISIONS).copied().collect();
        assert_eq!(decisions.trim_start_matches("decisions=").trim_end_matches(';').split(',').count(), all.len());
    }

    fn project(name: &str) -> (Project, PathBuf) {
        use crate::domain::project::{Framework, Language};
        let dir = std::env::temp_dir().join(format!("ward-covgate-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        (Project::new(dir.clone(), Language::Python, BuildTool::Pip, Framework::None), dir)
    }

    fn gates() -> CoverageNativeGates {
        let executor: Rc<dyn CommandExecutor> = Rc::new(ProcessCommandExecutor);
        let units: Rc<dyn SourceUnits> = Rc::new(FileSystemSourceUnits::new(Rc::clone(&executor)));
        CoverageNativeGates::new(executor, units, Box::new(UnavailableNativeGates))
    }

    #[test]
    fn each_build_tool_has_the_conventional_report_of_its_coverage_tool() {
        let path = |tool| conventional(tool).unwrap();
        assert_eq!([path(BuildTool::Maven), path(BuildTool::Gradle), path(BuildTool::Pnpm), path(BuildTool::Poetry)], ["target/site/jacoco/jacoco.xml", "build/reports/jacoco/test/jacocoTestReport.xml", "coverage/lcov.info", "coverage.lcov"]);
        assert_eq!([BuildTool::SwiftPm, BuildTool::Cargo, BuildTool::None].map(|tool| conventional(tool).unwrap_err()), ["SwiftPM", "Cargo", "sources only"]);
    }

    #[test]
    fn coverage_and_crap_gates_read_the_lcov_report_of_the_project() {
        let (project, dir) = project("run");
        assert!(std::fs::write(dir.join("a.py"), SOURCE).is_ok());
        std::thread::sleep(Duration::from_millis(1100));
        assert!(std::fs::write(dir.join("coverage.lcov"), "SF:a.py\nDA:2,1\nDA:3,1\nDA:4,0\nDA:7,0\nend_of_record\n").is_ok());
        let coverage = GateConfiguration { gate_type: "coverage".to_owned(), minimum: Some(50), ..GateConfiguration::simple("coverage", true, &[]) };
        let passed = gates().create(&coverage, &Focus::Project).execute(&project);
        assert_eq!((passed.status, passed.summary.as_deref()), (GateStatus::Passed, Some("Line coverage 50% meets the minimum of 50%.")));
        let strict = GateConfiguration { minimum: Some(90), ..coverage };
        assert_eq!(gates().create(&strict, &Focus::Project).execute(&project).status, GateStatus::Failed);
        let mut crap = GateConfiguration { gate_type: "crap".to_owned(), ..GateConfiguration::simple("crap", true, &[]) };
        crap.coverage.crap_max = Some(10);
        let scored = gates().create(&crap, &Focus::Project).execute(&project);
        assert_eq!(scored.status, GateStatus::Failed);
        assert_eq!(scored.summary.as_deref(), Some("3 function(s) scored, 1 above 10"));
        let (empty, empty_dir) = self::project("none");
        assert_eq!(gates().create(&strict_none(), &Focus::Project).execute(&empty).status, GateStatus::ExecutionError);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&empty_dir));
    }

    #[test]
    fn a_coverage_check_with_a_directory_reads_the_vitest_report_of_that_package() {
        let (project, dir) = project("package");
        let package = dir.join("apps").join("web");
        assert!(std::fs::create_dir_all(package.join("coverage")).is_ok());
        assert!(std::fs::write(package.join("a.py"), SOURCE).is_ok());
        std::thread::sleep(Duration::from_millis(1100));
        assert!(std::fs::write(package.join("coverage").join("lcov.info"), "SF:a.py\nDA:2,1\nDA:3,1\nDA:4,0\nDA:7,0\nend_of_record\n").is_ok());
        let coverage = GateConfiguration { gate_type: "coverage".to_owned(), minimum: Some(50), directory: Some("apps/web".to_owned()), ..GateConfiguration::simple("coverage", true, &[]) };
        let gate = crate::application::gates::GateFactory::new(Rc::new(ProcessCommandExecutor), Box::new(gates()));
        let configuration = ward_config(coverage);
        let results: Vec<GateResult> = gate.create(&configuration, &[]).iter().map(|gate| gate.execute(&project)).collect();
        assert_eq!((results[0].status, results[0].summary.as_deref()), (GateStatus::Passed, Some("Line coverage 50% meets the minimum of 50%.")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    fn ward_config(check: GateConfiguration) -> crate::domain::config::WardConfiguration {
        crate::domain::config::WardConfiguration { checks: vec![check], max_findings: 50, cache: Default::default() }
    }

    fn strict_none() -> GateConfiguration {
        GateConfiguration { gate_type: "coverage".to_owned(), minimum: Some(1), ..GateConfiguration::simple("coverage", true, &[]) }
    }

    #[test]
    fn the_crap_gate_scores_java_methods_from_the_same_lcov_report() {
        let (project, dir) = project("java");
        assert!(std::fs::write(dir.join("A.java"), "class A {\n  int f(int a) {\n    if (a > 0 && a < 9) { return 1; }\n    return 2;\n  }\n}\n").is_ok());
        std::thread::sleep(Duration::from_millis(1100));
        assert!(std::fs::write(dir.join("coverage.lcov"), "SF:A.java\nDA:3,0\nDA:4,0\nend_of_record\n").is_ok());
        let mut crap = GateConfiguration { gate_type: "crap".to_owned(), ..GateConfiguration::simple("crap", true, &[]) };
        crap.coverage.crap_max = Some(5);
        let scored = gates().create(&crap, &Focus::Project).execute(&project);
        assert_eq!((scored.status, scored.summary.as_deref()), (GateStatus::Failed, Some("1 function(s) scored, 1 above 5")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn the_crap_gate_scores_rust_functions_and_closures_from_the_same_lcov_report() {
        let (project, dir) = project("rust");
        let text = "fn risky(a: i32) -> i32 {\n    let f = |x: i32| x + 1;\n    if a > 0 && a < 9 { return f(1); }\n    2\n}\n\nfn plain() -> i32 {\n    1\n}\n";
        assert!(std::fs::write(dir.join("a.rs"), text).is_ok());
        std::thread::sleep(Duration::from_millis(1100));
        assert!(std::fs::write(dir.join("coverage.lcov"), "SF:a.rs\nDA:2,0\nDA:3,0\nDA:4,0\nDA:8,1\nend_of_record\n").is_ok());
        let mut crap = GateConfiguration { gate_type: "crap".to_owned(), ..GateConfiguration::simple("crap", true, &[]) };
        crap.coverage.crap_max = Some(5);
        let scored = gates().create(&crap, &Focus::Project).execute(&project);
        // risky: complexity 3, no covered line (3 * 3 + 3 = 12); line 2 belongs to the closure (score 2), and plain is covered.
        assert_eq!((scored.status, scored.summary.as_deref()), (GateStatus::Failed, Some("3 function(s) scored, 1 above 5")));
        let found: Vec<_> = scored.findings.items().iter().map(|finding| (finding.file.as_deref(), finding.line, finding.message.as_str())).collect();
        assert_eq!(found, [(Some("a.rs"), Some(1), "CRAP score 12 is above 5 (complexity 3, coverage 0%)")]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn the_crap_gate_scores_csharp_members_from_a_cobertura_report() {
        let (_, dir) = project("csharp");
        let project = Project::new(dir.clone(), crate::domain::project::Language::CSharp, BuildTool::Dotnet, crate::domain::project::Framework::None);
        let source = "class A {\n  int Risky(int a) {\n    if (a > 0 && a < 9) { return 1; }\n    return 2;\n  }\n  int P { get { if (Flag) { return 1; } return 2; } }\n  int Simple() { return 1; }\n  void Outer() {\n    int Local(int b) { if (b > 0) { return 1; } return 2; }\n    Local(1);\n  }\n}\n";
        assert!(std::fs::write(dir.join("A.cs"), source).is_ok());
        std::thread::sleep(Duration::from_millis(1100));
        let lines = |hits: [(u32, u32); 7]| hits.iter().map(|(number, hits)| format!("<line number=\"{number}\" hits=\"{hits}\"/>")).collect::<Vec<_>>().concat();
        let report = format!("<?xml version=\"1.0\"?><coverage><packages><package><classes><class filename=\"A.cs\"><lines>{}</lines></class></classes></package></packages></coverage>", lines([(3, 0), (4, 0), (6, 0), (7, 1), (8, 0), (9, 0), (10, 0)]));
        assert!(std::fs::write(dir.join("coverage.cobertura.xml"), report).is_ok());
        let mut crap = GateConfiguration { gate_type: "crap".to_owned(), ..GateConfiguration::simple("crap", true, &[]) };
        crap.coverage.reports = vec!["coverage.cobertura.xml".to_owned()];
        crap.coverage.crap_max = Some(5);
        let scored = gates().create(&crap, &Focus::Project).execute(&project);
        // Risky, the getter and the local function (complexity 2, no coverage: score 6) fail;
        // Outer has no covered lines of its own, and Simple is covered with complexity 1.
        assert_eq!(scored.status, GateStatus::Failed);
        let places: Vec<_> = scored.findings.items().iter().map(|found| (found.file.as_deref(), found.line, found.message.as_str())).collect();
        let message = "CRAP score 6 is above 5 (complexity 2, coverage 0%)";
        assert_eq!(places, [(Some("A.cs"), Some(2), message), (Some("A.cs"), Some(6), message), (Some("A.cs"), Some(9), message)]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn a_crap_check_with_a_minimum_and_other_native_types_stay_with_the_gates_behind() {
        let (project, dir) = project("other");
        let odd = GateConfiguration { gate_type: "crap".to_owned(), minimum: Some(5), ..GateConfiguration::simple("crap", true, &[]) };
        assert_eq!(gates().create(&odd, &Focus::Project).execute(&project).status, GateStatus::Unavailable);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }
}
