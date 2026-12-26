//! The build files init changes in a Maven or Gradle project: the JaCoCo and PIT plugins of the
//! coverage and mutation gates, pinned for the JDK and build tool the project runs on, and the
//! default lifecycle plugin versions of the strict build policy.

mod gradle;
mod pins;
mod pom;

pub use pins::BuildFilePins;

use super::on_path;
use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::doctor::java_feature;
use crate::domain::init::compatibility::{java_warning, resolve, resolved, Candidate, Finding, Outcome, ToolchainSnapshot, GRADLE_CATALOG, JACOCO_ENGINE, JACOCO_MAVEN, MAVEN_CATALOG, PITEST_ENGINE, PITEST_PLUGIN, PIT_MAVEN};
use crate::domain::init::{Approval, BuildFileChange, ConfigTarget, GateOmission, GateOption, Preset, ToolchainSetup};
use crate::domain::process::CommandExecutor;
use crate::domain::project::{BuildTool, Project};
use regex::Regex;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use crate::infrastructure::project::{applies_jvm, gradle_release, maven_release, gradle_android_modules, gradle_kotlin_modules, gradle_script, gradle_settings, gradle_skipped_modules, has_kotlin_sources, maven_java_modules, maven_skipped_modules};
use ward_native_gates::domain::build_policy::maven_lifecycle::for_packaging;

const DEFAULT_PACKAGE: &str = "com.example";
const LAYERS: [&str; 13] = ["domain", "application", "infrastructure", "adapter", "adapters", "core", "controller", "service", "repository", "model", "api", "web", "persistence"];
const JACOCO_PLUGIN: &str = "<plugin>\n  <groupId>org.jacoco</groupId>\n  <artifactId>jacoco-maven-plugin</artifactId>\n  <version>0.8.13</version>\n  <executions>\n    <execution>\n      <goals>\n        <goal>prepare-agent</goal>\n      </goals>\n    </execution>\n    <execution>\n      <id>report</id>\n      <phase>test</phase>\n      <goals>\n        <goal>report</goal>\n      </goals>\n    </execution>\n  </executions>\n</plugin>\n";
const PIT_PLUGIN: &str = "<plugin>\n  <groupId>org.pitest</groupId>\n  <artifactId>pitest-maven</artifactId>\n  <version>1.30.1</version>\n  <dependencies>\n    <dependency>\n      <groupId>org.pitest</groupId>\n      <artifactId>pitest-junit5-plugin</artifactId>\n      <version>1.2.3</version>\n    </dependency>\n  </dependencies>\n</plugin>\n";
const PIT_THRESHOLD: &str = "  <configuration>\n    <mutationThreshold>60</mutationThreshold>\n  </configuration>\n</plugin>\n";
/// The Maven plugin of each gate: `(gate, artifact, declaration)`.
const MAVEN_TOOLS: [(&str, &str, &str); 2] = [("coverage", JACOCO_MAVEN, JACOCO_PLUGIN), ("mutation", PIT_MAVEN, PIT_PLUGIN)];

/// The tools of each gate the catalog pins.
fn gate_tools(build_tool: BuildTool, gate: &str) -> &'static [&'static str] {
    match (build_tool, gate) {
        (BuildTool::Maven, "coverage") => &[JACOCO_MAVEN],
        (BuildTool::Maven, "mutation") => &[PIT_MAVEN],
        (_, "coverage") => &[JACOCO_ENGINE],
        (_, "mutation") => &[PITEST_PLUGIN, PITEST_ENGINE],
        _ => &[],
    }
}

fn catalog(build_tool: BuildTool) -> &'static [Candidate] {
    if build_tool == BuildTool::Maven { &MAVEN_CATALOG } else { &GRADLE_CATALOG }
}

/// One build file and what init does to it.
struct Edit {
    file: PathBuf,
    original: String,
    content: String,
    tools: Vec<String>,
    details: Vec<String>,
    warnings: Vec<String>,
    /// The module build files of a multi-module build, each with what init adds to it.
    modules: Vec<Edit>,
}

impl Edit {
    fn read(file: PathBuf, build_tool: &str) -> Result<Edit, String> {
        let original = fs::read_to_string(&file).map_err(|error| format!("Could not configure {build_tool} tools in {}: {error}", file.display()))?;
        Ok(Edit { file, content: original.clone(), original, tools: Vec::new(), details: Vec::new(), warnings: Vec::new(), modules: Vec::new() })
    }
}

pub struct JvmSetup {
    executor: Rc<dyn CommandExecutor>,
    /// The snapshot of the last root inspected: init asks for it several times per run.
    snapshot: RefCell<Option<(PathBuf, ToolchainSnapshot)>>,
}

impl JvmSetup {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> JvmSetup {
        JvmSetup { executor, snapshot: RefCell::new(None) }
    }

    fn inspect(&self, project: &Project) -> ToolchainSnapshot {
        if let Some((root, snapshot)) = self.snapshot.borrow().as_ref().filter(|(root, _)| *root == project.root) {
            log::debug!("event=jvm-inspection status=cached root={}", root.display());
            return snapshot.clone();
        }
        let snapshot = self.read_snapshot(project);
        *self.snapshot.borrow_mut() = Some((project.root.clone(), snapshot.clone()));
        snapshot
    }

    fn read_snapshot(&self, project: &Project) -> ToolchainSnapshot {
        let result = self.executor.execute(&[project.build_executable().to_owned(), "--version".to_owned()], &project.root);
        let output = result.succeeded().then_some(result.stdout);
        let capture = |pattern: &str, text: &str| Regex::new(pattern).ok().and_then(|regex| regex.captures(text)).map(|found| found[1].to_owned());
        let maven = project.build_tool == BuildTool::Maven;
        let (version_pattern, jdk_pattern) = if maven { (r"Apache Maven\s+([0-9]\S*)", r"Java version:\s*([0-9][^\s,]*)") } else { (r"(?m)^Gradle\s+([0-9]\S*)", r"Launcher JVM:\s+([0-9]\S*)") };
        let build = if maven { fs::read_to_string(project.root.join("pom.xml")).unwrap_or_default() } else { script_file(&project.root).and_then(|file| fs::read_to_string(file).ok()).unwrap_or_default() };
        log::info!("event=jvm-inspection status={}", if output.is_some() { "read" } else { "no-version" });
        ToolchainSnapshot {
            build_tool_version: output.as_deref().and_then(|text| capture(version_pattern, text)),
            runtime_jdk: output.as_deref().and_then(|text| capture(jdk_pattern, text)).and_then(|version| java_feature(&version)),
            release: if maven { maven_release(&build) } else { gradle_release(&build) },
            plugins: if maven { maven_plugins(&build) } else { gradle_plugins(&build) },
        }
    }

    fn findings(&self, project: &Project, gates: &[&str]) -> Result<Vec<Finding>, String> {
        if project.build_tool == BuildTool::Maven {
            unreadable_pom(&fs::read_to_string(project.root.join("pom.xml")).unwrap_or_default()).map_or(Ok(()), Err)?;
        }
        let tools: Vec<&str> = gates.iter().flat_map(|gate| gate_tools(project.build_tool, gate)).copied().collect();
        resolved(&self.inspect(project), catalog(project.build_tool), &tools)
    }

    fn compute(&self, project: &Project, gates: &[GateOption], preset: Option<Preset>, approve: Approval) -> Result<Edit, String> {
        let selected: Vec<&str> = gates.iter().map(|gate| gate.id.as_str()).collect();
        let findings = self.findings(project, &selected)?;
        let warning = self.inspect(project).runtime_jdk.and_then(java_warning);
        if project.build_tool == BuildTool::Maven { maven_edit(project, &selected, &findings, warning, preset, approve) } else { gradle_edit(project, &selected, &findings, warning) }
    }
}

/// Why 0.12.x's parser rejects `pom` before init writes anything, in the parser's words for the
/// cases a user meets: a DOCTYPE, an undeclared entity, a truncated document.
fn unreadable_pom(pom: &str) -> Option<String> {
    let problem = if pom.contains("<!DOCTYPE") {
        "DOCTYPE is disallowed when the feature \"http://apache.org/xml/features/disallow-doctype-decl\" set to true.".to_owned()
    } else if let Some(entity) = Regex::new(r"&([A-Za-z_][\w.-]*);").ok()?.captures_iter(pom).map(|found| found[1].to_owned()).find(|name| !["amp", "lt", "gt", "quot", "apos"].contains(&name.as_str())) {
        format!("The entity \"{entity}\" was referenced, but not declared.")
    } else {
        match ward_native_gates::infrastructure::xml::parse(pom) {
            Ok(_) => return None,
            Err(message) if message == "unclosed element" || message == "no root element" => "XML document structures must start and end within the same entity.".to_owned(),
            Err(message) => message,
        }
    };
    Some(format!("Could not inspect Maven compatibility metadata: {problem}"))
}

fn finding<'a>(findings: &'a [Finding], tool: &str) -> Option<&'a Finding> {
    findings.iter().find(|finding| finding.tool == tool)
}

fn unavailable(findings: &[Finding], build_tool: BuildTool, gate: &str) -> Option<String> {
    gate_tools(build_tool, gate).iter().filter_map(|tool| finding(findings, tool)).find(|finding| finding.outcome == Outcome::UnavailableOnJdk).map(|finding| finding.message.clone())
}

fn maven_edit(project: &Project, selected: &[&str], findings: &[Finding], warning: Option<String>, preset: Option<Preset>, approve: Approval) -> Result<Edit, String> {
    let mut edit = Edit::read(project.root.join("pom.xml"), "Maven")?;
    if let Some(warning) = warning {
        edit.warnings.push(warning.clone());
        edit.details.push(warning);
    }
    for module in maven_java_modules(&project.root) {
        edit.modules.push(Edit::read(module.join("pom.xml"), "Maven")?);
    }
    log::info!("event=maven-module-placement modules={}", edit.modules.len());
    for (gate, artifact, snippet) in MAVEN_TOOLS.iter().filter(|(gate, _, _)| selected.contains(gate)) {
        if let Some(reason) = unavailable(findings, BuildTool::Maven, gate) {
            edit.warnings.push(format!("{gate} omitted: {reason}"));
            continue;
        }
        let tool = MavenTool { gate, artifact, snippet, presetted: *gate == "mutation" && Preset::strict_gates(preset), found: finding(findings, artifact) };
        // Both Maven tools are module-placed, as in 0.12.x's `PomTools`.
        if edit.modules.is_empty() { place_in_root(&mut edit, &tool, preset, approve)? } else { place_in_modules(&mut edit, &tool)? }
    }
    pin_lifecycle(&mut edit, selected, preset)?;
    Ok(edit)
}

/// A selected Maven plugin and the compatibility finding of its version.
struct MavenTool<'a> {
    gate: &'a str,
    artifact: &'a str,
    snippet: &'a str,
    /// Whether the strict presets' settings go into the declaration.
    presetted: bool,
    found: Option<&'a Finding>,
}

impl MavenTool<'_> {
    fn selected(&self) -> Option<String> {
        self.found.and_then(|found| found.selected.clone())
    }

    /// The declaration with the preset's settings and the selected version.
    fn declaration(&self) -> String {
        let declaration = if self.presetted { self.snippet.replace("</plugin>\n", PIT_THRESHOLD) } else { self.snippet.to_owned() };
        self.selected().map_or_else(|| declaration.clone(), |chosen| with_version(&declaration, &chosen))
    }

    fn version(&self) -> String {
        self.selected().unwrap_or_else(|| snippet_version(self.snippet))
    }
}

/// Adds the plugin to `edit`'s own build, or moves the version it declares there.
fn place_in_root(edit: &mut Edit, tool: &MavenTool, preset: Option<Preset>, approve: Approval) -> Result<(), String> {
    let artifact = tool.artifact;
    if !pom::declares(&edit.content, artifact) {
        return add_declared(edit, tool);
    }
    match tool.found {
        Some(found) if found.changes_version() => {
            if approve(found) {
                update_version(edit, artifact, found)?;
            } else {
                edit.warnings.push(format!("Compatibility update declined for {artifact}; selected gate was not reconfigured."));
            }
        }
        _ if tool.presetted => edit.warnings.push(format!("{artifact} already declared; {} settings not applied", preset.map(Preset::id).unwrap_or_default())),
        _ => {}
    }
    Ok(())
}

fn add_declared(edit: &mut Edit, tool: &MavenTool) -> Result<(), String> {
    edit.content = pom::add_plugin(&edit.content, &tool.declaration())?;
    edit.tools.push(tool.selected().map_or_else(|| tool.artifact.to_owned(), |chosen| format!("{} {chosen}", tool.artifact)));
    edit.details.push(format!("+ {} {}", tool.artifact, tool.version()));
    Ok(())
}

/// As 0.12.x's `PomModulePlacement`: each Java module without the plugin declares it, and the
/// aggregator pins its version in `pluginManagement`, unless its own build already declares it.
fn place_in_modules(edit: &mut Edit, tool: &MavenTool) -> Result<(), String> {
    let artifact = tool.artifact;
    if pom::has_project_plugin(&edit.content, artifact)? {
        edit.warnings.push(format!("{artifact} is declared in the aggregator's build/plugins, so {} is not placed in modules.", tool.gate));
        return Ok(());
    }
    if edit.modules.iter().all(|module| pom::declares(&module.content, artifact)) {
        return Ok(());
    }
    if !pom::declares(&edit.content, artifact) {
        let group = Regex::new("<groupId>([^<]+)</groupId>").ok().and_then(|pattern| pattern.captures(tool.snippet)).map(|found| found[1].to_owned()).unwrap_or_default();
        let managed = format!("<plugin>\n  <groupId>{group}</groupId>\n  <artifactId>{artifact}</artifactId>\n  <version>{}</version>\n</plugin>\n", tool.version());
        edit.content = pom::add_managed_plugin(&edit.content, &managed)?;
        edit.tools.push(artifact.to_owned());
        edit.details.push(format!("+ {artifact} {} (pluginManagement)", tool.version()));
    }
    for module in edit.modules.iter_mut().filter(|module| !pom::declares(&module.content, artifact)) {
        add_declared(module, tool)?;
    }
    Ok(())
}

/// Moves a plugin of the project-level build to the version the toolchain needs.
fn update_version(edit: &mut Edit, artifact: &str, found: &Finding) -> Result<(), String> {
    let (current, selected) = (found.current.as_deref().unwrap_or_default(), found.selected.as_deref().unwrap_or_default());
    match pom::replace_plugin_version(&edit.content, artifact, current, selected)? {
        Some(updated) => {
            edit.content = updated;
            edit.tools.push(format!("{artifact} {current} -> {selected}"));
            edit.details.push(format!("~ {artifact} {current} -> {selected}"));
        }
        None => edit.warnings.push(format!("Compatibility update skipped for {artifact} because it is not declared in the project-level build; selected gate was not reconfigured.")),
    }
    Ok(())
}

/// The declaration with its first `<version>` element set to `version`.
fn with_version(declaration: &str, version: &str) -> String {
    let (Some(start), Some(end)) = (declaration.find("<version>"), declaration.find("</version>")) else { return declaration.to_owned() };
    format!("{}<version>{version}{}", &declaration[..start], &declaration[end..])
}

fn snippet_version(declaration: &str) -> String {
    Regex::new("<version>([^<]+)</version>").ok().and_then(|pattern| pattern.captures(declaration)).map(|found| found[1].to_owned()).unwrap_or_default()
}

/// The strict build policy wants every default lifecycle plugin pinned.
fn pin_lifecycle(edit: &mut Edit, selected: &[&str], preset: Option<Preset>) -> Result<(), String> {
    if !Preset::strict_gates(preset) || !selected.contains(&"build-policy") {
        return Ok(());
    }
    let before = edit.content.clone();
    for plugin in for_packaging("jar") {
        if !pom::declares(&edit.content, plugin.artifact) {
            let snippet = format!("<plugin>\n  <groupId>org.apache.maven.plugins</groupId>\n  <artifactId>{}</artifactId>\n  <version>{}</version>\n</plugin>\n", plugin.artifact, plugin.version);
            edit.content = pom::add_managed_plugin(&edit.content, &snippet)?;
            edit.details.push(format!("+ {} {} (pluginManagement)", plugin.artifact, plugin.version));
        }
    }
    if edit.content != before && edit.tools.is_empty() {
        edit.tools.push("default lifecycle plugin versions".to_owned());
    }
    Ok(())
}

/// The gates whose plugins and blocks go into each Kotlin or Java module of a multi-module build.
const MODULE_GATES: [&str; 2] = ["coverage", "mutation"];
const NO_KOTLIN_MODULE: &str = "No module applies the Kotlin JVM plugin, or the Java plugin with Java sources, directly, so the coverage and mutation gates stay in the root build script.";

/// The root script edit, with the module scripts of a multi-module build, as 0.12.x's
/// `GradleToolConfigurator` places them: the coverage and mutation gates go into every Kotlin or
/// Java module unless the root applies a JVM plugin itself, the root declares their versioned
/// plugins with `apply false`, and each Android module turns on its unit test coverage.
fn gradle_edit(project: &Project, selected: &[&str], findings: &[Finding], warning: Option<String>) -> Result<Edit, String> {
    let mut edit = root_script(&project.root)?;
    let kotlin = is_kotlin(&edit.file);
    edit.warnings.extend(warning);
    warn_unavailable(&mut edit, selected, findings);
    let placed: Vec<&str> = selected.iter().copied().filter(|gate| unavailable(findings, BuildTool::Gradle, gate).is_none()).collect();
    let version = |tool: &str| finding(findings, tool).and_then(|found| found.selected.clone()).or_else(|| GRADLE_CATALOG.iter().rev().find(|row| row.tool == tool).map(|row| row.version.to_owned())).unwrap_or_default();
    let kotlin_modules = gradle_kotlin_modules(&project.root);
    let root_jvm = applies_jvm(&edit.original);
    let module_gates: Vec<&str> = if kotlin_modules.is_empty() { Vec::new() } else { placed.iter().copied().filter(|gate| MODULE_GATES.contains(gate)).collect() };
    let root_gates: Vec<&str> = if root_jvm || module_gates.is_empty() { placed.clone() } else { placed.iter().copied().filter(|gate| !module_gates.contains(gate)).collect() };
    log::info!("event=gradle-module-placement modules={} root={}", kotlin_modules.len(), if root_jvm { "yes" } else { "no" });
    let declarations = declare_plugins(&mut edit, kotlin, (&root_gates, &module_gates), &version);
    edit.content = gradle::add_plugins(&edit.content, &declarations);
    append_blocks(&mut edit, &root_gates, &version);
    for module in &kotlin_modules {
        edit.modules.push(module_edit(module, &module_gates, &version)?);
    }
    for module in gradle_android_modules(&project.root) {
        edit.modules.push(android_edit(&module, &placed)?);
    }
    if kotlin_modules.is_empty() && !root_jvm && placed.iter().any(|gate| MODULE_GATES.contains(gate)) && has_kotlin_sources(&project.root) {
        edit.warnings.push(NO_KOTLIN_MODULE.to_owned());
    }
    Ok(edit)
}

/// A warning for each selected gate that the build cannot run, in gate order.
fn warn_unavailable(edit: &mut Edit, selected: &[&str], findings: &[Finding]) {
    let mut sorted = selected.to_vec();
    sorted.sort_unstable();
    for gate in sorted {
        if let Some(reason) = unavailable(findings, BuildTool::Gradle, gate) {
            edit.warnings.push(format!("{gate} omitted: {reason}"));
        }
    }
}

/// The plugin declarations for the root and for the modules; the plugins the script has are kept.
fn declare_plugins(edit: &mut Edit, kotlin: bool, (root_gates, module_gates): (&[&str], &[&str]), version: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut declarations = Vec::new();
    for (gate, id, versioned) in gradle::PLUGINS {
        if edit.content.contains(id) {
            continue;
        }
        if root_gates.contains(&gate) {
            let pinned = if versioned { version(id) } else { String::new() };
            declarations.push(gradle::declaration(kotlin, id, &pinned));
            record(edit, id, &pinned);
        } else if module_gates.contains(&gate) && versioned {
            let pinned = version(id);
            declarations.push(gradle::module_declaration(kotlin, id, &pinned));
            record(edit, id, &pinned);
        }
    }
    declarations
}

fn is_kotlin(script: &Path) -> bool {
    script.extension().is_some_and(|extension| extension == "kts")
}

fn append_blocks(edit: &mut Edit, gates: &[&str], version: &dyn Fn(&str) -> String) {
    let kotlin = is_kotlin(&edit.file);
    for (gate, present, tool, engine) in gradle::BLOCKS {
        if gates.contains(&gate) && !edit.content.contains(present) {
            edit.content = format!("{}\n{}\n{}\n", edit.content, gradle::BLOCK_MARKER, gradle::block(kotlin, tool, &version(engine)));
            record(edit, tool, "");
        }
    }
}

/// A Kotlin or Java module script with the module gates' plugins, unversioned, and blocks.
fn module_edit(module: &Path, gates: &[&str], version: &dyn Fn(&str) -> String) -> Result<Edit, String> {
    let script = gradle_script(module).ok_or("Could not configure Gradle tools: a module has no script.")?;
    let kotlin = is_kotlin(&script);
    let mut edit = Edit::read(script, "Gradle")?;
    let mut declarations = Vec::new();
    for (gate, id, _) in gradle::PLUGINS {
        if gates.contains(&gate) && !edit.content.contains(id) {
            declarations.push(gradle::declaration(kotlin, id, ""));
            record(&mut edit, id, "");
        }
    }
    edit.content = gradle::add_plugins(&edit.content, &declarations);
    append_blocks(&mut edit, gates, version);
    Ok(edit)
}

/// An Android module script with the coverage of its debug unit tests turned on.
fn android_edit(module: &Path, gates: &[&str]) -> Result<Edit, String> {
    let script = gradle_script(module).ok_or("Could not configure Gradle tools: a module has no script.")?;
    let kotlin = is_kotlin(&script);
    let mut edit = Edit::read(script, "Gradle")?;
    if gates.contains(&"android-coverage") && !edit.content.contains("enableUnitTestCoverage") {
        edit.content = format!("{}\n{}\n{}\n", edit.content, gradle::BLOCK_MARKER, gradle::android_coverage(kotlin));
        record(&mut edit, "android-coverage", "");
    }
    Ok(edit)
}

fn record(edit: &mut Edit, tool: &str, version: &str) {
    edit.tools.push(tool.to_owned());
    edit.details.push(if version.is_empty() { format!("+ {tool}") } else { format!("+ {tool} {version}") });
}

/// The root script, or a new empty one beside the settings file of a build without a root script.
fn root_script(root: &Path) -> Result<Edit, String> {
    if let Some(file) = script_file(root) {
        return Edit::read(file, "Gradle");
    }
    let settings = gradle_settings(root).ok_or_else(|| "Could not configure Gradle tools: no build.gradle or build.gradle.kts found.".to_owned())?;
    let name = if is_kotlin(&settings) { "build.gradle.kts" } else { "build.gradle" };
    Ok(Edit { file: root.join(name), original: String::new(), content: String::new(), tools: Vec::new(), details: Vec::new(), warnings: Vec::new(), modules: Vec::new() })
}

fn script_file(root: &Path) -> Option<PathBuf> {
    ["build.gradle.kts", "build.gradle"].iter().map(|name| root.join(name)).find(|file| file.is_file())
}

/// The version of every plugin the pom declares with a literal version.
fn maven_plugins(pom: &str) -> Vec<(String, String)> {
    let Ok(pattern) = Regex::new(r"(?s)<plugin>(.*?)</plugin>") else { return Vec::new() };
    let field = |body: &str, name: &str| Regex::new(&format!(r"<{name}>\s*([^<]*?)\s*</{name}>")).ok().and_then(|regex| regex.captures(body)).map(|found| found[1].to_owned());
    pattern.captures_iter(pom).filter_map(|plugin| Some((field(&plugin[1], "artifactId")?, field(&plugin[1], "version")?))).filter(|(artifact, version)| !artifact.is_empty() && !version.is_empty() && !version.starts_with("${")).collect()
}

fn gradle_plugins(script: &str) -> Vec<(String, String)> {
    let Ok(pattern) = Regex::new(r#"id\s*\(?\s*['"]([\w.-]+)['"]\s*\)?\s+version\s+['"]([^'"]+)['"]"#) else { return Vec::new() };
    pattern.captures_iter(script).map(|found| (found[1].to_owned(), found[2].to_owned())).collect()
}

/// The common package of the main Java sources, without a trailing layer name.
fn base_package(root: &Path) -> String {
    let pattern = Regex::new(r"\bpackage\s+([A-Za-z_][\w.]*)\s*;").ok();
    let mut common: Option<Vec<String>> = None;
    for file in java_files(&root.join("src/main/java")) {
        let Some(found) = fs::read_to_string(&file).ok().and_then(|text| pattern.as_ref()?.captures(&text).map(|found| found[1].to_owned())) else { continue };
        let parts: Vec<String> = found.split('.').map(str::to_owned).collect();
        common = Some(match common {
            None => parts,
            Some(current) => current.iter().zip(&parts).take_while(|(left, right)| left == right).map(|(left, _)| left.clone()).collect(),
        });
    }
    let mut common = common.unwrap_or_default();
    if common.len() > 1 && common.last().is_some_and(|last| LAYERS.contains(&last.as_str())) {
        common.pop();
    }
    if common.is_empty() { DEFAULT_PACKAGE.to_owned() } else { common.join(".") }
}

/// As 0.12.x's `MavenCodeRoot`: a Maven aggregator without sources of its own takes the package of
/// its first module with Java sources.
fn code_root(project: &Project) -> PathBuf {
    if project.build_tool != BuildTool::Maven || project.root.join("src/main/java").is_dir() {
        return project.root.clone();
    }
    maven_java_modules(&project.root).into_iter().next().unwrap_or_else(|| project.root.clone())
}

fn java_files(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else { return Vec::new() };
    entries.flatten().map(|entry| entry.path()).flat_map(|path| if path.is_dir() { java_files(&path) } else if path.extension().is_some_and(|extension| extension == "java") { vec![path] } else { Vec::new() }).collect()
}

impl ToolchainSetup for JvmSetup {
    /// The rule file an earlier init wrote for Maven Enforcer: a Ward copy is removed, a user's one
    /// is kept; the plugin entry in pom.xml is the user's to remove.
    fn config_targets(&self, project: &Project, _preset: Option<Preset>, _gates: &[GateOption]) -> Vec<ConfigTarget> {
        let file = project.root.join("config").join("enforcer-rules.xml");
        let Ok(text) = fs::read_to_string(&file) else { return Vec::new() };
        let rest = "; ward:build/dependency-convergence and ward:build/require-upper-bound replace the Enforcer gate, so remove maven-enforcer-plugin from pom.xml if Ward added it";
        if text.starts_with("<!-- managed-by: ward preset=") {
            return vec![ConfigTarget::Remove { file, detail: format!("removed: Ward's earlier config/enforcer-rules.xml{rest}") }];
        }
        vec![ConfigTarget::Keep { file, detail: Some(format!("kept: your config/enforcer-rules.xml is no longer used{rest}")) }]
    }

    fn runtime_jdk(&self, project: &Project) -> Option<u32> {
        self.inspect(project).runtime_jdk
    }

    fn runner_available(&self, project: &Project) -> bool {
        project.wrapper || on_path(project.build_tool.executable())
    }

    fn plan_build(&self, project: &Project, gates: &[GateOption], preset: Option<Preset>, approve: Approval) -> Result<Vec<PlannedFileChange>, String> {
        let mut pending: Vec<Finding> = Vec::new();
        let edit = self.compute(project, gates, preset, &mut |found| {
            let approved = approve(found);
            if !approved {
                pending.push(found.clone());
            }
            approved
        })?;
        // A JDK warning is a detail too, but it writes nothing into the pom.
        let changed = if project.build_tool == BuildTool::Maven { edit.content != edit.original } else { !edit.tools.is_empty() };
        let mut details = if project.build_tool == BuildTool::Maven { Vec::new() } else { edit.warnings };
        details.extend(edit.details);
        details.extend(pending.iter().map(|found| format!("~ {} {} -> {} (requires approval)", found.tool, found.current.as_deref().unwrap_or_default(), found.selected.as_deref().unwrap_or_default())));
        let changed = changed || !pending.is_empty();
        let modules = edit.modules.into_iter().filter(|module| !module.details.is_empty()).map(|module| PlannedFileChange { file: module.file, action: FileAction::Modify, details: module.details });
        let (file, action) = match (changed, edit.file.is_file()) {
            (true, true) => (edit.file, FileAction::Modify),
            (true, false) => (edit.file, FileAction::Create),
            (false, true) => (edit.file, FileAction::Unchanged),
            (false, false) => (gradle_settings(&project.root).unwrap_or(edit.file), FileAction::Unchanged),
        };
        Ok(std::iter::once(PlannedFileChange { file, action, details }).chain(modules).collect())
    }

    fn apply_build(&self, project: &Project, gates: &[GateOption], preset: Option<Preset>, approve: Approval) -> Result<BuildFileChange, String> {
        let mut edit = self.compute(project, gates, preset, approve)?;
        let heading = if project.build_tool == BuildTool::Maven { "Updated pom.xml with Maven tools:" } else { "Updated the Gradle build with tools:" };
        let mut tools = edit.tools.clone();
        for tool in edit.modules.iter().flat_map(|module| &module.tools) {
            if !tools.contains(tool) {
                tools.push(tool.clone());
            }
        }
        let mut change = BuildFileChange { heading: heading.to_owned(), tools, warnings: edit.warnings.clone(), restore: Vec::new() };
        let modules = std::mem::take(&mut edit.modules);
        for edit in std::iter::once(edit).chain(modules) {
            if edit.content != edit.original {
                let existed = edit.file.is_file();
                if let Err(error) = fs::write(&edit.file, &edit.content) {
                    // Put back the scripts already written before the service rolls back the rest.
                    change.restore.iter().for_each(|(file, original)| drop(original.as_ref().map_or_else(|| fs::remove_file(file), |text| fs::write(file, text))));
                    return Err(format!("Could not configure {} tools in {}: {error}", project.build_tool.display_name(), edit.file.display()));
                }
                change.restore.push((edit.file, existed.then_some(edit.original)));
            }
        }
        log::info!("event=jvm-build-configured tools={}", change.tools.len());
        Ok(change)
    }

    fn architecture(&self, project: &Project, _style: &str) -> Result<(Vec<String>, Vec<String>), String> {
        Ok((vec![format!("src/main/java/{}", base_package(&code_root(project)).replace('.', "/"))], Vec::new()))
    }

    fn skipped_modules(&self, project: &Project) -> Vec<String> {
        if project.build_tool == BuildTool::Gradle { gradle_skipped_modules(&project.root) } else { maven_skipped_modules(&project.root) }
    }

    fn omissions(&self, project: &Project, gates: &[String]) -> Vec<GateOmission> {
        let snapshot = self.inspect(project);
        gates
            .iter()
            .filter_map(|gate| {
                let tools = gate_tools(project.build_tool, gate);
                let found = resolve(&snapshot, catalog(project.build_tool), tools);
                found.into_iter().find(|finding| finding.outcome == Outcome::UnavailableOnJdk).map(|finding| GateOmission { gate: gate.clone(), reason: finding.message })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pom_the_parser_of_0_12_x_rejects_stops_init_with_its_message() {
        let pom = "<project><version>1</version></project>";
        assert_eq!(unreadable_pom(pom), None);
        assert_eq!(unreadable_pom(&pom.replace('1', "&bad;")).as_deref(), Some("Could not inspect Maven compatibility metadata: The entity \"bad\" was referenced, but not declared."));
        assert_eq!(unreadable_pom(&pom.replace("</project>", "")).as_deref(), Some("Could not inspect Maven compatibility metadata: XML document structures must start and end within the same entity."));
        assert!(unreadable_pom(&format!("<!DOCTYPE project>{pom}")).is_some_and(|message| message.ends_with("disallow-doctype-decl\" set to true.")));
    }

    use super::*;

    #[test]
    fn a_ward_enforcer_rule_file_is_removed_and_a_users_one_kept() {
        let root = std::env::temp_dir().join(format!("ward-enforcer-{}", std::process::id()));
        fs::create_dir_all(root.join("config")).expect("config dir");
        let project = Project::new(root.clone(), crate::domain::project::Language::Java, BuildTool::Maven, crate::domain::project::Framework::None);
        let setup = JvmSetup::new(Rc::new(crate::infrastructure::process::ProcessCommandExecutor));
        let file = root.join("config").join("enforcer-rules.xml");
        assert_eq!(setup.config_targets(&project, None, &[]), []);
        fs::write(&file, "<!-- managed-by: ward preset=strict -->\n<rules/>").expect("ward file");
        assert!(matches!(&setup.config_targets(&project, None, &[])[..], [ConfigTarget::Remove { detail, .. }] if detail.starts_with("removed: Ward's earlier config/enforcer-rules.xml; ")));
        fs::write(&file, "<rules/>").expect("user file");
        assert!(matches!(&setup.config_targets(&project, None, &[])[..], [ConfigTarget::Keep { detail: Some(detail), .. }] if detail.starts_with("kept: your config/enforcer-rules.xml is no longer used; ")));
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn reads_the_release_and_the_pinned_plugins() {
        assert_eq!(maven_release("<properties><maven.compiler.source>1.8</maven.compiler.source></properties>"), Some(8));
        assert_eq!(maven_release("<maven.compiler.release>${v}</maven.compiler.release><java.version>17</java.version>"), Some(17));
        assert_eq!(maven_plugins("<plugin><artifactId>pitest-maven</artifactId><version>1.17.4</version></plugin><plugin><artifactId>x</artifactId></plugin>"), [("pitest-maven".to_owned(), "1.17.4".to_owned())]);
        assert_eq!(gradle_release("java { sourceCompatibility = JavaVersion.VERSION_1_8 }"), Some(8));
        assert_eq!(gradle_plugins("id(\"info.solidsoft.pitest\") version \"1.15.0\""), [("info.solidsoft.pitest".to_owned(), "1.15.0".to_owned())]);
        assert_eq!(gate_tools(BuildTool::Gradle, "mutation"), [PITEST_PLUGIN, PITEST_ENGINE]);
    }
}

/// Every JVM gate that needs a build-file entry has one for each build tool, every entry belongs
/// to a defined gate, and every pinned tool has catalog rows (`PomToolsContractTest`).
#[cfg(test)]
mod tool_contract_tests {
    use super::*;
    use crate::application::init::jvm::JvmTools;
    use crate::domain::gate_definitions;
    use crate::domain::project::{Framework, Language};

    /// Gates that run the build tool as it is, or run inside Ward, and need no build-file entry.
    const NO_BUILD_FILE: [&str; 5] = ["tests", "compile", "command", "build-policy", "api-compat"];

    fn build_file_gates(build_tool: BuildTool) -> Vec<String> {
        let project = Project::new(PathBuf::from("/p"), Language::Java, build_tool, Framework::None);
        let tools = JvmTools { project: &project, preset: Some(Preset::Strict), available: true, release_tag: true };
        tools.gates().into_iter().map(|gate| gate.id).filter(|id| !NO_BUILD_FILE.contains(&id.as_str())).collect()
    }

    fn catalogued(build_tool: BuildTool, tool: &str) -> bool {
        catalog(build_tool).iter().any(|row| row.tool == tool)
    }

    #[test]
    fn every_jvm_gate_has_a_build_file_entry_for_each_build_tool() {
        for gate in build_file_gates(BuildTool::Maven) {
            assert!(MAVEN_TOOLS.iter().any(|(owner, _, _)| *owner == gate), "gate {gate} has no Maven build-file entry");
            assert!(!gate_tools(BuildTool::Maven, &gate).is_empty(), "gate {gate} pins no Maven tool");
        }
        for gate in build_file_gates(BuildTool::Gradle) {
            assert!(gradle::PLUGINS.iter().any(|(owner, _, _)| *owner == gate), "gate {gate} has no Gradle build-file entry");
            assert!(!gate_tools(BuildTool::Gradle, &gate).is_empty(), "gate {gate} pins no Gradle tool");
        }
    }

    #[test]
    fn every_build_file_entry_belongs_to_a_defined_gate() {
        let gates = MAVEN_TOOLS.iter().map(|(gate, _, _)| *gate).chain(gradle::PLUGINS.iter().map(|(gate, _, _)| *gate)).chain(gradle::BLOCKS.iter().map(|(gate, _, _, _)| *gate));
        for gate in gates {
            assert!(gate_definitions::is_supported(gate), "build-file entry for undefined gate {gate}");
        }
    }

    #[test]
    fn every_pinned_tool_has_catalog_rows() {
        for (gate, artifact, declaration) in MAVEN_TOOLS {
            assert!(catalogued(BuildTool::Maven, artifact), "gate {gate}: {artifact} has no Maven catalog row");
            assert!(declaration.contains(&format!("<artifactId>{artifact}</artifactId>")), "gate {gate}: the declaration is not {artifact}");
        }
        for (gate, id, _) in gradle::PLUGINS {
            assert!(catalogued(BuildTool::Gradle, id), "gate {gate}: {id} has no Gradle catalog row");
        }
        for (gate, _, tool, engine) in gradle::BLOCKS.into_iter().filter(|(_, _, _, engine)| !engine.is_empty()) {
            assert!(catalogued(BuildTool::Gradle, engine), "gate {gate}: block {tool} pins {engine}, which has no Gradle catalog row");
        }
        for build_tool in [BuildTool::Maven, BuildTool::Gradle] {
            for gate in build_file_gates(build_tool) {
                for tool in gate_tools(build_tool, &gate) {
                    assert!(catalogued(build_tool, tool), "gate {gate}: {tool} has no {} catalog row", build_tool.display_name());
                }
            }
        }
    }
}
