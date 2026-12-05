//! `yarn.lock` of Yarn 1: stanzas of descriptors with `version`, `resolved` and requirements.

use super::lock::{npm_id, registry_tarball, Collector, NodeLock};
use super::yaml::unquote;
use crate::domain::dependency::PackageId;
use std::collections::{BTreeSet, HashMap};

pub const HEADER: &str = "# yarn lockfile v1";
const STANZA_INDENT: usize = 2;
const ENTRY_INDENT: usize = 4;
const EDGE_SECTIONS: [&str; 2] = ["dependencies", "optionalDependencies"];

#[derive(Default)]
struct Stanza {
    descriptors: Vec<String>,
    version: String,
    resolved: String,
    requires: Vec<(String, String)>,
}

impl Stanza {
    fn id(&self) -> PackageId {
        npm_id(name_of(&self.descriptors[0]), &self.version)
    }
}

/// The package name of a descriptor such as `@scope/name@^1.0`.
pub fn name_of(descriptor: &str) -> &str {
    let at = descriptor[1..].find('@').map_or(descriptor.len(), |index| index + 1);
    &descriptor[..at]
}

pub fn read(text: &str) -> Result<NodeLock, String> {
    let stanzas = stanzas(text)?;
    let mut by_descriptor: HashMap<String, usize> = HashMap::new();
    for (index, stanza) in stanzas.iter().enumerate() {
        for descriptor in &stanza.descriptors {
            by_descriptor.insert(descriptor.clone(), index);
        }
    }
    let mut collector = Collector::default();
    for stanza in &stanzas {
        let required: BTreeSet<PackageId> = stanza.requires.iter().filter_map(|(name, range)| by_descriptor.get(&format!("{name}@{range}")).map(|index| stanzas[*index].id())).collect();
        collector.add(stanza.id(), stanza.resolved.is_empty() || registry_tarball(&stanza.resolved), required);
    }
    let ids: HashMap<String, PackageId> = by_descriptor.into_iter().map(|(descriptor, index)| (descriptor, stanzas[index].id())).collect();
    Ok(NodeLock { packages: collector.packages(), directs: Box::new(move |_, name, range| ids.get(&format!("{name}@{range}")).cloned()) })
}

fn stanzas(text: &str) -> Result<Vec<Stanza>, String> {
    let mut stanzas: Vec<Stanza> = Vec::new();
    let mut section = String::new();
    for (index, line) in text.lines().enumerate() {
        if !line.trim().is_empty() && !line.starts_with('#') {
            section = accept(&mut stanzas, &section, line, index + 1)?;
        }
    }
    match stanzas.iter().find(|stanza| stanza.version.is_empty()) {
        Some(stanza) => Err(format!("package {} has no version", stanza.descriptors[0])),
        None => Ok(stanzas),
    }
}

fn accept(stanzas: &mut Vec<Stanza>, section: &str, line: &str, number: usize) -> Result<String, String> {
    let indent = line.len() - line.trim_start().len();
    let content = line.trim();
    if indent == 0 && content.ends_with(':') {
        stanzas.push(Stanza { descriptors: descriptors(&content[..content.len() - 1], number)?, ..Stanza::default() });
        return Ok(String::new());
    }
    let current = stanzas.last_mut().ok_or_else(|| format!("line {number} is outside a package"))?;
    if indent == STANZA_INDENT {
        return entry(current, content, number);
    }
    if indent != ENTRY_INDENT {
        return Err(unknown(number));
    }
    if EDGE_SECTIONS.contains(&section) {
        current.requires.push(pair(content, number)?);
    }
    Ok(section.to_owned())
}

fn unknown(number: usize) -> String {
    format!("line {number} has a shape the reader does not know")
}

fn entry(stanza: &mut Stanza, content: &str, number: usize) -> Result<String, String> {
    if let Some(header) = content.strip_suffix(':') {
        return Ok(unquote(header));
    }
    let (key, value) = pair(content, number)?;
    match key.as_str() {
        "version" => stanza.version = value,
        "resolved" => stanza.resolved = value,
        _ => {}
    }
    Ok(String::new())
}

fn descriptors(header: &str, number: usize) -> Result<Vec<String>, String> {
    header
        .split(',')
        .map(|part| {
            let descriptor = unquote(part.trim());
            if descriptor.get(1..).is_some_and(|rest| rest.contains('@')) { Ok(descriptor) } else { Err(format!("line {number} is not a package descriptor")) }
        })
        .collect()
}

fn pair(content: &str, number: usize) -> Result<(String, String), String> {
    let split = content.find(' ').ok_or_else(|| unknown(number))?;
    Ok((unquote(&content[..split]), unquote(content[split + 1..].trim())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = "# yarn lockfile v1\n\n\n\"@s/x@^1.0.0\", \"@s/x@~1.0\":\n  version \"1.0.2\"\n  resolved \"https://registry.yarnpkg.com/@s/x/-/x-1.0.2.tgz#abc\"\n  dependencies:\n    y \"^2\"\n    gone \"^9\"\n  optionalDependencies:\n    z \"1\"\n\ny@^2:\n  version \"2.1.0\"\n  resolved \"git+https://github.com/o/y.git#c\"\n\nz@1:\n  version \"1.0.0\"\n";

    #[test]
    fn stanzas_requirements_and_release_flags_are_read() {
        let lock = read(LOCK).unwrap();
        let x = npm_id("@s/x", "1.0.2");
        assert_eq!(lock.packages[&x].requires, BTreeSet::from([npm_id("y", "2.1.0"), npm_id("z", "1.0.0")]));
        assert!(lock.packages[&x].released && !lock.packages[&npm_id("y", "2.1.0")].released && lock.packages[&npm_id("z", "1.0.0")].released);
        assert_eq!((lock.directs)("", "@s/x", "~1.0"), Some(x));
        assert_eq!((lock.directs)("", "q", "1"), None);
    }

    #[test]
    fn names_come_from_the_first_at_after_the_first_character() {
        assert_eq!(name_of("@s/x@^1"), "@s/x");
        assert_eq!(name_of("a@1"), "a");
    }

    #[test]
    fn a_broken_lockfile_names_the_line() {
        assert_eq!(read("  version \"1\"\n").err().unwrap(), "line 1 is outside a package");
        assert_eq!(read("a:\n").err().unwrap(), "line 1 is not a package descriptor");
        assert_eq!(read("a@1:\n      deep \"x\"\n").err().unwrap(), "line 2 has a shape the reader does not know");
        assert_eq!(read("a@1:\n  version\n").err().unwrap(), "line 2 has a shape the reader does not know");
        assert_eq!(read("a@1:\n  resolved \"x\"\n").err().unwrap(), "package a@1 has no version");
        assert_eq!(read("a@1:\n  version \"1\"\n  dependencies:\n    nospace\n").err().unwrap(), "line 4 has a shape the reader does not know");
    }
}
