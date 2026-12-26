//! The text init adds to a Gradle build script, Groovy or Kotlin DSL, as 0.12.x writes it.

use regex::Regex;

pub const PLUGINS_MARKER: &str = "// Ward-managed quality gate plugins";
pub const BLOCK_MARKER: &str = "// Ward-managed quality gate configuration";
const NO_EXECUTION_DATA: &str = "No JaCoCo execution data in this module: add tests so coverage can be checked.";
const PITEST_JUNIT5_VERSION: &str = "1.2.3";

/// A plugin a gate needs: `(gate, id, versioned)`.
pub const PLUGINS: [(&str, &str, bool); 2] = [("coverage", "jacoco", false), ("mutation", "info.solidsoft.pitest", true)];

/// A block a gate needs: `(gate, text that shows it is present, tool name, engine whose version it pins)`.
pub const BLOCKS: [(&str, &str, &str, &str); 3] = [("coverage", "wardCoverageData", "jacoco-coverage-data", "jacoco"), ("coverage", "xml.required", "jacoco-xml-report", ""), ("mutation", "junit5PluginVersion", "pitest-junit5", "pitest")];

fn quote(kotlin: bool, value: &str) -> String {
    if kotlin { format!("\"{value}\"") } else { format!("'{value}'") }
}

/// `id 'x' version 'v'` or `id("x") version "v"`.
pub fn declaration(kotlin: bool, id: &str, version: &str) -> String {
    let base = if kotlin { format!("id(\"{id}\")") } else { format!("id '{id}'") };
    if version.is_empty() { base } else { format!("{base} version {}", quote(kotlin, version)) }
}

/// The root's declaration of a plugin only its modules apply: versioned, `apply false`.
pub fn module_declaration(kotlin: bool, id: &str, version: &str) -> String {
    format!("{} apply false", declaration(kotlin, id, version))
}

/// Turns on AGP's JaCoCo report of the debug unit tests in an Android module; the lint and unit
/// test gates run AGP's own tasks and need no block.
pub fn android_coverage(kotlin: bool) -> &'static str {
    if kotlin {
        "android {\n    buildTypes {\n        getByName(\"debug\") {\n            enableUnitTestCoverage = true\n        }\n    }\n}\n"
    } else {
        "android {\n    buildTypes {\n        debug {\n            enableUnitTestCoverage = true\n        }\n    }\n}\n"
    }
}

/// The body of the block whose tool is `tool`, with `version` its engine's version.
pub fn block(kotlin: bool, tool: &str, version: &str) -> String {
    match tool {
        "jacoco-coverage-data" => format!("jacoco {{\n    toolVersion = {}\n}}\n{}", quote(kotlin, version), coverage_data(kotlin)),
        "jacoco-xml-report" if kotlin => "tasks.named<org.gradle.testing.jacoco.tasks.JacocoReport>(\"jacocoTestReport\") {\n    reports { xml.required.set(true) }\n    outputs.upToDateWhen { false }\n}".to_owned(),
        "jacoco-xml-report" => "tasks.named('jacocoTestReport') {\n    reports { xml.required = true }\n    outputs.upToDateWhen { false }\n}".to_owned(),
        _ => format!(
            "pitest {{\n    pitestVersion = {}\n    junit5PluginVersion = {}\n    outputFormats = {}\n}}\n{}",
            quote(kotlin, version),
            quote(kotlin, PITEST_JUNIT5_VERSION),
            if kotlin { "listOf(\"XML\", \"HTML\")" } else { "['XML', 'HTML']" },
            if kotlin { "tasks.named(\"pitest\") { outputs.upToDateWhen { false } }" } else { "tasks.named('pitest') { outputs.upToDateWhen { false } }" }
        ),
    }
}

fn coverage_data(kotlin: bool) -> String {
    if kotlin {
        format!(
            "tasks.register(\"wardCoverageData\") {{\n    dependsOn(\"test\")\n    val exec = tasks.named<org.gradle.api.tasks.testing.Test>(\"test\").get()\n        .extensions.getByType(org.gradle.testing.jacoco.plugins.JacocoTaskExtension::class.java)\n        .destinationFile\n    doLast {{\n        check(exec != null && exec.exists()) {{ \"{NO_EXECUTION_DATA}\" }}\n    }}\n}}\ntasks.named(\"jacocoTestReport\") {{ dependsOn(\"wardCoverageData\") }}"
        )
    } else {
        format!(
            "tasks.register('wardCoverageData') {{\n    dependsOn 'test'\n    def exec = tasks.named('test').get().extensions.getByType(org.gradle.testing.jacoco.plugins.JacocoTaskExtension).destinationFile\n    doLast {{\n        if (!exec.exists()) {{\n            throw new org.gradle.api.GradleException('{NO_EXECUTION_DATA}')\n        }}\n    }}\n}}\ntasks.named('jacocoTestReport') {{ dependsOn 'wardCoverageData' }}"
        )
    }
}

/// `script` with the declarations in its `plugins` block, or in a new block after any leading
/// `buildscript` or `pluginManagement` block.
pub fn add_plugins(script: &str, declarations: &[String]) -> String {
    if declarations.is_empty() {
        return script.to_owned();
    }
    let lines: String = std::iter::once(PLUGINS_MARKER).chain(declarations.iter().map(String::as_str)).map(|line| format!("\n    {line}")).collect();
    if let Some(found) = Regex::new(r"(?m)^plugins\s*\{").ok().and_then(|pattern| pattern.find(script)) {
        return format!("{}{lines}{}", &script[..found.end()], &script[found.end()..]);
    }
    let position = after_leading_blocks(script);
    let block = format!("plugins {{{lines}\n}}\n");
    if position == 0 { format!("{block}\n{script}") } else { format!("{}\n{block}{}", &script[..position], &script[position..]) }
}

fn after_leading_blocks(script: &str) -> usize {
    let Ok(pattern) = Regex::new(r"(?m)^(?:buildscript|pluginManagement)\s*\{") else { return 0 };
    let mut position = 0;
    while let Some(found) = pattern.find_at(script, position) {
        let Some(end) = closing_brace(script, found.end() - 1) else { return position };
        position = script[end..].find('\n').map_or(script.len(), |newline| end + newline + 1);
    }
    position
}

fn closing_brace(script: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (index, c) in script.char_indices().skip_while(|(index, _)| *index < open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coverage_task_reads_the_build_model_before_it_runs() {
        // Gradle's configuration cache, on in every new build, forbids the model in a task action.
        for kotlin in [true, false] {
            let task = super::block(kotlin, "jacoco-coverage-data", "");
            let (configured, action) = task.split_once("doLast").expect("action");
            assert!(configured.contains("destinationFile") && !action.split("tasks.named").next().unwrap_or_default().contains("destinationFile"), "{task}");
        }
    }

    #[test]
    fn the_coverage_report_is_written_in_every_run() {
        // The gate reads only the reports of its own run, and Gradle skips an up-to-date report.
        for kotlin in [true, false] {
            assert!(super::block(kotlin, "jacoco-xml-report", "").contains("outputs.upToDateWhen { false }"));
        }
    }

    #[test]
    fn adds_declarations_where_0_12_4_puts_them() {
        let declarations = vec![declaration(false, "jacoco", ""), declaration(false, "info.solidsoft.pitest", "1.19.0")];
        assert_eq!(add_plugins("plugins {\n    id 'java'\n}\n", &declarations), "plugins {\n    // Ward-managed quality gate plugins\n    id 'jacoco'\n    id 'info.solidsoft.pitest' version '1.19.0'\n    id 'java'\n}\n");
        assert_eq!(add_plugins("apply plugin: 'java'\n", &declarations[..1]), "plugins {\n    // Ward-managed quality gate plugins\n    id 'jacoco'\n}\n\napply plugin: 'java'\n");
        assert_eq!(add_plugins("buildscript {\n  repositories { }\n}\napply plugin: 'java'\n", &declarations[..1]), "buildscript {\n  repositories { }\n}\n\nplugins {\n    // Ward-managed quality gate plugins\n    id 'jacoco'\n}\napply plugin: 'java'\n");
        assert_eq!(declaration(true, "info.solidsoft.pitest", "1.19.0"), "id(\"info.solidsoft.pitest\") version \"1.19.0\"");
        assert!(block(true, "pitest-junit5", "1.30.1").contains("outputFormats = listOf(\"XML\", \"HTML\")"));
    }
}
