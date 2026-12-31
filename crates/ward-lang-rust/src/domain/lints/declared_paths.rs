//! What a path written at a place of a file names among the items the file declares: by module and block, not by
//! the text of the last segment.
use crate::domain::trees::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The roots of the paths of the standard library.
const STANDARD: [&str; 3] = ["std", "core", "alloc"];

/// A module or a block of the file: its name, empty for a block.
type Scope = Vec<String>;

/// One `use` of the file: where it is, the path it names and the name it brings, or `*`.
struct Import {
    scope: Scope,
    path: Vec<String>,
    name: String,
}

/// The items of the file of some kinds, by where each is declared.
pub(super) struct Declared<'a> {
    items: Vec<(Scope, String, &'a SyntaxNode)>,
    imports: Vec<Import>,
    places: Vec<(Span, Scope)>,
}

impl<'a> Declared<'a> {
    /// The items of `root` with one of `kinds`, its `use`s, and the scope of every node of the kinds `asked`.
    pub(super) fn of(root: &'a SyntaxNode, kinds: &[&str], asked: &[&str]) -> Self {
        let mut declared = Self { items: Vec::new(), imports: Vec::new(), places: Vec::new() };
        declared.visit(root, &mut Vec::new(), kinds, asked);
        declared
    }

    fn visit(&mut self, node: &'a SyntaxNode, scope: &mut Scope, kinds: &[&str], asked: &[&str]) {
        if asked.contains(&node.kind.as_str()) {
            self.places.push((node.span, scope.clone()));
        }
        if kinds.contains(&node.kind.as_str())
            && let Some(name) = child(node, "identifier").map(text)
        {
            self.items.push((scope.clone(), name, node));
        }
        if node.kind == "useDeclaration" {
            children(node, "useTree").for_each(|tree| imports(tree, scope, &[], &mut self.imports));
        }
        let opened = match node.kind.as_str() {
            "module" => Some(child(node, "identifier").map(text).unwrap_or_default()),
            "blockExpression" => Some(String::new()),
            _ => None,
        };
        let inside = opened.is_some();
        scope.extend(opened);
        node.children.iter().for_each(|c| self.visit(c, scope, kinds, asked));
        if inside {
            scope.pop();
        }
    }

    /// The item that `path`, written at the node with `span`, names; `None` for one the file does not declare or a
    /// path from the root of the crate.
    pub(super) fn resolve(&self, path: &str, span: Span) -> Option<&'a SyntaxNode> {
        let scope = self.places.iter().find(|(at, _)| *at == span).map_or(&[][..], |(_, scope)| scope.as_slice());
        let segments: Vec<String> = path.split("::").map(str::to_owned).collect();
        self.follow(&segments, scope, 0)
    }

    fn follow(&self, path: &[String], scope: &[String], hops: u8) -> Option<&'a SyntaxNode> {
        const MOST_HOPS: u8 = 4;
        let (name, modules) = path.split_last()?;
        if hops > MOST_HOPS {
            return None;
        }
        let Some(first) = modules.first() else { return self.bare(name, scope, hops) };
        let mut at: Scope = scope.to_vec();
        at.truncate(at.iter().rposition(|part| !part.is_empty()).map_or(0, |last| last + 1));
        let rest = match first.as_str() {
            "crate" => return None,
            "self" => &modules[1..],
            _ => modules,
        };
        for module in rest {
            if module == "super" {
                at.pop();
            } else {
                at.push(module.clone());
            }
        }
        self.items.iter().find(|(s, n, _)| *s == at && n == name).map(|(_, _, node)| *node)
    }

    /// A name alone: of this block or the ones around it up to the module, or what a `use` there brings.
    fn bare(&self, name: &str, scope: &[String], hops: u8) -> Option<&'a SyntaxNode> {
        let mut at = scope;
        loop {
            if let Some((_, _, node)) = self.items.iter().find(|(s, n, _)| s == at && n == name) {
                return Some(node);
            }
            for import in self.imports.iter().filter(|import| import.scope == at) {
                if import.name == name {
                    return self.follow(&import.path, at, hops + 1);
                }
                if import.name == "*" {
                    let path: Vec<String> = import.path.iter().cloned().chain([name.to_owned()]).collect();
                    if let Some(found) = self.follow(&path, at, hops + 1) {
                        return Some(found);
                    }
                }
            }
            match at.split_last() {
                Some((block, around)) if block.is_empty() => at = around,
                _ => return None,
            }
        }
    }

    /// Every declared item of the name `name`.
    pub(super) fn named<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'a SyntaxNode> + 's {
        self.items.iter().filter(move |(_, n, _)| n == name).map(|(_, _, node)| *node)
    }
}

/// The names that a `use` tree brings, below the path `before`.
fn imports(tree: &SyntaxNode, scope: &[String], before: &[String], found: &mut Vec<Import>) {
    let mut path = before.to_vec();
    if let Some(simple) = child(tree, "simplePath") {
        path.extend(text(simple).split("::").filter(|part| !part.is_empty()).map(str::to_owned));
    }
    if child(tree, "'{'").is_some() {
        children(tree, "useTree").for_each(|inner| imports(inner, scope, &path, found));
        return;
    }
    let renamed = child(tree, "identifier").map(text);
    let name = if child(tree, "'*'").is_some() {
        "*".to_owned()
    } else {
        renamed.or_else(|| path.last().cloned()).unwrap_or_default()
    };
    found.push(Import { scope: scope.to_vec(), path, name });
}

/// Whether `name` may mean the item of the standard library here: the file declares no type of that name and
/// imports none from elsewhere.
pub(super) fn is_standard(root: &SyntaxNode, name: &str) -> bool {
    let types = Declared::of(root, &["structStruct", "tupleStruct", "enumeration", "union_", "typeAlias"], &[]);
    types.named(name).next().is_none()
        && types
            .imports
            .iter()
            .filter(|import| import.name == name)
            .all(|import| import.path.first().is_some_and(|first| STANDARD.contains(&first.as_str())))
}
