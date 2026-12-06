//! A method of the project whose body the analysis can read: its name, owner and arity are read
//! from the body name of its graph (`scope#name(arity)`).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind,
};

const THIS: &str = "this";
const PACKAGE_END: char = ':';
/// The annotation of the parameter site that a summary run adds.
pub(super) const MARK: &str = "ward:tainted-parameter";

/// The name, owner and arity of a method, read from the body name of its graph without copying
/// the graph.
pub(super) struct Signature {
    pub name: String,
    pub owner: String,
    pub arity: usize,
}

impl Signature {
    /// `name/arity`.
    pub(super) fn name_key(&self) -> String {
        LocalMethod::key_of(&self.name, self.arity)
    }
}

/// A method with a graph.
#[derive(Debug, Clone)]
pub(super) struct LocalMethod {
    pub name: String,
    pub owner: String,
    pub arity: usize,
    pub graph: ControlFlowGraph,
    pub external: bool,
    pub bare: bool,
}

impl LocalMethod {
    /// Indexes the graphs of a file by name and arity, leaving out the ambiguous ones.
    pub(super) fn index(graphs: &[ControlFlowGraph]) -> BTreeMap<String, Self> {
        let mut found: BTreeMap<String, Self> = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        for method in graphs.iter().filter_map(Self::parse) {
            let key = method.key();
            match found.entry(key) {
                Entry::Occupied(taken) => {
                    ambiguous.insert(taken.key().clone());
                }
                Entry::Vacant(free) => {
                    free.insert(method);
                }
            }
        }
        found.retain(|key, _| !ambiguous.contains(key));
        found
    }

    /// The same method as one of another file, called as `owner.name`; `bare` lets a call name the
    /// owner by its simple name or a new instance of it.
    pub(super) fn into_external(self, bare: bool) -> Self {
        Self {
            external: true,
            bare,
            ..self
        }
    }

    /// Indexes the graphs of other files by their external key `owner#name/arity`, with the
    /// `name/arity` of each, leaving out the ambiguous ones and the methods with no owner. The
    /// graphs are borrowed: a caller copies only the methods it reads.
    pub(super) fn index_external(
        graphs: &[ControlFlowGraph],
    ) -> BTreeMap<String, (String, &ControlFlowGraph)> {
        let mut found: BTreeMap<String, (String, &ControlFlowGraph)> = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        for (signature, graph) in graphs
            .iter()
            .filter_map(|graph| Self::signature(graph).map(|signature| (signature, graph)))
            .filter(|(signature, _)| !signature.owner.is_empty())
        {
            let name_key = signature.name_key();
            match found.entry(format!("{}#{name_key}", signature.owner)) {
                Entry::Occupied(taken) => {
                    ambiguous.insert(taken.key().clone());
                }
                Entry::Vacant(free) => {
                    free.insert((name_key, graph));
                }
            }
        }
        found.retain(|key, _| !ambiguous.contains(key));
        found
    }

    /// The method that `graph` is the body of, when its body name has the form.
    pub(super) fn parse(graph: &ControlFlowGraph) -> Option<Self> {
        let Signature { name, owner, arity } = Self::signature(graph)?;
        Some(Self {
            name,
            owner,
            arity,
            graph: graph.clone(),
            external: false,
            bare: false,
        })
    }

    /// The signature of the method that `graph` is the body of, when its body name has the form.
    pub(super) fn signature(graph: &ControlFlowGraph) -> Option<Signature> {
        let body = graph.body();
        let (head, declared) = split_arity(body);
        let (scope, name) = head.rsplit_once('#').unwrap_or(("", head));
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        {
            return None;
        }
        if head.contains('#') && scope.is_empty() && !head.starts_with('#') {
            return None;
        }
        let arity = declared.unwrap_or_else(|| {
            graph
                .blocks()
                .iter()
                .flat_map(|block| block.accesses.iter())
                .filter(|access| access.kind == AccessKind::Parameter)
                .count()
        });
        Some(Signature {
            name: name.to_owned(),
            owner: owner_of_scope(scope),
            arity,
        })
    }

    /// The owner of the method that `graph` is the body of, when it has one.
    pub(super) fn owner_of(graph: &ControlFlowGraph) -> Option<String> {
        Self::signature(graph)
            .map(|signature| signature.owner)
            .filter(|owner| !owner.is_empty())
    }

    /// `name/arity`.
    pub(super) fn key_of(name: &str, arity: usize) -> String {
        format!("{name}/{arity}")
    }

    /// `name/arity` of this method.
    pub(super) fn name_key(&self) -> String {
        Self::key_of(&self.name, self.arity)
    }

    /// The key that calls name: `owner#name/arity` for an external method, else `name/arity`.
    pub(super) fn key(&self) -> String {
        if self.external {
            format!("{}#{}", self.owner, self.name_key())
        } else {
            self.name_key()
        }
    }

    /// The owner without its package.
    pub(super) fn simple_owner(&self) -> &str {
        self.owner.rsplit('.').next().unwrap_or(&self.owner)
    }

    /// The qualifiers that a call of this method can have.
    pub(super) fn qualifiers(&self) -> Vec<String> {
        let simple = self.simple_owner().to_owned();
        if self.external {
            return if self.bare {
                vec![
                    self.owner.clone(),
                    simple.clone(),
                    format!("(new{simple}())"),
                    format!("{simple}()"),
                ]
            } else {
                vec![self.owner.clone()]
            };
        }
        if self.owner.is_empty() {
            vec![String::new(), THIS.to_owned()]
        } else {
            vec![String::new(), THIS.to_owned(), simple, self.owner.clone()]
        }
    }

    /// The parameter names, in order.
    pub(super) fn parameters(&self) -> Vec<String> {
        self.graph
            .blocks()
            .iter()
            .flat_map(|block| block.accesses.iter())
            .filter(|access| access.kind == AccessKind::Parameter)
            .map(|access| access.name.clone())
            .collect()
    }

    /// The same method with `graph` as its body.
    pub(super) fn with_graph(&self, graph: ControlFlowGraph) -> Self {
        Self {
            graph,
            ..self.clone()
        }
    }

    /// The type that a call of this method names as its receiver: the owner of an external method.
    pub(super) fn receiver(&self) -> Option<String> {
        self.external.then(|| self.owner.clone())
    }

    /// The graph with a parameter site on `parameter`, so that a taint run treats it as a source.
    pub(super) fn with_tainted_parameter(&self, parameter: &str) -> ControlFlowGraph {
        let blocks = self
            .graph
            .blocks()
            .iter()
            .map(|block| marked_block(block, parameter))
            .collect();
        ControlFlowGraph::new(
            self.graph.body(),
            self.graph.span(),
            blocks,
            self.graph.entry(),
            self.graph.exit(),
        )
        .unwrap_or_else(|_| self.graph.clone())
    }
}

fn split_arity(body: &str) -> (&str, Option<usize>) {
    if let Some(open) = body.rfind('(') {
        let digits = &body[open + 1..];
        if let Some(number) = digits
            .strip_suffix(')')
            .filter(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
        {
            return (&body[..open], number.parse().ok());
        }
    }
    (body, None)
}

fn owner_of_scope(scope: &str) -> String {
    let Some(colon) = scope.find(PACKAGE_END) else {
        return scope.to_owned();
    };
    let chain = &scope[colon + 1..];
    if chain.is_empty() {
        chain.to_owned()
    } else {
        format!("{}.{chain}", &scope[..colon])
    }
}

fn marked_block(block: &BasicBlock, parameter: &str) -> BasicBlock {
    let Some(access) = block
        .accesses
        .iter()
        .find(|a| a.kind == AccessKind::Parameter && a.name == parameter)
    else {
        return block.clone();
    };
    let mut sites = block.sites.clone();
    sites.push(FlowSite {
        kind: FlowSiteKind::Parameter,
        name: parameter.to_owned(),
        qualifier: String::new(),
        receiver_type: None,
        annotations: vec![MARK.to_owned()],
        arguments: Vec::new(),
        span: access.span,
    });
    BasicBlock {
        sites,
        ..block.clone()
    }
}
