//! What a Kotlin file declares and imports, which a call without a receiver may reach from where
//! it stands.
use super::callee::{Args, Signature, constructors, function_signature, name_of};
use super::scopes::{
    CLASS_LIKE, Extension, declarations_of_file, declares_under, enclosing_class, extension_receiver, holds_statics, imports_of,
    members, package_of, wildcard_imports,
};
use super::variables::{Variable, variable};
use super::{declared, operand};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};

/// The types of the Kotlin standard library that the rules know: none has a `print` or `println`
/// member, and every member of theirs that takes a lambda takes it last.
const STANDARD: [&str; 32] = [
    "String", "CharSequence", "Int", "Long", "Short", "Byte", "Float", "Double", "Boolean", "Char", "Number", "List",
    "MutableList", "Set", "MutableSet", "Map", "MutableMap", "Collection", "MutableCollection", "Iterable",
    "MutableIterable", "Array", "StringBuilder", "Sequence", "ByteArray", "ShortArray", "IntArray", "LongArray",
    "FloatArray", "DoubleArray", "CharArray", "BooleanArray",
];

/// What the name of a call without a receiver reaches.
pub(super) enum Callee {
    /// Declarations of the file, visible there, that accept the arguments.
    Declared(Vec<Signature>),
    /// A variable or property of that name, which the call invokes.
    Value,
    /// An inherited member or a member of an implicit receiver may have that name.
    Hidden,
    /// The explicit import of that name, from outside the package of the file.
    Imported(String),
    /// Nothing nearer than the default imports and the other files has that name.
    Free,
}

/// What a file declares and imports, and the facts about it.
pub(super) struct File<'a> {
    pub(super) root: &'a SyntaxNode,
    pub(super) types: &'a UnitTypeFacts,
    pub(super) package: String,
    /// The classes and objects of the file by simple name.
    pub(super) classes: BTreeMap<String, Vec<&'a SyntaxNode>>,
    /// The class or block that holds each nested or local class, by where the class starts.
    pub(super) holders: BTreeMap<usize, &'a SyntaxNode>,
    /// The names of the functions of the file.
    pub(super) functions: BTreeSet<String>,
    /// The names of the type aliases of the file.
    pub(super) aliases: BTreeSet<String>,
    /// The full names of the top-level classes of the file.
    pub(super) own: BTreeSet<String>,
    /// The simple name and the path of each explicit import.
    pub(super) imports: Vec<(String, String)>,
    /// The packages and objects that the file imports all of, read once: a call that nothing in the
    /// file declares asks for them.
    pub(super) stars: Vec<String>,
}

/// The call that is looked up.
pub(super) struct Lookup<'n> {
    pub(super) name: &'n str,
    pub(super) args: &'n Args,
    /// Whether a lambda or extension receiver that nothing describes is taken to lack the name.
    pub(super) past_unread: bool,
}

impl<'n> Lookup<'n> {
    pub(super) fn new(name: &'n str, args: &'n Args) -> Self {
        Self { name, args, past_unread: false }
    }
}

impl<'a> File<'a> {
    pub(super) fn new(root: &'a SyntaxNode, types: &'a UnitTypeFacts) -> Self {
        let package = package_of(root);
        let mut classes: BTreeMap<String, Vec<&SyntaxNode>> = BTreeMap::new();
        let mut holders = BTreeMap::new();
        for visit in visits(root, &|kind| matches!(kind, "classDeclaration" | "objectDeclaration")) {
            classes.entry(name_of(visit.node)).or_default().push(visit.node);
            let holds = |node: &&&SyntaxNode| node.kind == "statements" || CLASS_LIKE.contains(&node.kind.as_str());
            if let Some(holder) = visit.ancestors.iter().rev().find(holds) {
                holders.insert(visit.node.span.start_offset(), *holder);
            }
        }
        let own = declarations_of_file(root)
            .filter(|d| d.kind == "classDeclaration")
            .map(|d| if package.is_empty() { name_of(d) } else { format!("{package}.{}", name_of(d)) })
            .collect();
        let aliases = declared(root, &["typeAlias"]);
        let functions = declared(root, &["functionDeclaration"]);
        Self { root, types, package, classes, holders, functions, aliases, own, imports: imports_of(root), stars: wildcard_imports(root) }
    }

    /// The signatures of the file that accept `args` among the members `name` of the classes
    /// `holders`; the constructors of a class named `name` count too.
    fn matching<'n>(holders: impl Iterator<Item = &'n SyntaxNode>, call: &Lookup<'_>) -> Vec<Signature> {
        let mut found = Vec::new();
        for declaration in holders.filter(|d| name_of(d) == call.name) {
            match declaration.kind.as_str() {
                "functionDeclaration" => found.push(function_signature(declaration)),
                _ => found.extend(constructors(declaration)),
            }
        }
        found.retain(|signature| signature.accepts(call.args));
        found
    }

    /// What `declarations` say the call reaches, if they say.
    pub(super) fn among<'n>(declarations: impl Iterator<Item = &'n SyntaxNode> + Clone, call: &Lookup<'_>) -> Option<Callee> {
        let found = Self::matching(declarations.clone(), call);
        if !found.is_empty() {
            return Some(Callee::Declared(found));
        }
        let mut declarations = declarations;
        let value = declarations.any(|d| match d.kind.as_str() {
            "propertyDeclaration" => declares_under(d, call.name),
            "objectDeclaration" => name_of(d) == call.name,
            _ => false,
        });
        value.then_some(Callee::Value)
    }

    /// The signatures that accept `args` among the members `name` of the class or object that the
    /// head of a member call names: `this`, or an object or companion of the file. `None` when the
    /// head is neither, or none of its own members fits.
    pub(super) fn members_called(&self, head: &SyntaxNode, name: &str, args: &Args, ancestors: &[&'a SyntaxNode]) -> Option<Vec<Signature>> {
        let head = operand(head);
        let classes: Vec<&SyntaxNode> = match head.kind.as_str() {
            "thisExpression" if text(head) == "this" => enclosing_class(ancestors).into_iter().collect(),
            "simpleIdentifier" if matches!(variable(head, ancestors).0, Variable::Absent) => {
                self.class_named(&text(head), ancestors).filter(|class| holds_statics(class)).into_iter().collect()
            }
            _ => Vec::new(),
        };
        let call = Lookup::new(name, args);
        let found = Self::matching(classes.into_iter().flat_map(members), &call);
        (!found.is_empty()).then_some(found)
    }

    /// The signatures that accept `args` among the members of the file's class that `target`
    /// declares.
    pub(super) fn members_of_target(&self, target: &CallTarget, args: &Args) -> Vec<Signature> {
        let declaring = target.declaring_type.as_ref().map(|t| t.name.clone()).unwrap_or_default();
        let simple = declaring.rsplit('.').next().unwrap_or_default();
        let classes = self.classes.get(simple).into_iter().flatten().copied();
        if target.name == "<init>" {
            let mut found: Vec<Signature> = classes.flat_map(constructors).collect();
            found.retain(|signature| signature.accepts(args));
            return found;
        }
        Self::matching(classes.flat_map(members), &Lookup::new(&target.name, args))
    }

    /// The signatures of the extensions `name` that the file declares.
    pub(super) fn extensions<'n>(&'n self, name: &'n str) -> impl Iterator<Item = Signature> + 'n {
        visits(self.root, &|kind| kind == "functionDeclaration")
            .into_iter()
            .filter(move |visit| name_of(visit.node) == name && !matches!(extension_receiver(visit.node), Extension::Not))
            .map(|visit| function_signature(visit.node))
    }

    /// Whether the file declares the top-level class of this full name.
    pub(super) fn declares_class(&self, full: &str) -> bool {
        self.own.contains(full)
    }

    /// Whether an explicit import gives the simple name to something outside the standard library.
    pub(super) fn imports_from_elsewhere(&self, name: &str) -> bool {
        self.imports.iter().any(|(simple, path)| simple == name && !path.starts_with("kotlin."))
    }

    /// Whether the name is a type of the standard library that the file neither declares nor
    /// imports from elsewhere.
    pub(super) fn is_standard_type(&self, name: &str) -> bool {
        STANDARD.contains(&name)
            && !self.classes.contains_key(name)
            && !self.aliases.contains(name)
            && !self.imports_from_elsewhere(name)
    }
}
