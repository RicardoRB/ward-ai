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
use crate::domain::checks::project::facts::{Callee, FileFacts, Passed};
use crate::domain::checks::project::symbols::Project;
use crate::domain::project::imports::ImportedName;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::ProjectFiles;

const NAMESPACE: &str = "*";
/// The nodes that declare a name, by the kind of the child that spells it.
const NAMES: [&str; 4] = ["identifierOrKeyWord", "identifierOrPattern", "assignable", "propertyName"];

/// What a call reaches: a file, the name it exports and, for a method of a class, the method.
type Target = (String, String, Option<String>);

/// The positions at which the call passes a literal `true` or `false`, up to its first spread.
pub(super) fn literal_positions(call: &SyntaxNode) -> BTreeSet<usize> {
    let Some(arguments) = child(call, "arguments").and_then(|arguments| child(arguments, "argumentList")) else { return BTreeSet::new() };
    children_of(arguments, "argument")
        .map(words)
        .take_while(|argument| argument.first() != Some(&"..."))
        .enumerate()
        .filter(|(_, argument)| matches!(argument.as_slice(), ["true"] | ["false"]))
        .map(|(index, _)| index)
        .collect()
}

/// The names the file passes on from another module, given what it imports.
pub(crate) fn passed_on(root: &SyntaxNode, imports: &[ImportedName]) -> Passed {
    let mut passed = Passed::default();
    for visit in visits(root, &|kind| kind == "exportStatement") {
        let Some(block) = child(visit.node, "exportFromBlock") else { continue };
        let from = child(block, "importFrom").and_then(|from| words(from).last().map(|text| text.trim_matches(['"', '\'']).to_owned()));
        let items = child(block, "exportModuleItems").into_iter().flat_map(|items| children_of(items, "exportAliasName")).filter_map(alias);
        match &from {
            Some(specifier) if child(block, "importNamespace").is_some_and(|star| words(star) == [NAMESPACE]) => passed.stars.push(specifier.clone()),
            Some(specifier) if child(block, "importNamespace").is_some() => {
                let name = child(block, "importNamespace").and_then(|star| words(star).last().map(|word| (*word).to_owned()));
                passed.namespaces.extend(name.map(|name| (name, specifier.clone())));
            }
            Some(specifier) => passed.named.extend(items.map(|(member, exported)| (exported, member, specifier.clone()))),
            None => passed.named.extend(items.filter_map(|(local, exported)| {
                let import = imports.iter().find(|import| import.local == local)?;
                Some((exported, import.member.clone(), import.specifier.clone()))
            })),
        }
    }
    passed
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

/// What one file tells about its calls: the import locals it does not declare again and its
/// declarations.
struct Caller<'t> {
    locals: BTreeSet<&'t str>,
    declared: BTreeMap<String, Vec<&'t SyntaxNode>>,
}

impl<'t> Caller<'t> {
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

    fn direct(&self, name: String) -> Option<Callee> {
        self.locals.contains(name.as_str()).then(|| Callee { receiver: Some(name), ..Callee::default() })
    }

    /// `receiver.method(..)`, when the receiver or its class is an import.
    fn member(&self, receiver: &SyntaxNode, method: String) -> Option<Callee> {
        let spelled = words(receiver);
        let name = match spelled.as_slice() {
            [name] => Some(*name),
            _ => None,
        };
        let receiver_name = name.filter(|name| self.locals.contains(name));
        let class = self.class_of(receiver, &spelled).filter(|class| self.locals.contains(class));
        (receiver_name.is_some() || class.is_some())
            .then(|| Callee { receiver: receiver_name.map(str::to_owned), class: class.map(str::to_owned), method: Some(method) })
    }

    fn callee(&self, call: &SyntaxNode) -> Option<Callee> {
        let callee = call.children.first().filter(|node| node.kind == EXPRESSION)?;
        if callee.children.len() == 1 {
            return self.direct(words(callee).concat());
        }
        let dotted = callee.children.iter().any(|part| matches!(part.kind.as_str(), "'.'" | "'?.'"));
        match (dotted, callee.children.first(), child(callee, "identifierName")) {
            (true, Some(receiver), Some(method)) => self.member(receiver, words(method).concat()),
            _ => None,
        }
    }
}

/// The argument positions at which the calls of the file pass a literal, for the calls that name
/// one of `imports`, the imports it does not declare again.
pub(crate) fn calls(root: &SyntaxNode, imports: &[&ImportedName]) -> BTreeMap<Callee, BTreeSet<usize>> {
    let mut found: BTreeMap<Callee, BTreeSet<usize>> = BTreeMap::new();
    if imports.is_empty() {
        return found;
    }
    let caller = Caller { locals: imports.iter().map(|import| import.local.as_str()).collect(), declared: declarations(root) };
    for visit in visits(root, &|kind| kind == EXPRESSION) {
        let positions = literal_positions(visit.node);
        if !positions.is_empty()
            && let Some(callee) = caller.callee(visit.node)
        {
            found.entry(callee).or_default().extend(positions);
        }
    }
    found
}

/// The import bindings of one file that it does not declare again, and the project they name.
struct Reader<'p, 't> {
    project: &'p Project<'t>,
    path: &'t str,
    file: &'t FileFacts,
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
            let Some(passed) = self.project.files.get(file).map(|facts| &facts.passed) else { continue };
            let named = passed.named.iter().filter(|(exported, ..)| *exported == member).map(|(_, inner, specifier)| (specifier, inner.clone()));
            let stars = passed.stars.iter().filter(|_| member != DEFAULT).map(|specifier| (specifier, member.clone()));
            waiting.extend(named.chain(stars).filter_map(|(specifier, inner)| Some((self.project.target(file, specifier)?, inner))));
        }
        found
    }

    /// What the local name `local` stands for when it is an import of another project file.
    fn imported(&self, local: &str) -> Option<(&'t ImportedName, &'t str)> {
        let import = self.file.imports.iter().find(|import| import.local == local && !self.file.shadowed.contains(local))?;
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
    fn member(&self, callee: &Callee, method: &str) -> Vec<Target> {
        if let Some((import, target)) = callee.receiver.as_deref().and_then(|name| self.imported(name)) {
            let namespace = import.member == NAMESPACE;
            let origins = self.origins(target, if namespace { method } else { &import.member });
            return origins.into_iter().map(|(file, export)| (file, export, (!namespace).then(|| method.to_owned()))).collect();
        }
        let Some((import, target)) = callee.class.as_deref().and_then(|class| self.imported(class)) else { return Vec::new() };
        self.origins(target, &import.member).into_iter().map(|(file, export)| (file, export, Some(method.to_owned()))).collect()
    }

    fn targets(&self, callee: &Callee) -> Vec<Target> {
        match (&callee.method, &callee.receiver) {
            (Some(method), _) => self.member(callee, method),
            (None, Some(name)) => self.direct(name),
            (None, None) => Vec::new(),
        }
    }
}

/// The argument positions at which the files of the project pass a literal to what another file
/// exports.
pub(super) struct Calls {
    found: BTreeMap<Target, BTreeSet<usize>>,
}

impl Calls {
    pub(super) fn of(facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Self {
        let project = Project::new(facts, files);
        let mut found: BTreeMap<Target, BTreeSet<usize>> = BTreeMap::new();
        for (path, file) in facts {
            let reader = Reader { project: &project, path, file };
            for (callee, positions) in &file.calls {
                for target in reader.targets(callee) {
                    found.entry(target).or_default().extend(positions);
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
            self.found.get(&target).is_some_and(|positions| positions.contains(&index))
        })
    }
}
