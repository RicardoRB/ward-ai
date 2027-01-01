//! What a Kotlin file declares and imports, which a call without a receiver may reach from where
//! it stands.
use super::callee::{Args, Signature, constructors, function_signature, name_of};
use super::tables::Table;
use super::scopes::{
    CLASS_LIKE, Extension, declarations_of_file, enclosing_class, extension_receiver, holds_statics, imports_of,
    package_of, wildcard_imports,
};
use super::variables::{Variable, variable};
use super::{declared, operand};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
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
    /// The declarations of the scopes that a call has asked, by the address of the scope.
    pub(super) tables: RefCell<HashMap<usize, Rc<Table<'a>>>>,
    /// The signatures of the extensions of the file by name.
    extensions: OnceCell<HashMap<String, Vec<Signature>>>,
}

/// The call that is looked up.
pub(super) struct Lookup<'n> {
    pub(super) name: &'n str,
    pub(super) args: &'n Args,
    /// Whether a written extension receiver that nothing describes is taken to lack the name.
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
        Self { root, types, package, classes, holders, functions, aliases, own, imports: imports_of(root), stars: wildcard_imports(root), tables: RefCell::default(), extensions: OnceCell::new() }
    }

    /// The signatures that accept `args` among the members `name` of the class or object that the
    /// head of a member call names: `this`, or an object or companion of the file. `None` when the
    /// head is neither, or none of its own members fits.
    pub(super) fn members_called(&self, head: &SyntaxNode, name: &str, args: &Args, ancestors: &[&'a SyntaxNode]) -> Option<Vec<Signature>> {
        let head = operand(head);
        let classes: Vec<&SyntaxNode> = match head.kind.as_str() {
            "thisExpression" if text(head) == "this" => enclosing_class(ancestors).into_iter().collect(),
            "simpleIdentifier" if matches!(variable(self, head, ancestors).0, Variable::Absent) => {
                self.class_named(&text(head), ancestors).filter(|class| holds_statics(class)).into_iter().collect()
            }
            _ => Vec::new(),
        };
        let call = Lookup::new(name, args);
        let found = self.matching_members(classes.into_iter(), &call);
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
        self.matching_members(classes, &Lookup::new(&target.name, args))
    }

    /// The signatures of the extensions `name` that the file declares.
    pub(super) fn extensions(&self, name: &str) -> impl Iterator<Item = &Signature> {
        let all = self.extensions.get_or_init(|| {
            let mut named: HashMap<String, Vec<Signature>> = HashMap::new();
            for visit in visits(self.root, &|kind| kind == "functionDeclaration") {
                if !matches!(extension_receiver(visit.node), Extension::Not) {
                    named.entry(name_of(visit.node)).or_default().push(function_signature(visit.node));
                }
            }
            named
        });
        all.get(name).into_iter().flatten()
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
