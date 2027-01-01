//! What a name means at a place: the nearest scope that binds it, and the statements that do.
use super::helpers::{bare_name, binding_targets, binding_value, defined_name, of_kinds};
use super::local_bindings::{BINDERS, Bound, Parameter, assigned_directly, other_target, unpacks_into};
use super::private_imports::bound_names;
use super::bodies::own_scope;
use crate::domain::syntax::{plain_name, words};
use crate::domain::flow::import_aliases;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, text};

/// The statements that bind or unbind a name besides those of [`BINDERS`].
const OTHER_BINDERS: [&str; 5] = ["del_stmt", "funcdef", "classdef", "import_name", "import_from"];

/// What one scope says about a name.
#[derive(Default)]
pub(super) struct Names<'t> {
    pub bound: Bound<'t>,
    pub functions: Vec<&'t SyntaxNode>,
    pub classes: Vec<&'t SyntaxNode>,
    pub imported: bool,
}

impl Names<'_> {
    fn only_imported(&self) -> bool {
        self.imported && !self.bound.binds() && self.functions.is_empty() && self.classes.is_empty()
    }

    fn binds(&self) -> bool {
        self.bound.binds() || self.imported || !(self.functions.is_empty() && self.classes.is_empty())
    }
}

/// The scopes whose names a place sees, the innermost first: its functions, then the file.
pub(super) fn scopes<'t>(root: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> Vec<&'t SyntaxNode> {
    let functions = ancestors.iter().rev().filter(|a| a.kind == "funcdef").copied();
    functions.chain(std::iter::once(root)).collect()
}

/// Every name one scope binds, and what each statement says of it, read in one walk.
#[derive(Default)]
struct ScopeNames<'t> {
    names: HashMap<String, Rc<Names<'t>>>,
    sites: HashMap<String, Rc<[&'t SyntaxNode]>>,
    /// The bytes of each `try` that catches a failed import.
    fallbacks: Vec<std::ops::Range<usize>>,
}

/// The names and classes of one file. Each scope is read once: a check asks about many names.
pub(super) struct FileNames<'t> {
    pub root: &'t SyntaxNode,
    scopes: RefCell<HashMap<usize, Rc<ScopeNames<'t>>>>,
    /// The ancestors of each class, by the class node.
    classes: OnceCell<HashMap<usize, Vec<&'t SyntaxNode>>>,
    lineages: RefCell<HashMap<usize, Rc<[&'t SyntaxNode]>>>,
    pub methods: ClassMethods<'t>,
}

/// The methods a class body defines, by name.
type Methods<'t> = HashMap<String, Vec<&'t SyntaxNode>>;

/// The methods of each class by name, by the class node, read once for a class however many
/// methods ask for one of them.
#[derive(Default)]
pub(super) struct ClassMethods<'t>(RefCell<HashMap<usize, Rc<Methods<'t>>>>);

impl<'t> ClassMethods<'t> {
    pub(super) fn of(&self, class: &'t SyntaxNode) -> Rc<Methods<'t>> {
        Rc::clone(self.0.borrow_mut().entry(key(class)).or_insert_with(|| Rc::new(methods_by_name(class))))
    }
}

fn methods_by_name(class: &SyntaxNode) -> Methods<'_> {
    let mut found = Methods::new();
    for function in own_scope(class, &["funcdef"]) {
        if let Some(name) = defined_name(function) {
            found.entry(name).or_default().push(function);
        }
    }
    found
}

fn key(node: &SyntaxNode) -> usize {
    std::ptr::from_ref(node).addr()
}

impl<'t> FileNames<'t> {
    pub(super) fn new(root: &'t SyntaxNode) -> Self {
        Self { root, scopes: RefCell::default(), classes: OnceCell::new(), lineages: RefCell::default(), methods: ClassMethods::default() }
    }

    fn scope(&self, scope: &'t SyntaxNode) -> Rc<ScopeNames<'t>> {
        if let Some(found) = self.scopes.borrow().get(&key(scope)) {
            return Rc::clone(found);
        }
        let found = Rc::new(index(scope));
        self.scopes.borrow_mut().insert(key(scope), Rc::clone(&found));
        found
    }

    /// The nearest scope that binds `name`, with what it says about it.
    pub(super) fn lookup(&self, ancestors: &[&'t SyntaxNode], name: &str) -> Option<(&'t SyntaxNode, Rc<Names<'t>>)> {
        scopes(self.root, ancestors).into_iter().find_map(|scope| {
            let names = self.scope(scope).names.get(name).filter(|names| names.binds()).cloned()?;
            Some((scope, names))
        })
    }

    /// The dotted names that `written` may mean through an import that binds its first part in the
    /// nearest scope. There is one, or one for each import of a `try` with a fallback; none for a
    /// name that the file defines itself or never binds.
    pub(super) fn meanings(&self, ancestors: &[&'t SyntaxNode], written: &str) -> Vec<String> {
        let (head, rest) = written.split_once('.').map_or((written, ""), |(head, rest)| (head, rest));
        let Some((scope, names)) = self.lookup(ancestors, head) else { return Vec::new() };
        self.imports_meant(scope, &names, head)
            .into_iter()
            .map(|import| {
                // a relative import has no absolute name
                let target = import_aliases(import, None).get(head).cloned().unwrap_or_else(|| head.to_owned());
                if rest.is_empty() { target } else { format!("{target}.{rest}") }
            })
            .collect()
    }

    /// The imports of the scope that say what `name` means: the last one, or those of a `try` with
    /// a fallback. A name that the scope also defines means an import only when every definition
    /// is the fallback of such a `try`.
    fn imports_meant(&self, scope: &'t SyntaxNode, names: &Names<'t>, name: &str) -> Vec<&'t SyntaxNode> {
        if !names.imported {
            return Vec::new();
        }
        let known = self.scope(scope);
        let sites = known.sites.get(name).cloned().unwrap_or_default();
        let (imports, others): (Vec<&SyntaxNode>, Vec<&SyntaxNode>) =
            sites.iter().copied().partition(|site| matches!(site.kind.as_str(), "import_name" | "import_from"));
        let fallback = known.fallbacks.iter().find(|fallback| {
            let inside = |site: &&SyntaxNode| fallback.contains(&site.span.start_offset());
            if names.only_imported() { imports.last().is_some_and(inside) } else { others.iter().all(inside) }
        });
        match fallback {
            Some(fallback) => imports.into_iter().filter(|site| fallback.contains(&site.span.start_offset())).collect(),
            None if names.only_imported() => imports.last().copied().into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// Whether `written` means one of `wanted` through an import.
    pub(super) fn means(&self, ancestors: &[&'t SyntaxNode], written: &str, wanted: &[&str]) -> bool {
        self.meanings(ancestors, written).iter().any(|meant| wanted.contains(&meant.as_str()))
    }

    /// The statements of the scope that bind, rebind or delete `name`.
    pub(super) fn sites(&self, scope: &'t SyntaxNode, name: &str) -> Rc<[&'t SyntaxNode]> {
        self.scope(scope).sites.get(name).cloned().unwrap_or_default()
    }

    /// The class of the file that `name` means at a place, the last definition when there are several.
    pub(super) fn class_named(&self, ancestors: &[&'t SyntaxNode], name: &str) -> Option<&'t SyntaxNode> {
        self.lookup(ancestors, name).and_then(|(_, names)| names.classes.last().copied())
    }

    /// The nodes above a class of the file, root first.
    pub(super) fn ancestors_of(&self, class: &SyntaxNode) -> &[&'t SyntaxNode] {
        let classes = self.classes.get_or_init(|| {
            of_kinds(self.root, &["classdef"]).into_iter().map(|visit| (key(visit.node), visit.ancestors)).collect()
        });
        classes.get(&key(class)).map_or(&[][..], Vec::as_slice)
    }

    /// A class of the file and, after it, the classes of the file that it derives from.
    pub(super) fn lineage(&self, class: &'t SyntaxNode) -> Rc<[&'t SyntaxNode]> {
        if let Some(found) = self.lineages.borrow().get(&key(class)) {
            return Rc::clone(found);
        }
        let mut found = vec![class];
        let mut at = 0;
        while at < found.len() {
            let current = found[at];
            let above = self.ancestors_of(current);
            for base in base_names(current) {
                if let Some(parent) = self.class_named(above, &base)
                    && !found.iter().any(|known| std::ptr::eq(*known, parent))
                {
                    found.push(parent);
                }
            }
            at += 1;
        }
        let found: Rc<[&'t SyntaxNode]> = found.into();
        self.lineages.borrow_mut().insert(key(class), Rc::clone(&found));
        found
    }
}

/// The names the walk has met so far.
#[derive(Default)]
struct Walk<'t> {
    names: HashMap<String, Names<'t>>,
    sites: HashMap<String, Vec<&'t SyntaxNode>>,
}

impl<'t> Walk<'t> {
    fn names(&mut self, name: &str) -> &mut Names<'t> {
        self.names.entry(name.to_owned()).or_default()
    }

    fn site(&mut self, name: &str, statement: &'t SyntaxNode) {
        let sites = self.sites.entry(name.to_owned()).or_default();
        if !sites.last().is_some_and(|last| std::ptr::eq(*last, statement)) {
            sites.push(statement);
        }
    }

    fn statement(&mut self, node: &'t SyntaxNode) {
        match node.kind.as_str() {
            "tfpdef" => self.parameter(node),
            "expr_stmt" => self.assignment(node),
            "del_stmt" => deleted_names(node).iter().for_each(|name| self.site(name, node)),
            "funcdef" | "classdef" => self.definition(node),
            "import_name" | "import_from" => {
                for name in bound_names(node) {
                    self.names(&name).imported = true;
                    self.site(&name, node);
                }
            }
            _ => {
                for name in other_target(node).map(words).unwrap_or_default() {
                    self.names(&name).bound.other = true;
                    self.site(&name, node);
                }
            }
        }
    }

    fn parameter(&mut self, node: &'t SyntaxNode) {
        let Some(name) = node.children.first().map(text) else { return };
        self.names(&name).bound.parameter = Some(Parameter { annotation: node.children.get(2) });
        self.site(&name, node);
    }

    fn definition(&mut self, node: &'t SyntaxNode) {
        let Some(name) = defined_name(node) else { return };
        let names = self.names(&name);
        let definitions = if node.kind == "funcdef" { &mut names.functions } else { &mut names.classes };
        definitions.push(node);
        self.site(&name, node);
    }

    fn assignment(&mut self, statement: &'t SyntaxNode) {
        let parts = &statement.children;
        let annotated = parts.get(1).filter(|part| part.kind == "annassign").and_then(|part| part.children.get(1));
        let first = parts.first().and_then(bare_name);
        if let (Some(annotation), Some(name)) = (annotated, &first) {
            self.names(name).bound.annotations.push(annotation);
        }
        if let Some(name) = first.filter(|_| parts.iter().any(|part| part.kind == "augassign")) {
            self.names(&name).bound.other = true;
            self.site(&name, statement);
        }
        for target in binding_targets(statement) {
            if let Some(name) = bare_name(target) {
                self.names(&name).bound.values.push(binding_value(statement));
                self.site(&name, statement);
                continue;
            }
            for name in words(target) {
                if unpacks_into(target, &name) {
                    self.names(&name).bound.unpacked.push(binding_value(statement));
                    self.site(&name, statement);
                }
            }
        }
    }
}

/// Whether a `try` statement catches the failure of an import.
fn catches_imports(statement: &SyntaxNode) -> bool {
    statement.children.iter().filter(|child| child.kind == "except_clause").any(|clause| {
        words(clause).iter().any(|word| matches!(word.as_str(), "ImportError" | "ModuleNotFoundError"))
    })
}

fn index(scope: &SyntaxNode) -> ScopeNames<'_> {
    let kinds: Vec<&str> = BINDERS.iter().chain(&OTHER_BINDERS).chain(&["try_stmt"]).copied().collect();
    let mut walk = Walk::default();
    let mut fallbacks = Vec::new();
    for node in own_scope(scope, &kinds) {
        if node.kind != "try_stmt" {
            walk.statement(node);
        } else if catches_imports(node) {
            fallbacks.push(node.span.start_offset()..node.span.end_offset());
        }
    }
    for (name, end) in scope.children.last().map(assigned_directly).unwrap_or_default() {
        walk.names(&name).bound.assigned_first = Some(end);
    }
    ScopeNames {
        names: walk.names.into_iter().map(|(name, names)| (name, Rc::new(names))).collect(),
        sites: walk.sites.into_iter().map(|(name, sites)| (name, sites.into())).collect(),
        fallbacks,
    }
}

/// The statements of the scope that bind, rebind or delete `name`.
pub(super) fn sites<'t>(scope: &'t SyntaxNode, name: &str) -> Vec<&'t SyntaxNode> {
    index(scope).sites.remove(name).map(|sites| sites.to_vec()).unwrap_or_default()
}

/// The bare names of a `del` statement: `del cache[key]` and `del box.value` unbind no name.
pub(super) fn deleted_names(statement: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    statement.children.iter().skip(1).for_each(|target| bare_targets(target, &mut found));
    found
}

fn bare_targets(node: &SyntaxNode, found: &mut Vec<String>) {
    if let Some(name) = plain_name(node) {
        found.push(text(name));
    } else if matches!(node.kind.as_str(), "exprlist" | "testlist_comp" | "atom" | "expr" | "star_expr") {
        node.children.iter().for_each(|child| bare_targets(child, found));
    }
}

/// The bases of a class as written, keywords such as `metaclass=` left out.
pub(super) fn base_names(class: &SyntaxNode) -> Vec<String> {
    let parts = &class.children;
    // only the head is searched, token by token: the text of the body would be built at every call
    let mut head = parts.iter().take_while(|part| leaf_text(part) != ":");
    let Some(open) = head.position(|part| leaf_text(part) == "(") else {
        return Vec::new();
    };
    let Some(inside) = parts.get(open + 1).filter(|part| text(part) != ")") else {
        return Vec::new();
    };
    let listed = if inside.kind == "arglist" { inside.children.iter().collect() } else { vec![inside] };
    listed.into_iter().map(text).filter(|base| base != "," && !base.contains('=')).collect()
}

#[cfg(test)]
mod tests {
    use super::{ClassMethods, base_names};
    use std::rc::Rc;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};

    fn node(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        node.children = children.into();
        node
    }

    fn token(kind: &str, text: &str) -> SyntaxNode {
        let mut node = node(kind, Vec::new());
        node.fields.insert("text", text.to_owned());
        node
    }

    fn mark(text: &str) -> SyntaxNode {
        token(&format!("'{text}'"), text)
    }

    fn name(text: &str) -> SyntaxNode {
        node("name", vec![token("NAME", text)])
    }

    /// `[T: int]`, whose ":" is not a part of the class.
    fn type_parameters() -> SyntaxNode {
        let parameter = node("typeparam", vec![name("T"), mark(":"), name("int")]);
        node("typeparams", vec![mark("["), parameter, mark("]")])
    }

    /// The `(...)` of a head: an `arglist` of the arguments, or nothing between the brackets.
    fn listed(arguments: &[&str]) -> Vec<SyntaxNode> {
        let mut inside = Vec::new();
        for argument in arguments {
            if !inside.is_empty() {
                inside.push(mark(","));
            }
            inside.push(node("argument", argument.split(' ').map(|part| token("NAME", part)).collect()));
        }
        let arglist = (!inside.is_empty()).then(|| node("arglist", inside));
        std::iter::once(mark("(")).chain(arglist).chain([mark(")")]).collect()
    }

    /// `class A` with the parts of its head, as the Python frontend gives them.
    fn class(head: Vec<SyntaxNode>) -> SyntaxNode {
        let mut parts = vec![mark("class"), name("A")];
        parts.extend(head);
        parts.extend([mark(":"), node("block", vec![name("pass")])]);
        node("classdef", parts)
    }

    #[test]
    fn a_head_without_bases_names_none() {
        assert!(base_names(&class(Vec::new())).is_empty());
        assert!(base_names(&class(listed(&[]))).is_empty());
        assert!(base_names(&class(vec![type_parameters()])).is_empty());
    }

    #[test]
    fn the_bases_of_a_head_are_named_without_its_keywords() {
        assert_eq!(base_names(&class(listed(&["Base"]))), ["Base"]);
        assert_eq!(base_names(&class(listed(&["Base", "mod . Other", "metaclass = Meta"]))), ["Base", "mod.Other"]);
        let mut generic = vec![type_parameters()];
        generic.extend(listed(&["Base"]));
        assert_eq!(base_names(&class(generic)), ["Base"]);
    }

    #[test]
    fn nothing_after_the_colon_of_the_head_is_read() {
        // the parts of a head with bases, put where the body stands, would be read by a search that goes on
        let mut class = class(Vec::new());
        for part in listed(&["Base"]) {
            class.children.push(part);
        }
        assert!(base_names(&class).is_empty());
    }

    #[test]
    fn the_methods_of_a_class_are_read_once_however_many_methods_ask_for_them() {
        let class = node("classdef", Vec::new());
        let methods = ClassMethods::default();
        assert!(Rc::ptr_eq(&methods.of(&class), &methods.of(&class)));
    }
}
