//! The classes of a module with their methods and linearized bases.
use super::bodies::{assigned_names, own_scope};
use super::helpers::{defined_name, module_definitions, split_list};
use super::support::{Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const OBJECT: &str = "object";
const ABC: &str = "ABC";
const ABC_QUALIFIED: &str = "abc.ABC";

static ABSTRACT: Pattern = Pattern::new(|| {
    java_pattern("@(?:abc\\.)?abstract(?:method|property|classmethod|staticmethod)(?=[@(]|$)")
});
static PROTOCOL: Pattern = Pattern::new(|| java_pattern("^(?:typing\\.)?Protocol$"));
static METACLASS: Pattern = Pattern::new(|| java_pattern("metaclass=(.+)$"));
static ABC_METACLASS: Pattern = Pattern::new(|| java_pattern("^(?:abc\\.)?ABCMeta$"));
static HEADER: Pattern = Pattern::new(|| java_pattern("^(?:async)?class\\w+\\(([^)]*)\\)"));

/// How far the linearization of a class could be worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The order is known.
    Known,
    /// A base is not a class of the module.
    Unknown,
    /// The bases admit no consistent order.
    Inconsistent,
}

/// The linearized bases of a class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// Whether the order is known.
    pub status: Status,
    /// The class followed by its ancestors, when known.
    pub names: Vec<String>,
}

impl Order {
    fn known(names: Vec<String>) -> Self {
        Self {
            status: Status::Known,
            names,
        }
    }

    fn without(status: Status) -> Self {
        Self {
            status,
            names: Vec::new(),
        }
    }
}

/// A method with the text of its decorators.
pub struct Method<'t> {
    /// The decorators, as text.
    pub decorators: String,
    /// The `funcdef`.
    pub node: &'t SyntaxNode,
}

impl Method<'_> {
    /// Whether the function is decorated with `decorator`, bare or as an attribute.
    #[must_use]
    pub fn decorated_with(&self, decorator: &str) -> bool {
        java_pattern(&format!("@(?:[\\w.]+\\.)?{decorator}(?=[@(]|$)")).is_match(&self.decorators)
    }

    /// Whether an abstract decorator marks it.
    #[must_use]
    pub fn is_abstract(&self) -> bool {
        ABSTRACT.is_match(&self.decorators)
    }
}

/// What a class declares.
pub struct ClassInfo<'t> {
    /// The class name.
    pub name: String,
    /// The `classdef`.
    pub node: &'t SyntaxNode,
    /// The base expressions, without keyword arguments and stars.
    pub raw_bases: Vec<String>,
    /// Whether the metaclass is `ABCMeta`.
    pub abc_metaclass: bool,
    /// The methods by name.
    pub methods: BTreeMap<String, Method<'t>>,
    /// The names the body assigns, and its nested classes.
    pub attributes: BTreeSet<String>,
}

impl ClassInfo<'_> {
    /// Whether the class is abstract by its bases, metaclass or methods.
    #[must_use]
    pub fn declares_abstract(&self) -> bool {
        self.abc_metaclass
            || self
                .raw_bases
                .iter()
                .any(|b| b == ABC || b == ABC_QUALIFIED || PROTOCOL.is_whole_match(b))
                || self.methods.values().any(Method::is_abstract)
    }
}

/// The classes defined once at module level.
pub struct ClassModel<'t> {
    /// The classes by name.
    pub classes: BTreeMap<String, ClassInfo<'t>>,
}

impl<'t> ClassModel<'t> {
    /// The model of a module.
    #[must_use]
    pub fn of(root: &'t SyntaxNode) -> Self {
        let classes = module_definitions(root)
            .into_iter()
            .filter(|(_, node)| node.kind == "classdef")
            .map(|(name, node)| (name, info(node)))
            .collect();
        Self { classes }
    }

    /// The linearized bases of `name`.
    #[must_use]
    pub fn order(&self, name: &str) -> Order {
        self.compute(name, &HashSet::new())
    }

    /// Whether `name` derives from `ABC` or from a class with an `ABCMeta` metaclass.
    #[must_use]
    pub fn is_abc(&self, name: &str) -> bool {
        self.order(name)
            .names
            .iter()
            .any(|a| a == ABC || self.classes.get(a).is_some_and(|class| class.abc_metaclass))
    }

    /// The abstract members no class below their owner overrides, by member.
    #[must_use]
    pub fn unimplemented(&self, name: &str) -> BTreeMap<String, String> {
        let mut owners = BTreeMap::new();
        let mut seen = HashSet::new();
        for ancestor in self.order(name).names {
            let Some(class) = self.classes.get(&ancestor) else {
                continue;
            };
            let members: BTreeSet<&String> =
                class.methods.keys().chain(&class.attributes).collect();
            for member in members {
                let abstract_member = class.methods.get(member).is_some_and(Method::is_abstract);
                if seen.insert(member.clone()) && abstract_member {
                    owners.insert(member.clone(), ancestor.clone());
                }
            }
        }
        owners
    }

    fn compute(&self, name: &str, visiting: &HashSet<String>) -> Order {
        if name == OBJECT {
            return Order::known(vec![OBJECT.to_owned()]);
        }
        if name == ABC && !self.classes.contains_key(name) {
            return Order::known(vec![ABC.to_owned(), OBJECT.to_owned()]);
        }
        match self.classes.get(name) {
            Some(class) if !visiting.contains(name) => {
                let mut below = visiting.clone();
                below.insert(name.to_owned());
                self.order_of(class, &below)
            }
            _ => Order::without(Status::Unknown),
        }
    }

    fn resolve(&self, raw: &str) -> Option<String> {
        if self.classes.contains_key(raw) || raw == OBJECT {
            Some(raw.to_owned())
        } else {
            (raw == ABC || raw == ABC_QUALIFIED).then(|| ABC.to_owned())
        }
    }

    fn order_of(&self, class: &ClassInfo<'t>, visiting: &HashSet<String>) -> Order {
        let bases: Vec<String> = class
            .raw_bases
            .iter()
            .filter_map(|raw| self.resolve(raw))
            .collect();
        let distinct: HashSet<&String> = bases.iter().collect();
        if bases.len() != class.raw_bases.len() || distinct.len() != bases.len() {
            return Order::without(Status::Unknown);
        }
        let parents: Vec<Order> = bases.iter().map(|b| self.compute(b, visiting)).collect();
        if let Some(failed) = parents.iter().find(|p| p.status != Status::Known) {
            return failed.clone();
        }
        let mut sequences: Vec<Vec<String>> = parents.into_iter().map(|p| p.names).collect();
        sequences.push(bases);
        merge(sequences).map_or_else(
            || Order::without(Status::Inconsistent),
            |merged| {
                let mut names = vec![class.name.clone()];
                names.extend(merged);
                Order::known(names)
            },
        )
    }
}

fn merge(sequences: Vec<Vec<String>>) -> Option<Vec<String>> {
    let mut work: Vec<Vec<String>> = sequences.into_iter().filter(|s| !s.is_empty()).collect();
    let mut merged = Vec::new();
    while !work.is_empty() {
        let next = next_head(&work)?;
        for sequence in &mut work {
            if sequence.first() == Some(&next) {
                sequence.remove(0);
            }
        }
        work.retain(|s| !s.is_empty());
        merged.push(next);
    }
    Some(merged)
}

fn next_head(work: &[Vec<String>]) -> Option<String> {
    work.iter()
        .map(|s| &s[0])
        .find(|head| !work.iter().any(|other| other[1..].contains(head)))
        .cloned()
}

fn info(definition: &SyntaxNode) -> ClassInfo<'_> {
    let (raw_bases, abc_metaclass) = read_header(&text(definition));
    let mut methods = BTreeMap::new();
    collect_methods(definition, &mut methods);
    let mut attributes = assigned_names(definition);
    attributes.extend(
        own_scope(definition, &["classdef"])
            .into_iter()
            .filter_map(defined_name),
    );
    ClassInfo {
        name: defined_name(definition).unwrap_or_default(),
        node: definition,
        raw_bases,
        abc_metaclass,
        methods,
        attributes,
    }
}

fn read_header(source: &str) -> (Vec<String>, bool) {
    let mut bases = Vec::new();
    let mut abc = false;
    let Some(header) = HEADER.captures(source) else {
        return (bases, abc);
    };
    for argument in split_list(header.text(1)) {
        if let Some(metaclass) = METACLASS.captures(&argument) {
            abc = ABC_METACLASS.is_whole_match(metaclass.text(1));
        } else if !argument.contains('=') && !argument.starts_with('*') {
            bases.push(argument);
        }
    }
    (bases, abc)
}

fn collect_methods<'t>(scope: &'t SyntaxNode, methods: &mut BTreeMap<String, Method<'t>>) {
    for child in &scope.children {
        match child.kind.as_str() {
            "decorated" => add_decorated(child, methods),
            "funcdef" => add_method(child, String::new(), methods),
            "classdef" => {}
            _ => collect_methods(child, methods),
        }
    }
}

fn add_decorated<'t>(decorated: &'t SyntaxNode, methods: &mut BTreeMap<String, Method<'t>>) {
    if let Some(inner) = decorated.children.iter().find(|c| c.kind == "funcdef") {
        let (whole, own) = (text(decorated), text(inner));
        let prefix = whole.strip_suffix(own.as_str()).unwrap_or("");
        add_method(inner, prefix.trim().to_owned(), methods);
    }
}

fn add_method<'t>(
    function: &'t SyntaxNode,
    decorators: String,
    methods: &mut BTreeMap<String, Method<'t>>,
) {
    if let Some(name) = defined_name(function) {
        methods.insert(
            name,
            Method {
                decorators,
                node: function,
            },
        );
    }
}
