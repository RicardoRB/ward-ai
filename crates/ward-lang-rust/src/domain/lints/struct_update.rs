//! Struct literals and `Debug` impls read against the struct definitions of the same file: an update from a base value
//! that names every field, and a hand-written `Debug` that leaves a field out without saying so.
use super::derives::last_segment;
use super::structs::{Def, all, definitions, name_of};
use super::Found;
use crate::domain::trees::{child, children, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// A struct literal `Name { a: 1, b: 2, ..base }` that names every field of the struct of the file, so the base
/// supplies nothing.
pub(super) fn needless_update(root: &SyntaxNode) -> Vec<Found> {
    let defs = definitions(root);
    all(root, "structExprStruct")
        .into_iter()
        .filter_map(|literal| {
            let name = text(child(literal, "pathInExpression")?);
            let fields = child(literal, "structExprFields")?;
            let base = child(fields, "structBase")?;
            let def = defs.iter().find(|d| d.name == name)?;
            let written: BTreeSet<String> = children(fields, "structExprField").filter_map(name_of).collect();
            let all_named = !def.fields.is_empty() && def.fields.iter().all(|(field, _)| written.contains(field));
            let sealed = children(def.item, "outerAttribute").any(|a| text(a).contains("non_exhaustive"));
            (all_named && written.len() == def.fields.len() && !sealed)
                .then(|| child(base, "expression").map_or_else(|| Found::sure(base.span), |e| Found::sure(e.span)))
        })
        .collect()
}

/// A hand-written `Debug` impl of a struct of the file whose `fmt` builds a `debug_struct`, never calls
/// `finish_non_exhaustive`, and names fewer fields than the struct has.
pub(super) fn missing_fields_in_debug(root: &SyntaxNode) -> Vec<Found> {
    let defs = definitions(root);
    all(root, "traitImpl")
        .into_iter()
        .filter_map(|block| {
            let def = debug_target(block, &defs)?;
            let body = fmt_body(block)?;
            let named = named_fields(body, &def.name)?;
            let missing = def.fields.iter().any(|(field, kind)| !named.contains(field) && !kind.contains("PhantomData"));
            missing.then(|| Found::sure(block.span))
        })
        .collect()
}

/// The struct of the file that an `impl Debug for Name` is for.
fn debug_target<'a, 'd>(block: &SyntaxNode, defs: &'a [Def<'d>]) -> Option<&'a Def<'d>> {
    let implemented = last_segment(&text(child(block, "typePath")?));
    let on = last_segment(&text(child(block, "type_")?));
    (implemented == "Debug").then(|| defs.iter().find(|d| d.name == on)).flatten()
}

fn fmt_body(block: &SyntaxNode) -> Option<&SyntaxNode> {
    let method = children(block, "associatedItem")
        .filter_map(|m| child(m, "function_"))
        .find(|f| child(f, "identifier").is_some_and(|i| text(i) == "fmt"))?;
    child(method, "blockExpression")
}

/// The fields a `fmt` body names with `self.field` or `.field("name", ..)`, when the body builds a `debug_struct`,
/// reads a field of `self` directly, never calls `finish_non_exhaustive` and does not destructure the struct.
fn named_fields(body: &SyntaxNode, struct_name: &str) -> Option<BTreeSet<String>> {
    let written = text(body);
    let builds = written.contains(".debug_struct(") && !written.contains(".finish_non_exhaustive(");
    let destructures = written.contains("Self{") || written.contains(&format!("{struct_name}{{"));
    if !builds || destructures {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut direct = false;
    collect(body, &mut names, &mut direct);
    direct.then_some(names)
}

fn collect(node: &SyntaxNode, names: &mut BTreeSet<String>, direct: &mut bool) {
    if node.kind == "expression" {
        if let [target, dot, field] = node.children.as_slice()
            && dot.kind == "'.'"
            && field.kind == "identifier"
            && text(target) == "self"
        {
            names.insert(text(field));
            *direct = true;
        }
        if let Some(label) = field_label(node) {
            names.insert(label);
        }
    }
    node.children.iter().for_each(|c| collect(c, names, direct));
}

/// The name that a call `.field("name", value)` gives.
fn field_label(call: &SyntaxNode) -> Option<String> {
    let [_, dot, segment, open, params, _] = call.children.as_slice() else { return None };
    let named = dot.kind == "'.'" && open.kind == "'('" && text(segment) == "field";
    let first = child(params, "expression").filter(|_| named)?;
    text(first).strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).map(str::to_owned)
}
