//! Struct and enum definitions of one file read against the code that builds, names or accesses them: constructors
//! in another field order, getters that return another field, field and variant names that repeat a word.
use std::collections::BTreeSet;
use super::derives::{derived, last_segment};
use super::Found;
use crate::domain::trees::{child, children, find, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The fewest field names that share a first or last word.
const MIN_NAMES_WITH_SHARED_WORD: usize = 3;

/// A struct with named fields, or a unit struct, defined in the file.
pub(super) struct Def<'a> {
    pub(super) name: String,
    pub(super) item: &'a SyntaxNode,
    derives: Vec<String>,
    unit: bool,
    /// The fields in declaration order with the text of their types.
    pub(super) fields: Vec<(String, String)>,
    /// The types of those fields, in the same order.
    types: Vec<&'a SyntaxNode>,
}

/// Every node of `kind` at or below `node`, in source order.
fn nodes<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|c| nodes(c, kind, found));
}

pub(super) fn all<'a>(root: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    nodes(root, kind, &mut found);
    found
}

pub(super) fn name_of(node: &SyntaxNode) -> Option<String> {
    child(node, "identifier").map(text)
}

fn field_list(fields: &SyntaxNode) -> Vec<(String, String)> {
    children(fields, "structField")
        .filter_map(|f| Some((name_of(f)?, child(f, "type_").map(text)?)))
        .collect()
}

/// The names of the structs, enums and unions the file declares.
pub(super) fn declared_types(root: &SyntaxNode) -> BTreeSet<String> {
    ["structStruct", "tupleStruct", "enumeration", "union_"].iter().flat_map(|kind| all(root, kind)).filter_map(name_of).collect()
}

/// The structs of the file whose name no other struct of the file shares.
pub(super) fn definitions(root: &SyntaxNode) -> Vec<Def<'_>> {
    let defs: Vec<Def> = all(root, "item")
        .into_iter()
        .filter_map(|item| {
            let definition = child(child(item, "visItem")?, "struct_")?;
            let shape = child(definition, "structStruct")?;
            let name = name_of(shape)?;
            let fields = child(shape, "structFields").map(field_list).unwrap_or_default();
            let unit = child(shape, "structFields").is_none() && child(shape, "'{'").is_none();
            let types = child(shape, "structFields")
                .map(|fields| children(fields, "structField").filter_map(|f| child(f, "type_")).collect())
                .unwrap_or_default();
            Some(Def { name, item, derives: derived(item), unit, fields, types })
        })
        .collect();
    defs.iter()
        .filter(|d| defs.iter().filter(|o| o.name == d.name).count() == 1)
        .map(|d| Def { name: d.name.clone(), item: d.item, derives: d.derives.clone(), unit: d.unit, fields: d.fields.clone(), types: d.types.clone() })
        .collect()
}

/// A struct literal whose fields are all written as bare names, in a different order than the definition.
pub(crate) fn inconsistent_struct_constructor(root: &SyntaxNode) -> Vec<Found> {
    let defs = definitions(root);
    all(root, "structExprStruct")
        .into_iter()
        .filter_map(|literal| {
            let name = last_segment(&text(child(literal, "pathInExpression")?));
            let fields = child(literal, "structExprFields")?;
            let written: Vec<_> = children(fields, "structExprField").collect();
            let bare = written.iter().all(|f| f.children.len() == 1);
            let names: Vec<String> = written.iter().filter_map(|f| name_of(f)).collect();
            let def = defs.iter().find(|d| d.name == name)?;
            let declared: Vec<&str> = def.fields.iter().map(|(n, _)| n.as_str()).collect();
            let permuted = names.len() == declared.len() && names.iter().all(|n| declared.contains(&n.as_str()));
            let in_order = names.iter().map(String::as_str).eq(declared.iter().copied());
            (bare && permuted && !in_order).then(|| Found::sure(literal.span))
        })
        .collect()
}

/// `Name::default()` for a unit struct of the file that derives `Default`.
pub(crate) fn default_constructed_unit_structs(root: &SyntaxNode) -> Vec<Found> {
    let defs = definitions(root);
    let units: Vec<String> =
        defs.iter().filter(|d| d.unit && d.derives.iter().any(|x| x == "Default")).map(|d| d.name.clone()).collect();
    all(root, "expression")
        .into_iter()
        .filter(|call| {
            let [callee, open, close] = call.children.as_slice() else { return false };
            open.kind == "'('"
                && close.kind == "')'"
                && callee.kind == "expression"
                && units.iter().any(|unit| text(callee) == format!("{unit}::default"))
        })
        .map(|call| Found::sure(call.span))
        .collect()
}

const NOT_SEND: [&str; 5] = ["Rc", "NonNull", "MutexGuard", "RwLockReadGuard", "RwLockWriteGuard"];

/// Whether the type names, anywhere in it, one of the `NOT_SEND` types with arguments.
fn not_send(ty: &SyntaxNode) -> bool {
    let named = ty.kind == "typePathSegment"
        && find(ty, "genericArgs").is_some()
        && child(ty, "pathIdentSegment").is_some_and(|name| NOT_SEND.contains(&text(name).as_str()));
    named || ty.children.iter().any(not_send)
}

/// Whether a value of the type holds a value of `parameter` itself: not behind a pointer, a reference or a function,
/// and not through a struct of the file that holds none of its own parameters so.
fn holds_by_value<'a>(ty: &'a SyntaxNode, parameter: &str, defs: &[Def<'a>], seen: &mut BTreeSet<String>) -> bool {
    if matches!(ty.kind.as_str(), "rawPointerType" | "referenceType" | "bareFunctionType" | "typePathFn") {
        return false;
    }
    if ty.kind == "typePathSegment" {
        let name = child(ty, "pathIdentSegment").map(text).unwrap_or_default();
        if name == parameter {
            return true;
        }
        if matches!(name.as_str(), "PhantomData" | "AtomicPtr") || child(ty, "typePathFn").is_some() {
            return false;
        }
        if let Some(def) = defs.iter().find(|d| d.name == name)
            && !holds_a_parameter(def, defs, seen)
        {
            return false;
        }
    }
    ty.children.iter().any(|c| holds_by_value(c, parameter, defs, seen))
}

/// Whether the struct holds one of its type parameters by value. A struct already asked about counts as not.
fn holds_a_parameter<'a>(def: &Def<'a>, defs: &[Def<'a>], seen: &mut BTreeSet<String>) -> bool {
    if !seen.insert(def.name.clone()) {
        return false;
    }
    let own: Vec<String> = all(def.item, "typeParam").iter().filter_map(|p| child(p, "identifier").map(text)).collect();
    let held = own.iter().any(|p| def.types.iter().any(|ty| holds_by_value(ty, p, defs, seen)));
    seen.remove(&def.name);
    held
}

/// The type parameters of the impl that nothing says anything about: no bound but `?Sized`, `Copy` or a lifetime, and
/// no `where` clause that names them.
fn unbounded(block: &SyntaxNode) -> Vec<String> {
    let clauses: Vec<String> = all(block, "typeBoundWhereClauseItem").into_iter().map(text).collect();
    let named = |name: &str| {
        clauses.iter().any(|clause| clause.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == name))
    };
    all(block, "typeParam")
        .into_iter()
        .filter(|parameter| child(parameter, "typeParamBounds").is_none_or(says_nothing))
        .filter_map(|parameter| child(parameter, "identifier").map(text))
        .filter(|name| !named(name))
        .collect()
}

fn says_nothing(bounds: &SyntaxNode) -> bool {
    text(bounds).split('+').all(|bound| {
        bound.is_empty() || bound.starts_with('\'') || bound == "?Sized" || last_segment(bound) == "Copy"
    })
}

/// An `unsafe impl Send` for a struct of the file that holds a field of a type that is not `Send`. A raw pointer is
/// expected in such a type, which is what the impl is written for.
pub(crate) fn non_send_fields_in_send_ty(root: &SyntaxNode) -> Vec<Found> {
    let defs = definitions(root);
    all(root, "traitImpl")
        .into_iter()
        .filter_map(|block| {
            let unsafe_impl = child(block, "'unsafe'").is_some();
            let sends = child(block, "typePath").is_some_and(|p| last_segment(&text(p)) == "Send");
            let on = last_segment(&text(child(block, "type_")?));
            let def = defs.iter().find(|d| d.name == on)?;
            let free = unbounded(block);
            let unsound = def.types.iter().any(|ty| not_send(ty) || free.iter().any(|p| holds_by_value(ty, p, &defs, &mut BTreeSet::new())));
            (unsafe_impl && sends && unsound).then(|| Found::unsure(block.span))
        })
        .collect()
}

/// A getter `fn a(&self) -> &T { &self.b }` of a struct that has a field `a` and a different field `b`.
pub(crate) fn misnamed_getters(root: &SyntaxNode) -> Vec<Found> {
    let defs = definitions(root);
    all(root, "inherentImpl")
        .into_iter()
        .filter_map(|block| {
            let on = last_segment(&text(child(block, "type_")?));
            Some((block, defs.iter().find(|d| d.name == on)?))
        })
        .flat_map(|(block, def)| {
            children(block, "associatedItem").filter_map(|m| child(m, "function_")).filter(|f| misnamed(f, def)).map(|f| Found::sure(f.span)).collect::<Vec<_>>()
        })
        .collect()
}

fn misnamed(function: &SyntaxNode, def: &Def) -> bool {
    let Some(method) = name_of(function) else { return false };
    let Some(body) = child(function, "blockExpression").map(text) else { return false };
    let parameters = child(function, "functionParameters");
    let receiver = parameters.map(text).unwrap_or_default();
    let (field, base) = match receiver.as_str() {
        "&self" => (body.strip_prefix("{&self.").or_else(|| body.strip_prefix("{self.")), method.as_str()),
        "&mutself" => (body.strip_prefix("{&mutself."), method.strip_suffix("_mut").unwrap_or(&method)),
        _ => return false,
    };
    let Some(field) = field.and_then(|f| f.strip_suffix('}')) else { return false };
    let has = |n: &str| def.fields.iter().any(|(f, _)| f == n);
    is_name(field) && field != base && has(field) && has(base)
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Whether the words before the module name say a conversion, such as `to` or `try_from`.
fn converts_to(prefix: &[String]) -> bool {
    match prefix {
        [one] => matches!(one.as_str(), "to" | "as" | "into" | "from"),
        [first, second] => first == "try" && matches!(second.as_str(), "into" | "from"),
        _ => false,
    }
}

/// The words of a snake case or camel case name, in lower case.
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in name.split('_').filter(|p| !p.is_empty()) {
        let mut word = String::new();
        for c in part.chars() {
            if c.is_uppercase() && !word.is_empty() && !word.chars().all(char::is_uppercase) {
                out.push(std::mem::take(&mut word));
            }
            word.extend(c.to_lowercase());
        }
        out.push(word);
    }
    out
}

/// The first word, or the last, that every one of `names` begins or ends with, when there are at least three names.
fn shared_word(names: &[Vec<String>]) -> bool {
    if names.len() < MIN_NAMES_WITH_SHARED_WORD || names.iter().any(|n| n.len() < 2) {
        return false;
    }
    let first = names.iter().all(|n| n[0] == names[0][0]);
    let last = names.iter().all(|n| n.last() == names[0].last());
    first || last
}

/// A struct whose fields all begin or end with one word, or a field that repeats the name of its struct.
pub(crate) fn struct_field_names(root: &SyntaxNode) -> Vec<Found> {
    definitions(root)
        .iter()
        .filter(|def| {
            let names: Vec<Vec<String>> = def.fields.iter().map(|(n, _)| words(n)).collect();
            let own = words(&def.name);
            let repeats = |w: &Vec<String>| {
                w.len() > own.len() && (w.starts_with(&own) || w.ends_with(&own))
            };
            shared_word(&names) || names.iter().any(repeats)
        })
        .map(|def| Found::sure(def.item.span))
        .collect()
}

/// An enum whose variants all begin or end with one word, or a variant that repeats the name of its enum. A `pub` enum
/// is left out: renaming its variants breaks the crates that use it, which is the cost the lint's default avoids.
pub(crate) fn enum_variant_names(root: &SyntaxNode) -> Vec<Found> {
    all(root, "visItem")
        .into_iter()
        .filter(|item| child(item, "visibility").is_none_or(|v| text(v) != "pub"))
        .filter_map(|item| child(item, "enumeration"))
        .filter(|definition| {
            let own = name_of(definition).map(|n| words(&n)).unwrap_or_default();
            let variants: Vec<Vec<String>> = find(definition, "enumItems")
                .map(|items| children(items, "enumItem").filter_map(name_of).map(|n| words(&n)).collect())
                .unwrap_or_default();
            let repeats = |w: &Vec<String>| w.len() > own.len() && (w.starts_with(&own) || w.ends_with(&own));
            shared_word(&variants) || variants.iter().any(repeats)
        })
        .map(|definition| Found::sure(definition.span))
        .collect()
}

/// A public item of an inline module whose name begins or ends with the name of the module.
pub(crate) fn module_name_repetitions(root: &SyntaxNode) -> Vec<Found> {
    const KINDS: [&str; 6] = ["struct_", "enumeration", "trait_", "function_", "typeAlias", "union_"];
    all(root, "module")
        .into_iter()
        .flat_map(|module| {
            let own = name_of(module).map(|n| words(&n)).unwrap_or_default();
            children(module, "item")
                .filter_map(|item| child(item, "visItem"))
                .filter(|visible| child(visible, "visibility").is_some_and(|v| text(v) == "pub"))
                .filter_map(|visible| KINDS.iter().find_map(|k| child(visible, k)).map(|definition| (visible, definition)))
                .filter(|(_, definition)| {
                    let item = words(&find(definition, "identifier").map(text).unwrap_or_default());
                    let longer = !own.is_empty() && item.len() > own.len();
                    longer && (item.starts_with(&own) || item.ends_with(&own) && !converts_to(&item[..item.len() - own.len()]))
                })
                .map(|(visible, _)| Found::sure(visible.span))
                .collect::<Vec<_>>()
        })
        .collect()
}
