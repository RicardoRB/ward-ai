//! Reads `pom.xml`: plugins, dependencies, the default lifecycle plugins and the wrapper version.

mod chain;

use super::{paths, wrapper};
use crate::domain::build_policy::maven_lifecycle::for_packaging;
use crate::domain::build_policy::{BuildEcosystem, BuildFileError, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag};
use crate::infrastructure::xml::Element;
use chain::{list, PomChain};
use std::path::Path;

const POM: &str = "pom.xml";
const PLUGIN_GROUP: &str = "org.apache.maven.plugins";
const DEPENDENCIES: &str = "dependencies";
const PLUGINS: &str = "plugins";

pub struct MavenBuildReader;

impl BuildModelReader for MavenBuildReader {
    fn modules(&self, root: &Path, dir: &str) -> Result<Vec<String>, BuildFileError> {
        let file = paths::file(root, dir, POM);
        if !file.is_file() {
            return Ok(Vec::new());
        }
        let pom = chain::parse(&file, &paths::relative(dir, POM))?;
        let mut listed: Vec<&Element> = list(&pom, &["modules"]).iter().collect();
        for profile in list(&pom, &["profiles"]) {
            listed.extend(list(profile, &["modules"]));
        }
        Ok(listed
            .into_iter()
            .map(|module| {
                let name = module.text.trim();
                let directory = name.strip_suffix(&format!("/{POM}")).unwrap_or(name);
                paths::member(dir, directory)
            })
            .collect())
    }

    fn read(&self, root: &Path, dir: &str) -> Result<BuildModel, BuildFileError> {
        let mut model = BuildModel::default();
        if paths::file(root, dir, POM).is_file() {
            let shown = paths::relative(dir, POM);
            log::debug!("event=build-policy-read-pom file={shown}");
            let collector = Collector { chain: PomChain::load(root, &paths::file(root, dir, POM))?, file: shown };
            collector.collect(&mut model.declarations);
        }
        let properties = paths::relative(dir, ".mvn/wrapper/maven-wrapper.properties");
        model.tools.extend(wrapper::read(&root.join(&properties), &properties, "maven", "apache-maven-")?);
        Ok(model)
    }
}

struct Collector {
    chain: PomChain,
    file: String,
}

impl Collector {
    fn collect(&self, out: &mut Vec<Declaration>) {
        self.plugins(out);
        self.lifecycle(out);
        self.dependencies(out);
    }

    fn plugins(&self, out: &mut Vec<Declaration>) {
        let pom = self.chain.pom();
        self.plugin_list("build plugins", list(pom, &["build", PLUGINS]), true, out);
        self.plugin_list("pluginManagement", list(pom, &["build", "pluginManagement", PLUGINS]), false, out);
        self.plugin_list("reporting plugins", list(pom, &["reporting", PLUGINS]), true, out);
        for profile in list(pom, &["profiles"]) {
            let id = format!("profile {} ", profile.child_text("id"));
            self.plugin_list(&format!("{id}plugins"), list(profile, &["build", PLUGINS]), true, out);
            self.plugin_list(&format!("{id}pluginManagement"), list(profile, &["build", "pluginManagement", PLUGINS]), false, out);
        }
        self.plugin_list("extensions", list(pom, &["build", "extensions"]), false, out);
    }

    fn plugin_list(&self, section: &str, nodes: &[Element], inherit: bool, out: &mut Vec<Declaration>) {
        out.extend(nodes.iter().map(|node| self.plugin(section, node, inherit)));
    }

    fn plugin(&self, section: &str, node: &Element, inherit: bool) -> Declaration {
        let artifact = node.child_text("artifactId");
        let group = if node.child_text("groupId").is_empty() { PLUGIN_GROUP } else { node.child_text("groupId") };
        let written = node.child_text("version");
        let mut version = (!written.is_empty()).then(|| self.chain.resolve(written));
        if version.is_none() && inherit {
            version = self.chain.managed(artifact).cloned();
        }
        self.plugin_declaration(section, &format!("{group}:{artifact}"), version, node.line)
    }

    fn plugin_declaration(&self, section: &str, name: &str, version: Option<String>, line: usize) -> Declaration {
        let flag = if version.is_none() && self.chain.external_parent() { Flag::ExternalParent } else { Flag::None };
        Declaration {
            ecosystem: BuildEcosystem::Maven,
            kind: DeclarationKind::Plugin,
            name: name.to_owned(),
            version,
            section: section.to_owned(),
            identity: String::new(),
            file: self.file.clone(),
            line,
            flag,
        }
    }

    fn lifecycle(&self, out: &mut Vec<Declaration>) {
        let pom = self.chain.pom();
        let line = pom.child("packaging").map_or(pom.line, |packaging| packaging.line);
        for plugin in for_packaging(self.chain.packaging()) {
            if !self.chain.declares(plugin.artifact) {
                out.push(self.plugin_declaration("default lifecycle", &format!("{PLUGIN_GROUP}:{}", plugin.artifact), None, line));
            }
        }
    }

    fn dependencies(&self, out: &mut Vec<Declaration>) {
        let pom = self.chain.pom();
        self.dependency_list(DEPENDENCIES, list(pom, &[DEPENDENCIES]), out);
        self.dependency_list("dependencyManagement", list(pom, &["dependencyManagement", DEPENDENCIES]), out);
        for profile in list(pom, &["profiles"]) {
            let id = format!("profile {} ", profile.child_text("id"));
            self.dependency_list(&format!("{id}{DEPENDENCIES}"), list(profile, &[DEPENDENCIES]), out);
            self.dependency_list(&format!("{id}dependencyManagement"), list(profile, &["dependencyManagement", DEPENDENCIES]), out);
        }
    }

    fn dependency_list(&self, section: &str, nodes: &[Element], out: &mut Vec<Declaration>) {
        for node in nodes {
            let name = format!("{}:{}", node.child_text("groupId"), node.child_text("artifactId"));
            let kind = if node.child_text("type").is_empty() { "jar" } else { node.child_text("type") };
            let version = node.child("version");
            out.push(Declaration {
                ecosystem: BuildEcosystem::Maven,
                kind: DeclarationKind::Dependency,
                identity: format!("{name}:{kind}:{}", node.child_text("classifier")),
                name,
                version: version.map(|found| self.chain.resolve(&found.text)),
                section: section.to_owned(),
                file: self.file.clone(),
                line: version.map_or(node.line, |found| found.line),
                flag: Flag::None,
            });
        }
    }
}
