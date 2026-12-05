//! The Maven project whose `pom.xml` is in a directory.
//! shortcut: the POM is read as text with its comments removed, not as XML; a POM that is not
//! well formed still yields its group ids and modules, where 0.12.x reads none. Upgrade with an XML
//! reader if such a POM shows up.

use super::jvm;
use crate::domain::paths;
use crate::domain::project::{BuildTool, Framework, Project};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const POM: &str = "pom.xml";

fn comments() -> &'static Regex {
    static COMMENTS: OnceLock<Regex> = OnceLock::new();
    COMMENTS.get_or_init(|| Regex::new(r"(?s)<!--.*?-->").expect("comment pattern"))
}

/// The POM text without comments; none when it is missing, unreadable or declares a DOCTYPE, which
/// 0.12.x refuses to parse.
fn pom_text(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join(POM)).ok()?;
    let text = comments().replace_all(&text, "").into_owned();
    (!text.contains("<!DOCTYPE")).then_some(text)
}

pub fn project_at(dir: &Path) -> Project {
    let languages = jvm::source_languages(dir);
    let group_ids: Vec<String> = pom_text(dir).map(|text| tag_values(&text, "groupId")).unwrap_or_default();
    Project {
        framework: jvm::framework_of_group_ids(&group_ids),
        wrapper: dir.join("mvnw").is_file(),
        languages: languages.clone(),
        ..Project::new(dir.to_path_buf(), jvm::primary(&languages), BuildTool::Maven, Framework::None)
    }
}

/// The module directories the POM in `dir` lists in a `<modules>` element, profiles included.
pub fn modules(dir: &Path) -> Vec<PathBuf> {
    let Some(text) = pom_text(dir) else {
        return Vec::new();
    };
    let blocks = Regex::new(r"(?s)<modules>(.*?)</modules>").expect("modules pattern");
    blocks
        .captures_iter(&text)
        .flat_map(|block| tag_values(&block[1], "module"))
        .map(|module| {
            let directory = module.strip_suffix("/pom.xml").unwrap_or(&module);
            paths::normalize(&dir.join(directory))
        })
        .collect()
}

fn tag_values(text: &str, tag: &str) -> Vec<String> {
    let pattern = Regex::new(&format!(r"(?s)<{tag}>(.*?)</{tag}>")).expect("tag pattern");
    pattern.captures_iter(text).map(|found| found[1].trim().to_owned()).collect()
}
