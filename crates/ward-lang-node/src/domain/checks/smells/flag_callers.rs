//! The calls of a flag-parameter function in the files that import it. A call counts only when what
//! it calls is known:
//! - a named or default import, `import x = require(..)` for `export =`, or `ns.f(..)` of a
//!   namespace import, followed through `export .. from` and re-exported imports;
//! - a method of an imported class `C`: `C.m(..)`, `new C(..).m(..)`, and `x.m(..)` or
//!   `this.x.m(..)` where every declaration of `x` in the calling file says `C`.
//!
//! A local name that the file declares again is left alone, and anything else reports nothing.

use super::flag_parameter::{DEFAULT, EQUALS, EXPRESSION, alias};
use super::tree::{child, children_of, words};
use crate::domain::checks::project::symbols::Project;
use crate::domain::project::imports::{ImportedName, imported_names};
use crate::domain::project::occurrences::{occurrences, other_counts};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::ProjectFiles;

const NAMESPACE: &str = "*";
/// The nodes that declare a name, by the kind of the child that spells it.
const NAMES: [&str; 4] = ["identifierOrKeyWord", "identifierOrPattern", "assignable", "propertyName"];

/// What a call reaches: a file, the name it exports and, for a method of a class, the method.
type Target = (String, String, Option<String>);

/// Whether the call passes a literal `true` or `false` at `index`.
pub(super) fn passes_literal(call: &SyntaxNode, index: usize) -> bool {
    let Some(arguments) = child(call, "arguments").and_then(|arguments| child(arguments, "argumentList")) else { return false };
    let list: Vec<&SyntaxNode> = children_of(arguments, "argument").collect();
    let spread = list.iter().take(index + 1).any(|argument| words(argument).first() == Some(&"..."));
    !spread && list.get(index).is_some_and(|argument| matches!(words(argument).as_slice(), ["true"] | ["false"]))
}

/// The calls of every file that reach a function or method of another file.
pub(super) struct Calls<'t> {
    found: BTreeMap<Target, Vec<&'t SyntaxNode>>,
}

/// The names a file passes on from another module: `(as, member, specifier)`, and the modules of
/// its `export * from`.
#[derive(Default)]
struct Passed {
    named: Vec<(String, String, String)>,
    stars: Vec<String>,
}

fn passed_on(root: &SyntaxNode) -> Passed {
    let imports = imported_names(root);
    let mut passed = Passed::default();
    for visit in visits(root, &|kind| kind == "exportStatement") {
        let Some(block) = child(visit.node, "exportFromBlock") else { continue };
        let from = child(block, "importFrom").and_then(|from| words(from).last().map(|text| text.trim_matches(['"', '\'']).to_owned()));
        let items = child(block, "exportModuleItems").into_iter().flat_map(|items| children_of(items, "exportAliasName")).filter_map(alias);
        match &from {
            Some(specifier) if child(block, "importNamespace").is_some_and(|star| words(star) == [NAMESPACE]) => passed.stars.push(specifier.clone()),
            Some(specifier) => passed.named.extend(items.map(|(member, exported)| (exported, member, specifier.clone()))),
            None => passed.named.extend(items.filter_map(|(local, exported)| {
                let import = imports.iter().find(|import| import.local == local)?;
                Some((exported, import.member.clone(), import.specifier.clone()))
            })),
        }
    }
    passed
}

/// The import bindings of one file that it does not declare again, and the project they name.
struct Reader<'p, 't> {
    project: &'p Project<'t>,
    passed: &'p BTreeMap<&'t str, Passed>,
    path: &'t str,
    imports: Vec<ImportedName>,
    declared: BTreeMap<String, Vec<&'t SyntaxNode>>,
}

impl<'t> Reader<'_, 't> {
    /// The file and export name that `member` of `file` stands for, and those it passes on.
    fn origins(&self, file: &'t str, member: &str) -> BTreeSet<(String, String)> {
        let mut found = BTreeSet::new();
        let mut waiting = vec![(file, member.to_owned())];
        while let Some((file, member)) = waiting.pop() {
            if !found.insert((file.to_owned(), member.clone())) {
                continue;
            }
            let Some(passed) = self.passed.get(file) else { continue };
            let named = passed.named.iter().filter(|(exported, ..)| *exported == member).map(|(_, inner, specifier)| (specifier, inner.clone()));
            let stars = passed.stars.iter().filter(|_| member != DEFAULT).map(|specifier| (specifier, member.clone()));
            waiting.extend(named.chain(stars).filter_map(|(specifier, inner)| Some((self.project.target(file, specifier)?, inner))));
        }
        found
    }

    /// What the local name `local` stands for when it is an import of another project file.
    fn imported(&self, local: &str) -> Option<(&ImportedName, &'t str)> {
        let import = self.imports.iter().find(|import| import.local == local)?;
        let target = self.project.target(self.path, &import.specifier).filter(|target| *target != self.path)?;
        Some((import, target))
    }

    /// The targets of `name(..)`.
    fn direct(&self, name: &str) -> Vec<Target> {
        let Some((import, target)) = self.imported(name) else { return Vec::new() };
        let mut found: Vec<Target> = self.origins(target, &import.member).into_iter().map(|(file, export)| (file, export, None)).collect();
        if import.member == DEFAULT || import.member == NAMESPACE {
            found.push((target.to_owned(), EQUALS.to_owned(), None));
        }
        found
    }

    /// The targets of `receiver.method(..)`.
    fn member(&self, receiver: &SyntaxNode, method: &str) -> Vec<Target> {
        let spelled = words(receiver);
        if let [name] = spelled.as_slice()
            && let Some((import, target)) = self.imported(name)
        {
            let namespace = import.member == NAMESPACE;
            let origins = self.origins(target, if namespace { method } else { &import.member });
            return origins.into_iter().map(|(file, export)| (file, export, (!namespace).then(|| method.to_owned()))).collect();
        }
        let Some(class) = self.class_of(receiver, &spelled) else { return Vec::new() };
        let Some((import, target)) = self.imported(class) else { return Vec::new() };
        self.origins(target, &import.member).into_iter().map(|(file, export)| (file, export, Some(method.to_owned()))).collect()
    }

    /// The class of `new C(..)`, or of the `x` or `this.x` whose every declaration says it.
    fn class_of<'w>(&'w self, receiver: &'w SyntaxNode, spelled: &[&'w str]) -> Option<&'w str> {
        if child(receiver, "'new'").is_some() {
            return spelled.get(1).copied();
        }
        let name = match spelled {
            [name] | ["this", ".", name] => *name,
            _ => return None,
        };
        let mut classes = self.declared.get(name)?.iter().map(|declaration| declared_class(declaration));
        let first = classes.next()??;
        classes.all(|class| class == Some(first)).then_some(first)
    }

    fn targets(&self, call: &'t SyntaxNode) -> Vec<Target> {
        let Some(callee) = call.children.first().filter(|node| node.kind == EXPRESSION) else { return Vec::new() };
        if callee.children.len() == 1 {
            return self.direct(&words(callee).concat());
        }
        let dotted = callee.children.iter().any(|part| matches!(part.kind.as_str(), "'.'" | "'?.'"));
        match (dotted, callee.children.first(), child(callee, "identifierName")) {
            (true, Some(receiver), Some(method)) => self.member(receiver, &words(method).concat()),
            _ => Vec::new(),
        }
    }
}

/// The class a declaration says: its annotation `: C`, else its value `new C(..)`.
fn declared_class(declaration: &SyntaxNode) -> Option<&str> {
    if let Some(annotation) = child(declaration, "typeAnnotation") {
        return match words(annotation).as_slice() {
            [":", class] => Some(class),
            _ => None,
        };
    }
    let value = child(declaration, EXPRESSION).or_else(|| child(declaration, "initializer").and_then(|initializer| child(initializer, EXPRESSION)))?;
    child(value, "'new'").and_then(|_| words(value).get(1).copied())
}

/// The declarations of the file by the name they spell.
fn declarations(root: &SyntaxNode) -> BTreeMap<String, Vec<&SyntaxNode>> {
    let mut found: BTreeMap<String, Vec<&SyntaxNode>> = BTreeMap::new();
    for visit in visits(root, &|_| true) {
        let holder = visit.node.children.iter().find(|part| NAMES.contains(&part.kind.as_str()));
        if let Some(holder) = holder {
            found.entry(words(holder).concat()).or_default().push(visit.node);
        }
    }
    found
}

/// The imports of the file that bind a name it declares nowhere else.
fn unshadowed(root: &SyntaxNode) -> Vec<ImportedName> {
    let mut imports = imported_names(root);
    if !imports.is_empty() {
        let seen = occurrences(root);
        let others = other_counts(&seen);
        // the name of `import x = ..` is written as a declaration, those of an import list are not
        let equals: Vec<String> = visits(root, &|kind| kind == "importEqualsDeclaration").iter().filter_map(|visit| words(visit.node).get(1).map(|name| (*name).to_owned())).collect();
        imports.retain(|import| others.get(import.local.as_str()).is_none_or(|count| *count <= usize::from(equals.contains(&import.local))));
    }
    imports
}

impl<'t> Calls<'t> {
    pub(super) fn of(trees: &'t BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Self {
        let project = Project::new(trees, files);
        let passed: BTreeMap<&str, Passed> = trees.iter().map(|(path, root)| (path.as_str(), passed_on(root))).collect();
        let mut found: BTreeMap<Target, Vec<&SyntaxNode>> = BTreeMap::new();
        for (path, root) in trees {
            let imports = unshadowed(root);
            if imports.is_empty() {
                continue;
            }
            let reader = Reader { project: &project, passed: &passed, path, imports, declared: declarations(root) };
            for visit in visits(root, &|kind| kind == EXPRESSION) {
                if child(visit.node, "arguments").is_some() {
                    reader.targets(visit.node).into_iter().for_each(|target| found.entry(target).or_default().push(visit.node));
                }
            }
        }
        Self { found }
    }

    /// Whether a call from another file passes a literal at `index` to `path`'s export under one of
    /// `exports`, to its method `method` when it has one.
    pub(super) fn pass_literal(&self, path: &str, exports: &[String], method: Option<&str>, index: usize) -> bool {
        exports.iter().any(|export| {
            let target = (path.to_owned(), export.clone(), method.map(str::to_owned));
            self.found.get(&target).is_some_and(|calls| calls.iter().any(|call| passes_literal(call, index)))
        })
    }
}
