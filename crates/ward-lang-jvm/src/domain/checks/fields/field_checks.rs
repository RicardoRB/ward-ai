//! Checks over how the members of a class use its fields.
use crate::domain::tree_shapes::MEMBER_ACCESS_PARTS;
use crate::domain::checks::field_accesses::{
    Access, Field, FieldAccesses, Initializer, MemberKind, Use, lombok_annotations, writes_fields,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// What the field-access check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A private field that is read and never written.
    Unwritten,
    /// A private field that is read and only ever holds null.
    NullOnly,
    /// A member of a private, never written field is selected.
    Dereferenced,
    /// A constructor reads a field before it writes it.
    UninitializedRead,
    /// A local variable has the name of a field that is never written.
    LocalMasks,
}

impl Mode {
    /// The mode a rule names.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "unwritten" => Some(Self::Unwritten),
            "null-only" => Some(Self::NullOnly),
            "dereferenced" => Some(Self::Dereferenced),
            "uninitialized-read" => Some(Self::UninitializedRead),
            "local-masks" => Some(Self::LocalMasks),
            _ => None,
        }
    }
}

const OUTER_TYPES: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];

fn eligible(field: &Field<'_>) -> bool {
    field.is_private && !field.annotated
}

fn never_written(field: &Field<'_>, accesses: &FieldAccesses<'_>) -> bool {
    eligible(field)
        && !field.initializer.is_set()
        && accesses
            .accesses_to(&field.name)
            .iter()
            .all(|a| a.usage == Use::Read)
}

fn reads<'b, 'a>(field: &Field<'_>, accesses: &'b FieldAccesses<'a>) -> Vec<&'b Access<'a>> {
    accesses
        .accesses_to(&field.name)
        .into_iter()
        .filter(|a| a.usage == Use::Read)
        .collect()
}

fn unwritten(accesses: &FieldAccesses<'_>) -> Vec<Hit> {
    accesses
        .fields
        .iter()
        .filter(|f| never_written(f, accesses) && !reads(f, accesses).is_empty())
        .map(|f| Hit::with(f.declarator.span, f.name.clone()))
        .collect()
}

fn null_only(accesses: &FieldAccesses<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for field in &accesses.fields {
        let uses = accesses.accesses_to(&field.name);
        let writes_value = uses.iter().any(|u| u.usage == Use::Write)
            || field.initializer == Initializer::Value;
        let writes_null =
            (field.initializer == Initializer::Null) || uses.iter().any(|u| u.usage == Use::WriteNull);
        if eligible(field) && writes_null && !writes_value && !reads(field, accesses).is_empty() {
            hits.push(Hit::with(field.declarator.span, field.name.clone()));
        }
    }
    hits
}

fn dereferenced(accesses: &FieldAccesses<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for field in accesses
        .fields
        .iter()
        .filter(|f| never_written(f, accesses))
    {
        hits.extend(
            reads(field, accesses)
                .into_iter()
                .filter(|a| a.dereferenced)
                .map(|a| Hit::with(a.node.span, field.name.clone())),
        );
    }
    hits
}

fn set_up_by_blocks(accesses: &FieldAccesses<'_>) -> BTreeSet<String> {
    accesses
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Initializer)
        .flat_map(|m| m.accesses.iter())
        .filter(|a| a.usage != Use::Read)
        .map(|a| a.field.clone())
        .collect()
}

fn candidates(accesses: &FieldAccesses<'_>) -> BTreeSet<String> {
    let set_up = set_up_by_blocks(accesses);
    accesses
        .fields
        .iter()
        .filter(|f| !f.initializer.is_set() && !f.is_static && !f.annotated && !set_up.contains(&f.name))
        .map(|f| f.name.clone())
        .collect()
}

fn first_reads(accesses: &[Access<'_>], candidates: &BTreeSet<String>) -> Vec<Hit> {
    let mut seen = BTreeSet::new();
    let mut hits = Vec::new();
    for access in accesses {
        if !access.deferred
            && candidates.contains(&access.field)
            && seen.insert(access.field.clone())
            && access.usage == Use::Read
        {
            hits.push(Hit::with(access.node.span, access.field.clone()));
        }
    }
    hits
}

fn uninitialized_reads(accesses: &FieldAccesses<'_>) -> Vec<Hit> {
    let names = candidates(accesses);
    accesses
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Constructor)
        .flat_map(|m| first_reads(&m.accesses, &names))
        .collect()
}

fn local_masks(type_node: &SyntaxNode, accesses: &FieldAccesses<'_>) -> Vec<Hit> {
    let unwritten: BTreeSet<&str> = accesses
        .fields
        .iter()
        .filter(|f| !f.initializer.is_set() && !f.annotated)
        .filter(|f| {
            accesses
                .accesses_to(&f.name)
                .iter()
                .all(|a| a.usage == Use::Read)
        })
        .map(|f| f.name.as_str())
        .collect();
    all_descendants(type_node)
        .into_iter()
        .filter(|n| n.kind == "localVariableDeclaration")
        .flat_map(all_descendants)
        .filter(|n| n.kind == "variableDeclarator")
        .filter_map(|declarator| {
            let name = all_descendants(declarator)
                .into_iter()
                .find(|n| n.kind == "variableDeclaratorId")
                .map(text)?;
            unwritten
                .contains(name.as_str())
                .then(|| Hit::with(declarator.span, name))
        })
        .collect()
}

/// The fields a class's own members use wrongly, by mode.
pub fn field_access(mode: Mode) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let scope = visit
                .ancestors
                .iter()
                .find(|a| OUTER_TYPES.contains(&a.kind.as_str()))
                .copied()
                .unwrap_or(visit.node);
            let accesses = FieldAccesses::of(visit.node).with_outside_writes(scope, visit.node);
            // Lombok may write the fields, so a field that no code writes is not judged.
            if mode != Mode::LocalMasks && writes_fields(&lombok_annotations(&visit)) {
                continue;
            }
            hits.extend(match mode {
                Mode::Unwritten => unwritten(&accesses),
                Mode::NullOnly => null_only(&accesses),
                Mode::Dereferenced => dereferenced(&accesses),
                Mode::UninitializedRead => uninitialized_reads(&accesses),
                Mode::LocalMasks => local_masks(visit.node, &accesses),
            });
        }
        hits
    })
}

fn lock_of(statement: &SyntaxNode) -> String {
    let written = statement
        .children
        .iter()
        .find(|c| c.kind == "expression")
        .map(text)
        .unwrap_or_default();
    written
        .strip_prefix("this.")
        .map_or(written.clone(), str::to_owned)
}

fn assigns(written: &str, lock: &str) -> bool {
    let rest = written.strip_prefix("this.").unwrap_or(written);
    let Some(after) = rest.strip_prefix(lock) else {
        return false;
    };
    after.starts_with("++")
        || after.starts_with("--")
        || after
            .strip_prefix('=')
            .is_some_and(|tail| !tail.is_empty() && !tail.starts_with('='))
}

fn assigns_inside(statement: &SyntaxNode, lock: &str) -> bool {
    all_descendants(statement)
        .into_iter()
        .filter(|n| n.kind == "expression")
        .any(|n| assigns(&text(n), lock))
}

fn synchronized_hits(class: &SyntaxNode, guarding_only: bool) -> Vec<Hit> {
    let accesses = FieldAccesses::of(class);
    all_descendants(class)
        .into_iter()
        .filter(|n| n.kind == "statement" && n.children.iter().any(|c| c.kind == "'synchronized'"))
        .filter_map(|statement| {
            let lock = lock_of(statement);
            let is_field = accesses.fields.iter().any(|f| f.name == lock);
            let updated = is_field
                && accesses
                    .members
                    .iter()
                    .filter(|m| m.kind != MemberKind::Constructor)
                    .flat_map(|m| m.accesses.iter())
                    .any(|a| a.field == lock && a.usage != Use::Read);
            (updated && (!guarding_only || assigns_inside(statement, &lock)))
                .then(|| Hit::with(statement.span, lock))
        })
        .collect()
}

/// A `synchronized` statement whose lock is a field some member other than a constructor assigns.
pub fn synchronized_on_updated_field(guarding_only: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|visit| synchronized_hits(visit.node, guarding_only))
            .collect()
    })
}

fn name_of(node: &SyntaxNode) -> Option<String> {
    node.children
        .iter()
        .find(|c| c.kind == "identifier")
        .map(text)
}

fn simple_name(written: &str) -> String {
    let erased = written.split('<').next().unwrap_or(written);
    erased.rsplit('.').next().unwrap_or(erased).to_owned()
}

fn extended(class: &SyntaxNode) -> Option<String> {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'extends'" && pair[1].kind == "typeType")
        .map(|pair| simple_name(&text(&pair[1])))
}

fn call_on_this(node: &SyntaxNode) -> Option<String> {
    let parts = &node.children;
    let bare = parts.len() == 1 && parts[0].kind == "methodCall";
    let on_this = parts.len() == MEMBER_ACCESS_PARTS && text(&parts[0]) == "this" && parts[2].kind == "methodCall";
    (bare || on_this)
        .then(|| name_of(&parts[parts.len() - 1]))
        .flatten()
}

fn constructor_calls(class: &SyntaxNode) -> BTreeSet<String> {
    let Some(body) = members::body(class) else {
        return BTreeSet::new();
    };
    members::members(body)
        .into_iter()
        .flat_map(all_descendants)
        .filter(|n| n.kind == members::CONSTRUCTOR)
        .flat_map(all_descendants)
        .filter(|n| n.kind == "expression")
        .filter_map(call_on_this)
        .collect()
}

fn super_reads(class: &SyntaxNode, called: &BTreeSet<String>) -> Vec<Hit> {
    let accesses = FieldAccesses::of(class);
    let names = candidates(&accesses);
    accesses
        .members
        .iter()
        .filter(|m| called.contains(&m.name))
        .flat_map(|m| first_reads(&m.accesses, &names))
        .collect()
}

/// A method of a subclass that reads a field before writing it while the superclass constructor
/// of the same file calls it.
pub fn super_constructor_read() -> FindBoxed {
    Box::new(|root, _| {
        let classes: Vec<&SyntaxNode> = visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .map(|v| v.node)
            .collect();
        let mut by_name: BTreeMap<String, &SyntaxNode> = BTreeMap::new();
        for class in &classes {
            if let Some(name) = name_of(class) {
                by_name.entry(name).or_insert(class);
            }
        }
        let mut hits = Vec::new();
        for class in &classes {
            let parent = extended(class).and_then(|name| by_name.get(&name).copied());
            if let Some(parent) = parent.filter(|p| !std::ptr::eq(*p, *class)) {
                let called = constructor_calls(parent);
                if !called.is_empty() {
                    hits.extend(super_reads(class, &called));
                }
            }
        }
        hits
    })
}
