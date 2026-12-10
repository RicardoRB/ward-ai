//! `ward detect`: names the project that contains the directory.

use super::check_command::{Environment, Services};
use super::emit;
use crate::domain::paths;
use crate::domain::project::Language;
use std::io::Write;
use std::path::Path;

const OK: i32 = 0;
const FAILED: i32 = 1;
/// The width of the label column of the 0.12.x report.
const LABEL_WIDTH: usize = 14;

pub fn run(directory: Option<&Path>, env: &Environment, services: &Services, out: &mut dyn Write) -> i32 {
    let start = paths::normalize(&env.directory.join(directory.unwrap_or_else(|| Path::new("."))));
    let Some(project) = services.check.find_project(&start) else {
        emit(out, "No supported project detected.\n");
        return FAILED;
    };
    let mut text = String::from("Project detected\n\n");
    text.push_str(&format!("Language:     {}\n", project.language.display_name()));
    if project.languages != [project.language] {
        let names: Vec<&str> = project.languages.iter().map(|language| language.display_name()).collect();
        text.push_str(&format!("Languages:    {}\n", names.join(", ")));
    }
    text.push_str(&format!("Build tool:   {}\n", project.build_tool.display_name()));
    text.push_str(&format!("Framework:    {}\n", project.framework.display_name()));
    if let Some(name) = project.task_runner.display_name() {
        text.push_str(&format!("Task runner:  {name}\n"));
    }
    if let Some(label) = version_label(project.language) {
        text.push_str(&format!("{:<LABEL_WIDTH$}{}\n", format!("{label}:"), project.language_version));
    }
    text.push_str(&format!("Project root: {}\n", project.root.display()));
    emit(out, &text);
    OK
}

fn version_label(language: Language) -> Option<&'static str> {
    match language {
        Language::TypeScript | Language::JavaScript => Some("Node"),
        Language::Python => Some("Python"),
        Language::Swift => Some("Swift"),
        _ => None,
    }
}
