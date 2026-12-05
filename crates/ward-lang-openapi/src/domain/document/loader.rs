//! Loads an [`OpenApiDocument`]: parses the entry file and every file its `$ref`s name, resolves
//! each reference, and returns the document or the errors that make it unusable. A reference that
//! cannot be read is an error, never a pass: an unreadable file, a path outside the project root,
//! an `http(s)` URL (never fetched), a missing pointer, a syntax error.
use super::doc_node::build;
use super::reference;
use super::{DocNode, Kind, OpenApiDocument, REF};
use crate::domain::yaml::{self, YamlDiagnostic};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A reason a document could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    /// The project-relative path of the file with the problem.
    pub file: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column.
    pub column: usize,
    /// What is wrong.
    pub message: String,
}

impl LoadError {
    fn at(from: Option<&DocNode>, fallback: &str, message: impl Into<String>) -> Self {
        match from {
            None => Self {
                file: fallback.to_owned(),
                line: 1,
                column: 1,
                message: message.into(),
            },
            Some(node) => Self {
                file: node.file.clone(),
                line: node.span.start_line(),
                column: node.span.start_column(),
                message: message.into(),
            },
        }
    }

    /// The error as `file:line:column: message`.
    #[must_use]
    pub fn describe(&self) -> String {
        format!("{}:{}:{}: {}", self.file, self.line, self.column, self.message)
    }
}

/// The outcome of loading a document: the document, or the errors that made it unusable.
#[derive(Debug)]
pub struct LoadResult {
    /// The loaded document; none when there are errors.
    pub document: Option<OpenApiDocument>,
    /// The problems found, in the order they were met.
    pub errors: Vec<LoadError>,
}

impl LoadResult {
    /// Whether the document loaded.
    #[must_use]
    pub fn loaded(&self) -> bool {
        self.document.is_some()
    }
}

enum Parsed {
    Root(DocNode),
    Problem(YamlDiagnostic),
}

/// Loads the document whose entry file is `entry`, reading files through `reader`: the text of a
/// project-relative path, or none when it cannot be read.
pub fn load(entry: &str, reader: &dyn Fn(&str) -> Option<String>) -> LoadResult {
    Loader::new(&|path| {
        reader(path).map(|text| {
            let result = yaml::parse(&text);
            match result.diagnostics.into_iter().next() {
                None => Parsed::Root(build(path, &result.tree)),
                Some(problem) => Parsed::Problem(problem),
            }
        })
    })
    .load(entry)
}

/// Loads the document whose entry file is `entry` from syntax trees the YAML parser already built;
/// a file that is not among them cannot be read.
pub fn from_trees(entry: &str, trees: &BTreeMap<String, SyntaxNode>) -> LoadResult {
    Loader::new(&|path| trees.get(path).map(|tree| Parsed::Root(build(path, tree)))).load(entry)
}

struct Loader<'a> {
    source: &'a dyn Fn(&str) -> Option<Parsed>,
    files: BTreeMap<String, DocNode>,
    order: Vec<String>,
    targets: HashMap<DocNode, DocNode>,
    errors: Vec<LoadError>,
    failed: HashSet<String>,
}

impl<'a> Loader<'a> {
    fn new(source: &'a dyn Fn(&str) -> Option<Parsed>) -> Self {
        Self {
            source,
            files: BTreeMap::new(),
            order: Vec::new(),
            targets: HashMap::new(),
            errors: Vec::new(),
            failed: HashSet::new(),
        }
    }

    fn load(mut self, entry: &str) -> LoadResult {
        let Some(root) = self.file(entry, None) else {
            return LoadResult {
                document: None,
                errors: self.errors,
            };
        };
        let version = self.version(&root);
        if version.is_some() {
            self.resolve_all();
            self.reject_reference_cycles();
        }
        match version {
            Some(version) if self.errors.is_empty() => LoadResult {
                document: Some(OpenApiDocument::new(root, version, self.files, self.targets)),
                errors: self.errors,
            },
            _ => LoadResult {
                document: None,
                errors: self.errors,
            },
        }
    }

    /// Reads a file once; a problem becomes an error at the reference that named it, if any.
    fn file(&mut self, path: &str, from: Option<&DocNode>) -> Option<DocNode> {
        if let Some(root) = self.files.get(path) {
            return Some(root.clone());
        }
        if self.failed.contains(path) {
            return None;
        }
        let Some(parsed) = (self.source)(path) else {
            self.failed.insert(path.to_owned());
            self.errors.push(LoadError::at(
                from,
                path,
                format!("the file cannot be read: {path}"),
            ));
            return None;
        };
        match parsed {
            Parsed::Problem(problem) => {
                self.failed.insert(path.to_owned());
                self.errors.push(LoadError {
                    file: path.to_owned(),
                    line: problem.line,
                    column: problem.column,
                    message: problem.message,
                });
                None
            }
            Parsed::Root(root) => {
                self.files.insert(path.to_owned(), root.clone());
                self.order.push(path.to_owned());
                Some(root)
            }
        }
    }

    fn version(&mut self, root: &DocNode) -> Option<String> {
        let file = root.file.clone();
        let member = |key: &str| {
            if root.kind == Kind::Object {
                root.get(key).cloned()
            } else {
                None
            }
        };
        if let Some(swagger) = member("swagger") {
            self.errors.push(LoadError::at(
                Some(&swagger),
                &file,
                format!(
                    "Swagger {} is not supported; use OpenAPI 3.0 or 3.1",
                    swagger.text
                ),
            ));
            return None;
        }
        let Some(openapi) = member("openapi") else {
            self.errors.push(LoadError {
                file,
                line: 1,
                column: 1,
                message: "the file is not an OpenAPI document: it has no 'openapi' key".to_owned(),
            });
            return None;
        };
        let version = openapi.text.clone();
        if !reference::supported_version(&version) {
            self.errors.push(LoadError::at(
                Some(&openapi),
                &file,
                format!("OpenAPI {version} is not supported; use 3.0 or 3.1"),
            ));
            return None;
        }
        Some(version)
    }

    /// Resolves the references of every loaded file, and of the files they load, to any depth.
    fn resolve_all(&mut self) {
        let mut pending: VecDeque<String> = self.files.keys().cloned().collect();
        let mut scanned = HashSet::new();
        while let Some(path) = pending.pop_front() {
            if scanned.insert(path.clone()) {
                let root = self.files[&path].clone();
                for reference in reference::references_in(&root) {
                    self.resolve(&reference);
                }
                pending.extend(
                    self.files
                        .keys()
                        .filter(|name| !scanned.contains(*name))
                        .cloned(),
                );
            }
        }
    }

    fn resolve(&mut self, node: &DocNode) {
        let (Some(value), Some(target)) = (node.get(REF).cloned(), node.reference()) else {
            return;
        };
        let target = target.to_owned();
        if let Some(problem) = reference::problem(&target) {
            self.errors.push(LoadError::at(Some(&value), &node.file, problem));
            return;
        }
        let (file_part, fragment) = target
            .split_once('#')
            .map_or((target.as_str(), ""), |(file, fragment)| (file, fragment));
        let Some(path) = reference::path(&node.file, &reference::decode(file_part)) else {
            self.errors.push(LoadError::at(
                Some(&value),
                &node.file,
                format!("the reference '{target}' leaves the project"),
            ));
            return;
        };
        if let Some(root) = self.file(&path, Some(&value)) {
            match reference::pointer(&root, &reference::decode(fragment)) {
                Some(found) => {
                    self.targets.insert(node.clone(), found.clone());
                }
                None => self.errors.push(LoadError::at(
                    Some(&value),
                    &node.file,
                    format!("the reference '{target}' points at nothing"),
                )),
            }
        }
    }

    /// A chain of references that never reaches a node can be followed forever.
    fn reject_reference_cycles(&mut self) {
        let starts: Vec<DocNode> = self.targets.keys().cloned().collect();
        for start in starts {
            if self.loops(&start) {
                let value = start.get(REF).cloned();
                self.errors.push(LoadError::at(
                    value.as_ref(),
                    &start.file,
                    "the references form a loop with no target",
                ));
                return;
            }
        }
    }

    fn loops(&self, start: &DocNode) -> bool {
        let mut seen = HashSet::new();
        let mut current = start;
        while let Some(next) = self.targets.get(current) {
            if !seen.insert(current) {
                break;
            }
            current = next;
        }
        self.targets.contains_key(current)
    }
}
