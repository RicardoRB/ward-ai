//! `ward sbom` and `ward licenses`: write a document generated from the dependency inventory.

use super::args::DocumentArgs;
use super::check_command::{Environment, Services};
use super::emit;
use crate::application::documents::Document;
use crate::domain::paths;
use crate::domain::project::Project;
use std::io::Write;

const OK: i32 = 0;
const ERROR: i32 = 2;
const SCOPES: [&str; 4] = ["runtime", "provided", "test", "development"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sbom,
    Licenses,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Sbom => "sbom",
            Kind::Licenses => "licenses",
        }
    }
}

pub fn run(kind: Kind, args: &DocumentArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match generate(kind, args, env, services) {
        Ok(document) => write(kind, args, &document, services, out, err),
        Err(message) => {
            emit(err, &format!("ward {}: {message}\n", kind.name()));
            ERROR
        }
    }
}

fn generate(kind: Kind, args: &DocumentArgs, env: &Environment, services: &Services) -> Result<Document, String> {
    let scopes = scopes(&args.scopes)?;
    let start = paths::normalize(&env.directory.join(args.directory.as_deref().unwrap_or_else(|| std::path::Path::new("."))));
    let project: Project = services.check.find_project(&start).ok_or_else(|| format!("No supported project detected in {}", start.display()))?;
    match kind {
        Kind::Sbom => services.documents.sbom(&project, &scopes, args.name.as_deref()),
        Kind::Licenses => services.documents.notice(&project, &scopes),
    }
}

/// The lower-case scope names, each one an inventory scope; the first repeat is dropped.
fn scopes(given: &[String]) -> Result<Vec<String>, String> {
    let mut chosen: Vec<String> = Vec::new();
    for scope in given {
        let name = scope.trim().to_lowercase();
        if !SCOPES.contains(&name.as_str()) {
            return Err(format!("--scopes must name scopes from [{}], not '{scope}'", SCOPES.join(", ")));
        }
        if !chosen.contains(&name) {
            chosen.push(name);
        }
    }
    Ok(chosen)
}

fn write(kind: Kind, args: &DocumentArgs, document: &Document, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    document.warnings.iter().for_each(|warning| emit(err, &format!("{warning}\n")));
    let Some(target) = &args.output else {
        emit(out, &document.content);
        return OK;
    };
    match services.sink.persist(target, &document.content) {
        Ok(()) => OK,
        Err(_) => {
            emit(err, &format!("ward {}: Cannot write {}.\n", kind.name(), target.display()));
            ERROR
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn scopes_are_lower_cased_deduplicated_and_checked() {
        assert_eq!(scopes(&given(&[" Runtime ", "test", "runtime"])), Ok(given(&["runtime", "test"])));
        assert_eq!(scopes(&[]), Ok(Vec::new()));
        assert_eq!(scopes(&given(&["bogus"])), Err("--scopes must name scopes from [runtime, provided, test, development], not 'bogus'".to_owned()));
    }
}
