//! What a file says about its callees: aliases, calls that never return and test-case classes.

use super::super::syntax::{
    THREE_PARTS, first_of_kind, is_identifier, leaves, text, tokens, words,
};
use super::imports::Aliases;
use super::literals;
use super::params::Parameters;
use std::collections::{BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const NEVER_RETURN: [&str; 14] = [
    "flask.abort",
    "werkzeug.abort",
    "werkzeug.exceptions.abort",
    "sys.exit",
    "os._exit",
    "os.abort",
    "pytest.fail",
    "pytest.skip",
    "pytest.exit",
    "pytest.xfail",
    "_pytest.outcomes.fail",
    "_pytest.outcomes.skip",
    "_pytest.outcomes.exit",
    "_pytest.outcomes.xfail",
];
const NEVER_TYPES: [&str; 4] = [
    "typing.NoReturn",
    "typing.Never",
    "typing_extensions.NoReturn",
    "typing_extensions.Never",
];
const TEST_ROOTS: [&str; 4] = [
    "unittest.TestCase",
    "unittest.case.TestCase",
    "unittest.IsolatedAsyncioTestCase",
    "unittest.async_case.IsolatedAsyncioTestCase",
];

/// The names whose calls never return.
#[derive(Clone, Debug, Default)]
pub struct NeverFacts {
    pub local: HashSet<String>,
    pub callables: HashSet<String>,
    pub test_cases: HashSet<String>,
    pub imports: Aliases,
}

/// What the lowering of one file knows about it.
#[derive(Clone, Debug, Default)]
pub struct FileFacts {
    pub imports: Aliases,
    pub collections: HashSet<String>,
    pub owner: String,
    pub functions: HashSet<String>,
    pub never: NeverFacts,
    pub aliases: Aliases,
    /// The classes of the file that are enums.
    pub enums: HashSet<String>,
    /// The names bound to `re.compile` of a pattern that no separator or dot can match.
    pub patterns: HashSet<String>,
}

impl FileFacts {
    /// The module name without the trailing `#`.
    pub fn module(&self) -> &str {
        self.owner.strip_suffix('#').unwrap_or("")
    }

    #[must_use]
    pub fn with(&self, usable: HashSet<String>, aliases: Aliases) -> Self {
        Self {
            collections: usable,
            aliases,
            ..self.clone()
        }
    }

    #[must_use]
    pub fn plus_never(&self, names: &[&str]) -> Self {
        let mut facts = self.clone();
        facts
            .never
            .local
            .extend(names.iter().map(|name| (*name).to_owned()));
        facts
    }
}

/// A written callee: the name and what it is qualified by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callee {
    pub name: String,
    pub qualifier: String,
}

fn is_dotted(word: &str) -> bool {
    let mut parts = word.split('.');
    let first = parts.next().is_some_and(is_identifier);
    let rest: Vec<&str> = parts.collect();
    first && !rest.is_empty() && rest.iter().all(|part| is_identifier(part))
}

/// A copy of `node` with the body of every nested function cut out; the root keeps its own.
#[must_use]
pub fn prune(node: &SyntaxNode, is_root: bool) -> SyntaxNode {
    let nested = node.kind == "funcdef" && !is_root;
    SyntaxNode {
        kind: node.kind.clone(),
        span: node.span,
        fields: node.fields.clone(),
        children: node
            .children
            .iter()
            .filter(|child| !(nested && child.kind == "block"))
            .map(|child| prune(child, false))
            .collect(),
    }
}

/// The names of a file that stand for a dotted callee.
#[must_use]
pub fn callee_aliases(tree: &SyntaxNode) -> Aliases {
    own(&prune(tree, true))
}

/// The aliases visible inside `function`, given those of the scope around it.
#[must_use]
pub fn inner_aliases(function: &SyntaxNode, outer: &Aliases) -> Aliases {
    let scope = prune(function, true);
    let parameters: HashSet<String> = Parameters::of(function, &[], &HashSet::new())
        .accesses
        .into_iter()
        .map(|access| access.name)
        .collect();
    let bound = literals::bindings(&scope);
    let mut visible: Aliases = outer
        .iter()
        .filter(|(name, _)| !bound.contains_key(*name) && !parameters.contains(*name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let mut mine = own(&scope);
    mine.retain(|name, _| !parameters.contains(name));
    visible.extend(mine);
    visible
}

fn own(scope: &SyntaxNode) -> Aliases {
    let mut aliases = Aliases::new();
    collect(scope, &mut aliases);
    let bound = literals::bindings(scope);
    aliases.retain(|name, _| bound.get(name).copied().unwrap_or(0) == 1);
    aliases
}

fn collect(node: &SyntaxNode, aliases: &mut Aliases) {
    if node.kind == "expr_stmt" {
        let parts = &node.children;
        if parts.len() == THREE_PARTS && text(&parts[1]) == "=" {
            bind(&words(&parts[0]), &parts[2], aliases);
        }
    }
    for child in &node.children {
        collect(child, aliases);
    }
}

fn bind(target: &[String], value: &SyntaxNode, aliases: &mut Aliases) {
    let dotted = words(value).concat();
    if target.len() == 1 && is_identifier(&target[0]) && is_dotted(&dotted) {
        aliases.insert(target[0].clone(), dotted);
    }
}

/// The callee a written one stands for, through the aliases that no import shadows.
#[must_use]
pub fn resolve_callee(written: &Callee, aliases: &Aliases, imports: &Aliases) -> Callee {
    let target = if written.qualifier.is_empty() {
        aliases.get(&written.name)
    } else {
        None
    };
    match target {
        Some(target) if !imports.contains_key(&written.name) => {
            let dot = target.rfind('.').unwrap_or(0);
            Callee {
                name: target[dot + 1..].to_owned(),
                qualifier: target[..dot].to_owned(),
            }
        }
        _ => written.clone(),
    }
}

/// The import name a dotted name starts with, replaced by the module it stands for.
#[must_use]
pub fn resolve_import(name: &str, imports: &Aliases) -> Option<String> {
    let dot = name.find('.');
    let head = dot.map_or(name, |at| &name[..at]);
    let module = imports.get(head)?;
    Some(dot.map_or_else(|| module.clone(), |at| format!("{module}{}", &name[at..])))
}

/// Whether the statement is a call that never returns, or a failing `assert`.
#[must_use]
pub fn is_no_return(statement: &SyntaxNode, facts: &FileFacts) -> bool {
    let all = words(statement);
    is_failing_assert(&all) || is_no_return_call(&all.concat(), facts)
}

fn is_failing_assert(all: &[String]) -> bool {
    all.len() > 1
        && all[0] == "assert"
        && (all[1] == "False" || all[1] == "0")
        && (all.len() == 2 || all[2] == ",")
}

fn is_no_return_call(written: &str, facts: &FileFacts) -> bool {
    let Some(callee) = call_callee(written) else {
        return false;
    };
    if facts.never.local.contains(callee) && !facts.never.imports.contains_key(callee) {
        return true;
    }
    resolve_import(callee, &facts.never.imports).is_some_and(|name| {
        NEVER_RETURN.contains(&name.as_str()) || facts.never.callables.contains(&name)
    })
}

/// Whether the `with` item is `contextlib.suppress(...)`, which swallows what its block raises.
#[must_use]
pub fn swallows(item: &SyntaxNode, imports: &Aliases) -> bool {
    let written = words(item).concat();
    let callee = written.split_once('(').and_then(|(callee, _)| resolve_import(callee, imports));
    callee.as_deref() == Some("contextlib.suppress")
}

/// The callee of `name(...)` text, when the text is exactly one call.
fn call_callee(written: &str) -> Option<&str> {
    let mut chars = written.char_indices();
    let (_, first) = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    let end = chars
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '.'))
        .map_or(written.len(), |(at, _)| at);
    let rest = &written[end..];
    let inside = rest.strip_prefix('(')?.strip_suffix(')')?;
    let ends_lines = |c: char| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    (!inside.chars().any(ends_lines)).then_some(&written[..end])
}

/// The top-level functions of a file whose annotation says they never return.
#[must_use]
pub fn declared_never(tree: &SyntaxNode, imports: &Aliases) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in leaves(tree) {
        let definition = if statement.kind == "decorated" {
            first_of_kind(statement, "funcdef").unwrap_or(statement)
        } else {
            statement
        };
        if definition.kind == "funcdef"
            && returns_never(definition, imports)
            && let Some(name) = first_of_kind(definition, "name")
        {
            names.insert(
                tokens(name)
                    .first()
                    .map_or_else(String::new, |t| text(t).to_owned()),
            );
        }
    }
    names
}

fn header_words(definition: &SyntaxNode) -> Vec<String> {
    definition
        .children
        .iter()
        .filter(|child| child.kind != "block")
        .flat_map(words)
        .collect()
}

fn returns_never(definition: &SyntaxNode, imports: &Aliases) -> bool {
    let all = header_words(definition);
    let Some(arrow) = all.iter().position(|word| word == "->") else {
        return false;
    };
    let annotation = &all[arrow + 1..];
    let colon = annotation.iter().position(|word| word == ":");
    let written = annotation[..colon.unwrap_or(annotation.len())].concat();
    let stripped = written.strip_prefix(['\'', '"']).unwrap_or(&written);
    let stripped = stripped.strip_suffix(['\'', '"']).unwrap_or(stripped);
    resolve_import(stripped, imports).is_some_and(|name| NEVER_TYPES.contains(&name.as_str()))
}

/// The bases of every class of a file, by class name; the last class of a name wins.
#[must_use]
pub fn class_bases(tree: &SyntaxNode) -> HashMap<String, Vec<String>> {
    let mut bases = HashMap::new();
    collect_classes(tree, &mut bases);
    bases
}

/// The bases of the classes defined directly in the module `tree`, by class name.
#[must_use]
pub fn top_level_class_bases(tree: &SyntaxNode) -> HashMap<String, Vec<String>> {
    let mut bases = HashMap::new();
    for statement in crate::domain::exports::top_level_statements(tree) {
        let definition = if statement.kind == "decorated" {
            first_of_kind(statement, "classdef").unwrap_or(statement)
        } else {
            statement
        };
        if definition.kind == "classdef"
            && let Some(name) = first_of_kind(definition, "name")
        {
            let word = tokens(name)
                .first()
                .map_or_else(String::new, |t| text(t).to_owned());
            bases.insert(word, base_texts(definition));
        }
    }
    bases
}

fn collect_classes(node: &SyntaxNode, bases: &mut HashMap<String, Vec<String>>) {
    if node.kind == "classdef"
        && let Some(name) = first_of_kind(node, "name")
    {
        let word = tokens(name)
            .first()
            .map_or_else(String::new, |t| text(t).to_owned());
        bases.insert(word, base_texts(node));
    }
    for child in &node.children {
        collect_classes(child, bases);
    }
}

fn base_texts(definition: &SyntaxNode) -> Vec<String> {
    let all = header_words(definition);
    let (Some(open), Some(close)) = (
        all.iter().position(|word| word == "("),
        all.iter().rposition(|word| word == ")"),
    ) else {
        return Vec::new();
    };
    if close < open {
        return Vec::new();
    }
    all[open + 1..close]
        .concat()
        .split(',')
        .filter(|base| base.split('.').all(is_identifier))
        .map(str::to_owned)
        .collect()
}

/// The classes of a file that derive from `unittest.TestCase`, directly or through another class.
#[must_use]
pub fn test_cases(
    tree: &SyntaxNode,
    imports: &Aliases,
    project: &HashSet<String>,
) -> HashSet<String> {
    let bases = class_bases(tree);
    let mut cases: HashSet<String> = HashSet::new();
    loop {
        let before = cases.len();
        for (name, parents) in &bases {
            if parents
                .iter()
                .any(|parent| derives(parent, imports, &cases, project))
            {
                cases.insert(name.clone());
            }
        }
        if cases.len() == before {
            return cases;
        }
    }
}

fn derives(
    base: &str,
    imports: &Aliases,
    known: &HashSet<String>,
    project: &HashSet<String>,
) -> bool {
    known.contains(base)
        || resolve_import(base, imports)
            .is_some_and(|name| TEST_ROOTS.contains(&name.as_str()) || project.contains(&name))
}

/// The names of the top-level functions of a file.
#[must_use]
pub fn top_level_functions(tree: &SyntaxNode) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in leaves(tree) {
        let definition = if statement.kind == "decorated" {
            first_of_kind(statement, "funcdef").unwrap_or(statement)
        } else {
            statement
        };
        if definition.kind == "funcdef"
            && let Some(name) = first_of_kind(definition, "name")
        {
            names.insert(
                tokens(name)
                    .first()
                    .map_or_else(String::new, |t| text(t).to_owned()),
            );
        }
    }
    names
}

const ENUM_BASES: [&str; 6] = ["Enum", "IntEnum", "StrEnum", "Flag", "IntFlag", "ReprEnum"];

/// The classes of a file that derive from an enum base or from another such class.
#[must_use]
pub fn enum_classes(tree: &SyntaxNode) -> HashSet<String> {
    let mut classes = HashMap::new();
    collect_classes(tree, &mut classes);
    let mut enums: HashSet<String> = HashSet::new();
    loop {
        let before = enums.len();
        for (name, bases) in &classes {
            let derived = bases
                .iter()
                .filter_map(|base| base.rsplit('.').next())
                .any(|base| ENUM_BASES.contains(&base) || enums.contains(base));
            if derived {
                enums.insert(name.clone());
            }
        }
        if enums.len() == before {
            return enums;
        }
    }
}

/// `local` with the names this file gives to the enum classes of other project files: imported by
/// name, or reached through an imported module (`models.Kind`).
#[must_use]
pub fn imported_enums(
    imports: &Aliases,
    project: &BTreeSet<String>,
    mut local: HashSet<String>,
) -> HashSet<String> {
    for (alias, target) in imports {
        if project.contains(target) {
            local.insert(alias.clone());
        }
        let prefix = format!("{target}.");
        local.extend(
            project
                .iter()
                .filter_map(|name| name.strip_prefix(&prefix))
                .filter(|rest| !rest.contains('.'))
                .map(str::to_owned),
        );
    }
    local
}
