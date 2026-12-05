//! A POM with its parent chain: the properties and managed plugin versions it inherits.

use crate::domain::build_policy::BuildFileError;
use crate::infrastructure::build_policy::paths::normalize;
use crate::infrastructure::xml::{self, Element};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 16;

pub struct PomChain {
    pom: Element,
    properties: HashMap<String, String>,
    managed_plugins: HashMap<String, String>,
    declared_plugins: HashSet<String>,
    external: bool,
}

pub fn at<'a>(element: &'a Element, path: &[&str]) -> Option<&'a Element> {
    path.iter().try_fold(element, |node, step| node.child(step))
}

/// The children of the element at the path; none when it is absent.
pub fn list<'a>(element: &'a Element, path: &[&str]) -> &'a [Element] {
    at(element, path).map_or(&[], |node| node.children.as_slice())
}

pub fn parse(path: &Path, shown: &str) -> Result<Element, BuildFileError> {
    let text = std::fs::read_to_string(path).map_err(|_| BuildFileError::new(shown, "the file is not well-formed XML"))?;
    xml::parse(&text).map_err(|reason| BuildFileError::new(shown, &format!("the file is not well-formed XML ({reason})")))
}

fn shown(base: &Path, current: &Path) -> String {
    current.strip_prefix(base).unwrap_or(current).to_string_lossy().replace('\\', "/")
}

fn parent_pom(base: &Path, current: &Path, node: &Element) -> Option<PathBuf> {
    let parent = node.child("parent")?;
    let path = if parent.child("relativePath").is_none() { "../pom.xml" } else { parent.child_text("relativePath") };
    let next = normalize(&current.parent().unwrap_or(base).join(path));
    let pom = if next.is_dir() { next.join("pom.xml") } else { next };
    (pom.is_file() && pom.starts_with(base)).then_some(pom)
}

impl PomChain {
    pub fn load(root: &Path, pom: &Path) -> Result<PomChain, BuildFileError> {
        let base = normalize(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
        let mut current = normalize(&std::path::absolute(pom).unwrap_or_else(|_| pom.to_path_buf()));
        let mut chain: Vec<Element> = Vec::new();
        let mut outside = false;
        for _ in 0..MAX_DEPTH {
            let node = parse(&current, &shown(&base, &current))?;
            let parent = parent_pom(&base, &current, &node);
            outside = node.child("parent").is_some() && parent.is_none();
            chain.push(node);
            match parent {
                Some(next) => current = next,
                None => break,
            }
        }
        let mut result = PomChain {
            pom: chain[0].clone(),
            properties: HashMap::new(),
            managed_plugins: HashMap::new(),
            declared_plugins: HashSet::new(),
            external: outside,
        };
        for node in chain.iter().rev() {
            result.absorb(node);
        }
        Ok(result)
    }

    fn absorb(&mut self, node: &Element) {
        for property in list(node, &["properties"]) {
            self.properties.insert(property.name.clone(), property.text.trim().to_owned());
        }
        for plugin in list(node, &["build", "pluginManagement", "plugins"]) {
            let version = plugin.child_text("version");
            if !version.is_empty() {
                let resolved = self.resolve(version);
                self.managed_plugins.insert(plugin.child_text("artifactId").to_owned(), resolved);
            }
            self.declared_plugins.insert(plugin.child_text("artifactId").to_owned());
        }
        for plugin in list(node, &["build", "plugins"]) {
            self.declared_plugins.insert(plugin.child_text("artifactId").to_owned());
        }
    }

    pub fn pom(&self) -> &Element {
        &self.pom
    }

    pub fn external_parent(&self) -> bool {
        self.external
    }

    pub fn managed(&self, artifact: &str) -> Option<&String> {
        self.managed_plugins.get(artifact)
    }

    pub fn declares(&self, artifact: &str) -> bool {
        self.declared_plugins.contains(artifact)
    }

    /// Replaces `${name}` with the property, repeatedly, leaving what is not a property.
    pub fn resolve(&self, text: &str) -> String {
        let Ok(property) = Regex::new(r"\$\{([^}]+)\}") else { return text.trim().to_owned() };
        let mut result = text.trim().to_owned();
        for _ in 0..MAX_DEPTH {
            if !result.contains("${") {
                break;
            }
            let next = property.replace_all(&result, |found: &regex::Captures<'_>| self.properties.get(&found[1]).cloned().unwrap_or_else(|| found[0].to_owned())).into_owned();
            if next == result {
                break;
            }
            result = next;
        }
        result
    }

    pub fn packaging(&self) -> &str {
        let packaging = self.pom.child_text("packaging");
        if packaging.is_empty() { "jar" } else { packaging }
    }
}
