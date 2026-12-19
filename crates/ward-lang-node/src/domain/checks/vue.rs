//! The checks of Vue single-file components: the keys of the options object (Options API) and
//! the order of the compiler macros of a `<script setup>` block. They read only `.vue` files,
//! whose script blocks the gate reads where they stand.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves, visits};

const PROPERTY: &str = "propertyAssignment";
const OBJECT: &str = "objectLiteral";
const METHOD: &str = "generatorMethod";
const BODY: &str = "functionBody";

/// The compiler macros, in the order a component declares the three that have one.
const ORDERED_MACROS: [&str; 3] = ["defineModel", "defineProps", "defineEmits"];
const OTHER_MACROS: [&str; 3] = ["defineOptions", "defineSlots", "defineExpose"];

fn is_component_file(unit: &SourceUnit) -> bool {
    unit.path().to_ascii_lowercase().ends_with(".vue")
}

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

/// The written text of a name token, without the quotes of a string.
fn name_text(node: &SyntaxNode) -> String {
    let joined: String = leaves(node).into_iter().map(leaf_text).collect();
    joined.trim_matches(['\'', '"']).to_owned()
}

/// The key of a property of an object literal and the node to report it at; none for a spread
/// and for a computed key, whose name is not written.
fn key_of(property: &SyntaxNode) -> Option<(String, Span)> {
    let named = child(property, "propertyName")
        .or_else(|| child(property, METHOD).and_then(|method| child(method, "propertyName")))
        .or_else(|| child(property, "identifierOrKeyWord"))
        .or_else(|| shorthand(property))?;
    let written = leaves(named);
    (written.first().is_some_and(|first| leaf_text(first) != "[")).then(|| (name_text(named), named.span))
}

/// The name of a JavaScript shorthand property, `{ name }`, which is a lone identifier expression.
fn shorthand(property: &SyntaxNode) -> Option<&SyntaxNode> {
    let [only] = property.children.as_slice() else {
        return None;
    };
    (only.kind == "singleExpression").then(|| child(only, "identifier")).flatten()
}

fn keys_of_object(object: &SyntaxNode) -> Vec<(String, Span)> {
    object.children.iter().filter(|part| part.kind == PROPERTY).filter_map(key_of).collect()
}

fn keys_of_array(array: &SyntaxNode) -> Vec<(String, Span)> {
    let mut found = Vec::new();
    for item in visits(array, &|kind| kind == "StringLiteral") {
        found.push((name_text(item.node), item.node.span));
    }
    found
}

/// The first returned object of a function body, without the functions nested in it.
fn returned_object(node: &SyntaxNode) -> Option<&SyntaxNode> {
    for part in &node.children {
        match part.kind.as_str() {
            "returnStatement" => return first_object(part),
            "anonymousFunction" | "arrowFunctionDeclaration" | METHOD | "classTail" => {}
            _ => {
                if let Some(found) = returned_object(part) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// The object literal a value is, or that a function value returns.
fn first_object(value: &SyntaxNode) -> Option<&SyntaxNode> {
    match value.kind.as_str() {
        OBJECT => Some(value),
        BODY => returned_object(value),
        "singleExpression" | "expressionSequence" | METHOD | "anonymousFunction" | "arrowFunctionDeclaration" | "arrowFunctionBody" | "returnStatement" => {
            value.children.iter().find_map(first_object)
        }
        _ => None,
    }
}

/// The option of a component: the keys it declares.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Props,
    Data,
    Computed,
    Methods,
    Setup,
}

const OPTIONS: [(&str, Section); 5] = [
    ("props", Section::Props),
    ("data", Section::Data),
    ("computed", Section::Computed),
    ("methods", Section::Methods),
    ("setup", Section::Setup),
];

fn keys_of_option(property: &SyntaxNode, option: Section) -> Vec<(String, Span)> {
    let value = property.children.iter().find(|part| part.kind == "singleExpression" || part.kind == METHOD || part.kind == BODY);
    let Some(value) = value else {
        return Vec::new();
    };
    match option {
        Section::Props => value
            .children
            .iter()
            .find_map(|inner| (inner.kind == "arrayLiteral").then(|| keys_of_array(inner)).or_else(|| (inner.kind == OBJECT).then(|| keys_of_object(inner))))
            .unwrap_or_default(),
        Section::Computed | Section::Methods => value.children.iter().find(|inner| inner.kind == OBJECT).map(keys_of_object).unwrap_or_default(),
        Section::Data | Section::Setup => first_object(value).map(keys_of_object).unwrap_or_default(),
    }
}

/// The keys a component declares, by option, in the order the options are written.
fn declared_keys(component: &SyntaxNode) -> Vec<(Section, String, Span)> {
    let mut found = Vec::new();
    for property in component.children.iter().filter(|part| part.kind == PROPERTY) {
        let Some((name, _)) = key_of(property) else {
            continue;
        };
        let Some((_, option)) = OPTIONS.iter().find(|(written, _)| *written == name) else {
            continue;
        };
        for (key, span) in keys_of_option(property, *option) {
            found.push((*option, key, span));
        }
    }
    found
}

/// The options objects of a file: the object that is exported by default, or the argument of a
/// `defineComponent` call that is.
fn components(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == "exportStatement")
        .into_iter()
        .filter(|export| export.node.children.iter().any(|part| part.kind == "'default'"))
        .filter_map(|export| {
            let value = child(export.node, "singleExpression")?;
            first_object(value).or_else(|| {
                let call = child(value, "arguments")?;
                let first = visits(call, &|kind| kind == OBJECT).into_iter().next()?;
                let callee = child(value, "singleExpression").map(name_text)?;
                (callee == "defineComponent").then_some(first.node)
            })
        })
        .collect()
}

/// A key declared twice, in one option or in two: the second place is reported.
#[must_use]
pub fn duplicate_component_keys(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    if !is_component_file(unit) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for component in components(root) {
        let mut seen: Vec<String> = Vec::new();
        for (_, key, span) in declared_keys(component) {
            if seen.contains(&key) {
                found.push(span);
            } else {
                seen.push(key);
            }
        }
    }
    found
}

/// A key that Vue keeps for itself: one that starts with `$` in any option, or with `_` in the
/// data, as Vue does not proxy those to the instance.
#[must_use]
pub fn reserved_component_keys(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    if !is_component_file(unit) {
        return Vec::new();
    }
    components(root)
        .into_iter()
        .flat_map(declared_keys)
        .filter(|(option, key, _)| key.starts_with('$') || (*option == Section::Data && key.starts_with('_')))
        .map(|(_, _, span)| span)
        .collect()
}

/// What a top-level statement of a script setup block is to the macro order.
enum Statement {
    /// An import, an export, a type declaration or `debugger`: it may stand anywhere.
    Free,
    Macro(&'static str),
    Other,
}

fn macro_named(name: &str) -> Option<&'static str> {
    ORDERED_MACROS.iter().chain(OTHER_MACROS.iter()).find(|candidate| **candidate == name).copied()
}

/// The macro a statement calls first, as `defineProps(...)`, `const props = defineProps(...)` or
/// `withDefaults(defineProps(...), ...)`.
fn macro_of(statement: &SyntaxNode) -> Option<&'static str> {
    let expression = visits(statement, &|kind| kind == "variableDeclaration")
        .into_iter()
        .next()
        .and_then(|declaration| declaration.node.children.iter().find(|part| part.kind == "singleExpression"))
        .or_else(|| child(statement, "expressionSequence"))?;
    let words: Vec<&str> = leaves(expression).into_iter().map(leaf_text).collect();
    match words.as_slice() {
        ["withDefaults", "(", inner, ..] => macro_named(inner),
        [first, ..] => macro_named(first),
        [] => None,
    }
}

fn classify(statement: &SyntaxNode) -> Statement {
    let Some(inner) = statement.children.first() else {
        return Statement::Other;
    };
    match inner.kind.as_str() {
        "importStatement" | "exportStatement" | "interfaceDeclaration" | "typeAliasDeclaration" | "debuggerStatement" => Statement::Free,
        _ => macro_of(inner).map_or(Statement::Other, Statement::Macro),
    }
}

/// A compiler macro that stands after another statement, or before a macro that comes first in
/// the order `defineModel`, `defineProps`, `defineEmits`. A file with a default export has a plain
/// `<script>` block whose statements the text does not tell from the setup block's, so it is left
/// alone.
#[must_use]
pub fn out_of_order_macros(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let has_default_export = visits(root, &|kind| kind == "exportStatement").iter().any(|export| export.node.children.iter().any(|part| part.kind == "'default'"));
    if !is_component_file(unit) || has_default_export {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut after_other = false;
    let mut highest: Option<usize> = None;
    for statement in visits(root, &|kind| kind == "statement").into_iter().filter(|visit| visit.ancestors.iter().all(|node| node.kind != "statement")) {
        match classify(statement.node) {
            Statement::Free => {}
            Statement::Other => after_other = true,
            Statement::Macro(name) => {
                let rank = ORDERED_MACROS.iter().position(|candidate| *candidate == name);
                let late = rank.zip(highest).is_some_and(|(rank, highest)| rank < highest);
                if after_other || late {
                    found.push(statement.node.span);
                }
                highest = highest.max(rank);
            }
        }
    }
    found
}
