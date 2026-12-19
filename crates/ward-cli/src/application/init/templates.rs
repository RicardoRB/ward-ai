//! The text init writes: ward.toml, the `.editorconfig` section and `ward-rules.toml`, byte for
//! byte as 0.12.x writes them.

use crate::domain::command_type;
use crate::domain::gate_definitions::{phase, Phase};
use crate::domain::init::{marker, GateOption, Preset, WardArchitecture};
use crate::domain::project::{BuildTool, Language, Project, Toolchain};
use ward_analysis_engine::domain::rule::PresetVersion;
use ward_native_gates::domain::build_policy::BuildRule;

pub const WARD_FORMAT: &str = "ward-format";
pub const EDITORCONFIG: &str = ".editorconfig";
const SECRETS: &str = "secrets";
const LICENSE: &str = "license";
const EVERY_PROFILE: &str = "\"default\", \"pre-commit\", \"pre-push\", \"ci\", \"edit\"";
const STRICT_LICENSES: &str = "[\"Apache-2.0\", \"MIT\", \"BSD-2-Clause\", \"BSD-3-Clause\", \"ISC\", \"EPL-1.0\", \"EPL-2.0\", \"CC0-1.0\"]";
const DENIED_LICENSES: &str = "[\"GPL-*\", \"AGPL-*\"]";

/// The profiles a gate runs in, from its phase.
pub fn profiles(id: &str) -> &'static str {
    match phase(id) {
        Some(Phase::Fast) => EVERY_PROFILE,
        Some(Phase::Diff) => "\"default\", \"pre-commit\"",
        Some(Phase::Local) => "\"pre-push\", \"ci\"",
        _ => "\"ci\"",
    }
}

/// ward.toml for the selected gates.
pub fn configuration(gates: &[GateOption], preset: Option<Preset>, project: &Project, architecture: &WardArchitecture, prompt_hook: bool) -> String {
    let mut content = String::from("version = 2\n");
    for gate in gates {
        append_gate(&mut content, gate, preset, project);
        if gate.id == SECRETS {
            content.push_str("\n[checks.secrets.paths]\nmatch = [\"**\"]\nfull = [\"ward-rules.toml\"]\n");
            if prompt_hook {
                content.push_str("\n[checks.secrets.prompts]\nenabled = true\n");
            }
        }
    }
    append_ward(&mut content, architecture);
    content
}

fn append_gate(content: &mut String, gate: &GateOption, preset: Option<Preset>, project: &Project) {
    let id = gate.id.as_str();
    content.push_str(&format!("\n[checks.{id}]\nenabled = true\nprofiles = [{}]\n", profiles(id)));
    if id == WARD_FORMAT {
        content.push_str("uses = \"ward-format\"\n");
    } else if id == LICENSE {
        let strict = Preset::strict_gates(preset);
        content.push_str(&format!("uses = \"license\"\n{} = {}\n", if strict { "allow" } else { "deny" }, if strict { STRICT_LICENSES } else { DENIED_LICENSES }));
    } else {
        if id == SECRETS || gate.command.is_empty() || command_type::infer(&gate.command) != id {
            content.push_str(&format!("uses = \"{id}\"\n"));
        }
        append_command(content, gate);
        for (key, value) in &gate.settings {
            let numeric = key == "minimum" || key == "minimum-branches";
            content.push_str(&format!("{key} = {}\n", if numeric { value.clone() } else { quoted(value) }));
        }
    }
    // The OpenAPI lint and diff analyze the whole spec, so editing it runs them and other edits skip them.
    let spec = gate.settings.iter().find(|(key, _)| key == "spec").filter(|_| id == "openapi-lint" || id == "openapi-diff");
    if let Some((_, spec)) = spec {
        content.push_str(&format!("\n[checks.{id}.paths]\nmatch = [{}]\n", quoted(spec)));
    }
    if id == WARD_FORMAT {
        let globs = source_globs(&project.languages);
        if !globs.is_empty() {
            let list: Vec<String> = globs.iter().map(|glob| quoted(glob)).collect();
            content.push_str(&format!("\n[checks.{id}.paths]\nmatch = [{}]\nfull = [{}]\n", list.join(", "), quoted(EDITORCONFIG)));
        }
    }
}

fn append_command(content: &mut String, gate: &GateOption) {
    let Some((first, rest)) = gate.command.split_first() else { return };
    if gate.id == SECRETS {
        return;
    }
    let goal: Vec<String> = rest.iter().map(|argument| if argument.chars().any(char::is_whitespace) { format!("'{}'", escape(argument)) } else { escape(argument) }).collect();
    content.push_str(&format!("command = \"{}{}{}\"\n", escape(first), if rest.is_empty() { "" } else { " " }, goal.join(" ")));
}

fn append_ward(content: &mut String, architecture: &WardArchitecture) {
    content.push_str(&format!("\n[checks.ward]\nenabled = true\nprofiles = [{EVERY_PROFILE}]\nuses = \"ward\"\n"));
    if !architecture.from.is_empty() {
        content.push_str(&format!("\n[[checks.ward.layers]]\nfrom = {}\nforbidden = {}\n", names(&architecture.from), names(&architecture.forbidden)));
    }
    if !architecture.cycle_roots.is_empty() {
        content.push_str(&format!("\n[checks.ward.cycles]\nroots = {}\n", names(&architecture.cycle_roots)));
    }
    if !architecture.independence.is_empty() {
        content.push_str(&format!("\n[[checks.ward.independence]]\nmodules = {}\n", names(&architecture.independence)));
    }
}

fn names(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", escape(value))
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn extensions(languages: &[Language]) -> Vec<&'static str> {
    let mut extensions = Vec::new();
    let has = |language: Language| languages.contains(&language);
    if has(Language::Java) {
        extensions.push("java");
    }
    if has(Language::Kotlin) {
        extensions.extend(["kt", "kts"]);
    }
    if has(Language::Python) {
        extensions.push("py");
    }
    if has(Language::Swift) {
        extensions.push("swift");
    }
    if has(Language::TypeScript) || has(Language::JavaScript) {
        extensions.extend(["ts", "tsx", "js", "jsx", "mjs", "cjs"]);
    }
    extensions
}

/// The source globs whose edits re-run the formatter.
pub fn source_globs(languages: &[Language]) -> Vec<String> {
    extensions(languages).iter().map(|extension| format!("**/*.{extension}")).collect()
}

/// The body of the Ward-owned `.editorconfig` section.
pub fn editorconfig(languages: &[Language]) -> String {
    let extensions = extensions(languages);
    let mut body = String::from("root = true\n\n[*]\nmax_line_length = 100\nindent_style = space\ninsert_final_newline = true\nward_max_blank_lines = 1\n");
    let mut group = |members: &[&str], setting: &str| {
        let present: Vec<&str> = extensions.iter().copied().filter(|extension| members.contains(extension)).collect();
        match present.as_slice() {
            [] => {}
            [only] => body.push_str(&format!("\n[*.{only}]\n{setting}\n")),
            many => body.push_str(&format!("\n[*.{{{}}}]\n{setting}\n", many.join(","))),
        }
    };
    group(&["java", "kt", "kts", "swift"], "indent_size = 4");
    group(&["ts", "tsx", "js", "jsx", "mjs", "cjs"], "indent_size = 2");
    if languages.contains(&Language::Java) || languages.contains(&Language::Kotlin) {
        group(&["java", "kt", "kts"], "ward_continuation_indent_size = 8");
    }
    group(&["py"], "indent_size = 4\nward_max_blank_lines = 2");
    body
}

/// `ward-rules.toml`: the preset and the languages of Ward's own rules, those the project has. A
/// .NET or Rust project lists its own language; a project with no detected source falls back to the
/// language of its toolchain. With the build-policy gate, a strict preset includes the build rules.
pub fn ward_rules(preset: Option<Preset>, project: &Project, build_policy: bool) -> String {
    let chosen = preset.unwrap_or(Preset::Standard);
    let has = |language: Language| project.languages.contains(&language);
    let mut ids: Vec<&str> = match project.build_tool.toolchain() {
        Toolchain::Dotnet => vec!["csharp"],
        Toolchain::Rust => vec!["rust"],
        _ => Vec::new(),
    };
    let sources = [(Language::Java, "java"), (Language::Kotlin, "kotlin"), (Language::TypeScript, "typescript"), (Language::JavaScript, "javascript"), (Language::Python, "python"), (Language::Swift, "swift")];
    if ids.is_empty() {
        ids.extend(sources.iter().filter(|(language, _)| has(*language)).map(|(_, id)| *id));
    }
    if ids.is_empty() {
        ids.push(match project.build_tool.toolchain() {
            Toolchain::Python => "python",
            Toolchain::Swift => "swift",
            Toolchain::Node => "typescript",
            _ => "java",
        });
    }
    let languages: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    let hidden_field = if chosen == Preset::Strict && ids.contains(&"java") { "\n[rules.java.hidden-field]\nignore-constructor-parameter = true\nignore-setter = true\n" } else { "" };
    let jvm = ids.contains(&"java") || ids.contains(&"kotlin");
    let include = if build_policy && Preset::strict_gates(Some(chosen)) { build_rules(project.build_tool == BuildTool::Maven && jvm) } else { String::new() };
    format!("{}version = 1\n\n[select]\npreset = \"{}\"\npreset-version = \"{}\"\nlanguages = [{}]\n{include}{hidden_field}", marker(preset), chosen.id(), PresetVersion::current(), languages.join(", "))
}

/// The build rules a strict preset includes; only Maven reports the versions requested before
/// mediation, so only Maven gets the two dependency-inventory rules.
fn build_rules(maven: bool) -> String {
    let rules: Vec<String> = BuildRule::ALL.into_iter().filter(|rule| rule.strict() || (maven && rule.inventory())).map(|rule| format!("\"build.{}\"", rule.rule_name())).collect();
    format!("include = [{}]\n", rules.join(", "))
}

pub const ARCHITECTURE_FILE: &str = "ward-architecture.toml";
pub const ARCHITECTURE_BEGIN: &str = "#:schema https://ricardorb.github.io/ward-ai/schemas/ward-architecture.schema.json";
pub const ARCHITECTURE_END: &str = "# because = \"the domain must not know the framework\"";
const ARCHITECTURE_TESTS: &str = "[\"src/test/**\", \"**/src/test/**\", \"Tests/**\", \"**/Tests/**\"]";
const ARCHITECTURE_EXTERNAL: &str = "# `external` names code outside the project by the package or module it is imported with.\n# Remove the `# ` to use it, with your own names:\n# [[rule]]\n# name = \"domain-is-framework-free\"\n# select = { directories = [\"domain\"] }\n# must-not-depend-on = { external = [\"org.springframework\", \"express\", \"django\"] }\n";

/// The body of the `ward-architecture.toml` init writes once for `style`: one rule the layer table
/// of the style does not state, pointing inward, and an example of the `external` selector.
/// `layers` is the style's boundary, empty for a project without layer tables.
pub fn architecture_file(style: &str, layers: &(Vec<String>, Vec<String>)) -> String {
    let header = format!("# Architecture rules of this project, checked by the ward gate. `ward init` wrote this file\n# once for the {style} style; it is yours now, and init never changes it again. The boundary of\n# the style itself is in [[checks.ward.layers]] of ward.toml.\nversion = 1\n\n");
    let (from, forbidden) = layers;
    if from.is_empty() {
        return format!("{header}{ARCHITECTURE_EXTERNAL}");
    }
    let owned = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
    let (name, select, avoid, because) = match style {
        "hexagonal" => ("domain-is-innermost", owned(&["domain"]), owned(&["application"]), "the application calls the domain, and the domain calls nothing above it"),
        "clean" => ("entities-do-not-know-use-cases", from.clone(), owned(&["usecase", "usecases", "application"]), "use cases call the entities, not the reverse"),
        _ => ("lower-layers-do-not-call-controllers", std::iter::once("service".to_owned()).chain(forbidden.iter().cloned()).collect(), from.clone(), "a controller calls the layers below it, not the reverse"),
    };
    let quoted = |names: &[String]| names.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ");
    format!("{header}[[rule]]\nname = \"{name}\"\nselect = {{ directories = [{}], exclude-paths = {ARCHITECTURE_TESTS} }}\nmust-not-depend-on = {{ directories = [{}] }}\nbecause = \"{because}\"\nallow-empty = true\n\n{ARCHITECTURE_EXTERNAL}", quoted(&select), quoted(&avoid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::Framework;
    use std::path::PathBuf;

    fn python() -> Project {
        Project { languages: vec![Language::Python], ..Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Uv, Framework::None) }
    }

    #[test]
    fn writes_the_files_of_0_12_4() {
        let project = python();
        let gate = GateOption { id: "mypy".into(), command: ["uv", "run", "mypy", "a b"].map(str::to_owned).to_vec(), available: true, availability: String::new(), settings: vec![("minimum".into(), "80".into())] };
        let architecture = WardArchitecture { from: vec!["controller".into()], forbidden: vec!["repository".into()], cycle_roots: vec!["x".into()], independence: Vec::new() };
        let text = configuration(&[gate, GateOption::native(WARD_FORMAT, "")], None, &project, &architecture, false);
        assert!(text.starts_with("version = 2\n\n[checks.mypy]\nenabled = true\nprofiles = [\"pre-push\", \"ci\"]\ncommand = \"uv run mypy 'a b'\"\nminimum = 80\n"), "{text}");
        assert!(text.contains("[checks.ward-format.paths]\nmatch = [\"**/*.py\"]\nfull = [\".editorconfig\"]\n"));
        assert!(text.ends_with("[checks.ward.cycles]\nroots = [\"x\"]\n"));
        assert!(editorconfig(&[Language::Python, Language::Java]).ends_with("[*.java]\nindent_size = 4\n\n[*.java]\nward_continuation_indent_size = 8\n\n[*.py]\nindent_size = 4\nward_max_blank_lines = 2\n"));
        assert_eq!(ward_rules(None, &project, true), format!("# managed-by: ward\nversion = 1\n\n[select]\npreset = \"standard\"\npreset-version = \"{}\"\nlanguages = [\"python\"]\n", PresetVersion::current()));
        assert!(!ward_rules(Some(Preset::Strict), &project, false).contains("hidden-field"));
        let maven = Project { languages: vec![Language::Java], ..Project::new(PathBuf::from("/p"), Language::Java, BuildTool::Maven, Framework::None) };
        assert!(ward_rules(Some(Preset::Strict), &maven, false).ends_with("ignore-setter = true\n"));
        assert!(ward_rules(Some(Preset::Agent), &maven, true).ends_with("\"build.duplicate-dependency-declaration\", \"build.dependency-convergence\", \"build.require-upper-bound\"]\n"));
        assert_eq!(profiles("mutmut"), "\"ci\"");
    }

    #[test]
    fn the_languages_of_ward_rules_are_those_the_project_has() {
        let project = |languages: Vec<Language>, build_tool| Project { languages, ..Project::new(PathBuf::from("/p"), Language::Java, build_tool, Framework::None) };
        let listed = |project: &Project| ward_rules(None, project, false);
        assert!(listed(&project(vec![Language::Java, Language::TypeScript], BuildTool::None)).contains("languages = [\"java\", \"typescript\"]\n"));
        assert!(listed(&project(vec![Language::Java, Language::Kotlin], BuildTool::Maven)).contains("languages = [\"java\", \"kotlin\"]\n"));
        assert!(listed(&project(vec![Language::Swift], BuildTool::SwiftPm)).contains("languages = [\"swift\"]\n"));
        assert!(listed(&project(Vec::new(), BuildTool::Maven)).contains("languages = [\"java\"]\n"));
        assert!(listed(&project(Vec::new(), BuildTool::Uv)).contains("languages = [\"python\"]\n"));
    }
}
