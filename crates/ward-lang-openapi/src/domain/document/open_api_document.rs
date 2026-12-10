//! A loaded OpenAPI 3.0 or 3.1 document: the root of the entry file, every file its `$ref`s reach,
//! and the resolved target of each reference.
use super::{DocNode, OpenApiParts};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The key of a reference object.
pub const REF: &str = "$ref";

/// Which nodes a walk and a read see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// A reference object is a node; nothing is followed.
    Raw,
    /// A reference reads as its target; each node is visited once, so cycles end.
    Resolved,
}

/// Two views read the same nodes: the raw view, where a `$ref` object is a node of its own, and the
/// resolved view, where a reference reads as its target, which keeps its own file and position.
#[derive(Debug)]
pub struct OpenApiDocument {
    root: DocNode,
    version: String,
    files: BTreeMap<String, DocNode>,
    targets: HashMap<DocNode, DocNode>,
}

impl OpenApiDocument {
    pub(super) fn new(
        root: DocNode,
        version: String,
        files: BTreeMap<String, DocNode>,
        targets: HashMap<DocNode, DocNode>,
    ) -> Self {
        Self {
            root,
            version,
            files,
            targets,
        }
    }

    /// The root of the entry file.
    #[must_use]
    pub fn root(&self) -> &DocNode {
        &self.root
    }

    /// The project-relative path of the entry file.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.root.file
    }

    /// The `openapi` version text, such as `3.0.3`.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Whether the document is OpenAPI 3.1 or later, so a schema is a JSON Schema 2020-12.
    #[must_use]
    pub fn is_version31(&self) -> bool {
        !self.version.starts_with("3.0")
    }

    /// The root of every loaded file by project-relative path, entry file included.
    #[must_use]
    pub fn files(&self) -> &BTreeMap<String, DocNode> {
        &self.files
    }

    /// The standard places of the document.
    #[must_use]
    pub fn parts(&self) -> OpenApiParts<'_> {
        OpenApiParts::new(self)
    }

    /// The node a `$ref` object points at directly.
    #[must_use]
    pub fn target(&self, node: &DocNode) -> Option<&DocNode> {
        self.targets.get(node)
    }

    /// What a node reads as in the resolved view: the node itself, or the end of its chain.
    #[must_use]
    pub fn resolve<'a>(&'a self, node: &'a DocNode) -> &'a DocNode {
        let mut current = node;
        let mut seen = HashSet::new();
        while let Some(next) = self.targets.get(current) {
            if !seen.insert(current) {
                break;
            }
            current = next;
        }
        current
    }

    /// `node` as the given view reads it.
    #[must_use]
    pub fn resolve_view<'a>(&'a self, node: &'a DocNode, view: View) -> &'a DocNode {
        if view == View::Resolved {
            self.resolve(node)
        } else {
            node
        }
    }

    /// The child of `node` at `key` as the given view reads it.
    #[must_use]
    pub fn get<'a>(&'a self, node: &'a DocNode, key: &str, view: View) -> Option<&'a DocNode> {
        self.resolve_view(node, view)
            .get(key)
            .map(|child| self.resolve_view(child, view))
    }

    /// Every node of the document, each once, in depth-first file order. The raw view walks the
    /// entry file; the resolved view follows each reference to its target, which may be in another
    /// file, and never visits a node twice, so a cyclic schema is finite.
    #[must_use]
    pub fn walk(&self, view: View) -> Vec<&DocNode> {
        let mut visited = Vec::new();
        let mut seen = HashSet::new();
        let mut stack = vec![&self.root];
        while let Some(popped) = stack.pop() {
            let node = self.resolve_view(popped, view);
            if seen.insert(node) {
                visited.push(node);
                stack.extend(node.children().into_iter().rev());
            }
        }
        visited
    }
}
