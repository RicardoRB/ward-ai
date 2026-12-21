//! The types of the names that a match arm binds, read from the enums that the file declares.
//!
//! shortcut: only a tuple or struct variant of an enum of this file, with plain names for its fields, is typed; a name
//! bound anywhere else (a variant of `std`, a `Some`, a slice, `ref`, `@`) has no known type, so the arm has none; upgrade
//! with the binding types of the facts when arms over library enums are worth comparing.
use crate::domain::trees::{all, child, children, find, name, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The types of what an arm binds, by name.
pub(super) type BindingTypes = BTreeMap<String, String>;

/// The fields of the variants that the file declares: the variant name, then its fields by position or by name.
pub(super) struct Variants {
    by_name: BTreeMap<String, Vec<Variant>>,
}

struct Variant {
    enumeration: String,
    fields: Vec<(String, String)>,
}

impl Variants {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut by_name: BTreeMap<String, Vec<Variant>> = BTreeMap::new();
        for enumeration in all(root, "enumeration") {
            let Some(owner) = child(enumeration, "identifier").map(name) else { continue };
            for item in all(enumeration, "enumItem") {
                let Some(variant) = child(item, "identifier").map(name) else { continue };
                by_name.entry(variant).or_default().push(Variant { enumeration: owner.clone(), fields: fields_of(item) });
            }
        }
        Self { by_name }
    }

    /// The variant that `path` names: a unique one, or the one of the enum that the path's second last name gives.
    fn named(&self, path: &SyntaxNode) -> Option<&Variant> {
        let names: Vec<String> = all(path, "pathIdentSegment").into_iter().map(text).collect();
        let (last, rest) = names.split_last()?;
        let candidates = self.by_name.get(last)?;
        match (rest.last(), candidates.as_slice()) {
            (Some(owner), many) => many.iter().find(|v| &v.enumeration == owner),
            (None, [only]) => Some(only),
            (None, _) => None,
        }
    }
}

/// The fields of a variant: `("0", type)` for a tuple variant, `(name, type)` for a struct variant.
fn fields_of(item: &SyntaxNode) -> Vec<(String, String)> {
    let tuple = all(item, "tupleField").into_iter().enumerate().filter_map(|(at, field)| Some((at.to_string(), text(child(field, "type_")?))));
    let named = all(item, "structField").into_iter().filter_map(|field| Some((child(field, "identifier").map(name)?, text(child(field, "type_")?))));
    tuple.chain(named).collect()
}

/// The types of the names that the arm's pattern binds, or `None` when one of them has no known type.
pub(super) fn binding_types(pattern: &SyntaxNode, variants: &Variants) -> Option<BindingTypes> {
    let mut types = BindingTypes::new();
    for alternative in children(pattern, "patternNoTopAlt") {
        collect(alternative, variants, &mut types)?;
    }
    Some(types)
}

fn collect(node: &SyntaxNode, variants: &Variants, types: &mut BindingTypes) -> Option<()> {
    match node.kind.as_str() {
        "identifierPattern" => bare_name(node).map_or(Some(()), |_| None),
        "tupleStructPattern" => tuple_variant(node, variants, types),
        "structPattern" => struct_variant(node, variants, types),
        "rangePattern" | "literalPattern" | "pathPattern" | "wildcardPattern" => Some(()),
        _ => node.children.iter().try_for_each(|c| collect(c, variants, types)),
    }
}

/// The name an `identifierPattern` binds, when it binds one: a lowercase or underscore name, not a constant or unit variant.
fn bare_name(node: &SyntaxNode) -> Option<String> {
    let spelled = name(child(node, "identifier")?);
    spelled.starts_with(|c: char| c.is_lowercase() || c == '_').then_some(spelled)
}

fn tuple_variant(node: &SyntaxNode, variants: &Variants, types: &mut BindingTypes) -> Option<()> {
    let variant = variants.named(child(node, "pathInExpression")?);
    let items = child(node, "tupleStructItems").map(|items| children(items, "pattern").collect::<Vec<_>>()).unwrap_or_default();
    items.into_iter().enumerate().try_for_each(|(at, item)| {
        let known = variant.and_then(|v| v.fields.iter().find(|(field, _)| *field == at.to_string()));
        field_pattern(item, known.map(|(_, ty)| ty.as_str()), variants, types)
    })
}

fn struct_variant(node: &SyntaxNode, variants: &Variants, types: &mut BindingTypes) -> Option<()> {
    let variant = variants.named(child(node, "pathInExpression")?);
    for field in all(node, "structPatternField") {
        let field_name = name(child(field, "identifier")?);
        let known = variant.and_then(|v| v.fields.iter().find(|(declared, _)| *declared == field_name)).map(|(_, ty)| ty.as_str());
        match find(field, "pattern") {
            Some(pattern) => field_pattern(pattern, known, variants, types)?,
            None => bind(&field_name, known, types)?,
        }
    }
    Some(())
}

/// One field's pattern: a plain name takes the declared type of the field, anything else is read as a pattern of its own.
fn field_pattern(pattern: &SyntaxNode, declared: Option<&str>, variants: &Variants, types: &mut BindingTypes) -> Option<()> {
    let plain = find(pattern, "identifierPattern").filter(|binding| text(binding) == text(pattern));
    match plain.and_then(bare_name) {
        Some(bound) => bind(&bound, declared, types),
        None => collect(pattern, variants, types),
    }
}

fn bind(bound: &str, declared: Option<&str>, types: &mut BindingTypes) -> Option<()> {
    types.insert(bound.to_owned(), declared?.to_owned());
    Some(())
}
