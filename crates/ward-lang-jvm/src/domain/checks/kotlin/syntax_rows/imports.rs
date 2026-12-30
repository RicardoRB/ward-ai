//! The finders that read the imports of a file: their order, and types written in full that an
//! import or the package already brings in by name.
use super::{Options, child, declared, has_token};
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The packages whose types every Kotlin file sees without an import.
const DEFAULT_PACKAGES: [&str; 10] = [
    "kotlin",
    "kotlin.annotation",
    "kotlin.collections",
    "kotlin.comparisons",
    "kotlin.io",
    "kotlin.ranges",
    "kotlin.sequences",
    "kotlin.text",
    "kotlin.jvm",
    "java.lang",
];
/// The groups of the Kotlin style guide's import layout, after every other import.
const LAYOUT: [&str; 3] = ["java.", "javax.", "kotlin."];

/// One import of the file.
struct Import<'a> {
    node: &'a SyntaxNode,
    /// The imported name, with `.*` for a star import.
    name: String,
    alias: bool,
}

fn imports(root: &SyntaxNode) -> Vec<Import<'_>> {
    visits(root, &|kind| kind == "importHeader")
        .into_iter()
        .map(|visit| visit.node)
        .map(|node| {
            let base = child(node, "identifier").map(text).unwrap_or_default();
            let name = if has_token(node, "*") { format!("{base}.*") } else { base };
            Import { node, name, alias: child(node, "importAlias").is_some() }
        })
        .collect()
}

/// An import that sorts before the one above it in plain character order.
#[must_use]
pub fn import_order(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let all = imports(root);
    all.windows(2)
        .filter(|pair| pair[1].name < pair[0].name)
        .map(|pair| RuleMatch::at(pair[1].node.span, options.say(&pair[1].name)))
        .collect()
}

/// The group of an import in the layout of the Kotlin style guide: every other import, then
/// `java`, `javax`, `kotlin`, and aliased imports last.
fn group(import: &Import<'_>) -> usize {
    if import.alias {
        return LAYOUT.len() + 1;
    }
    LAYOUT.iter().position(|prefix| import.name.starts_with(prefix)).map_or(0, |at| at + 1)
}

/// An import that comes before one of the group before it, or sorts before the one above it
/// within its group, in the layout of the Kotlin style guide.
#[must_use]
pub fn custom_import_order(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let all = imports(root);
    all.windows(2)
        .filter(|pair| (group(&pair[1]), &pair[1].name) < (group(&pair[0]), &pair[0].name))
        .map(|pair| RuleMatch::at(pair[1].node.span, options.say(&pair[1].name)))
        .collect()
}

/// The text of the package of the file, or none.
fn package(root: &SyntaxNode) -> String {
    visits(root, &|kind| kind == "packageHeader")
        .first()
        .and_then(|visit| child(visit.node, "identifier").map(text))
        .unwrap_or_default()
}

/// The `java.lang` types whose simple name means a type of Kotlin's own.
const HIDDEN_BY_KOTLIN: [&str; 15] = [
    "Annotation",
    "Boolean",
    "Byte",
    "CharSequence",
    "Cloneable",
    "Comparable",
    "Deprecated",
    "Double",
    "Enum",
    "Float",
    "Iterable",
    "Long",
    "Number",
    "Short",
    "String",
];

/// A type written with its package, where the file imports it by that name, or its package is
/// the file's own or one every file sees. The simple name must be free: a file that declares a type
/// or alias of that name, or imports another type by it, needs the package to say which one it means.
#[must_use]
pub fn unnecessary_fully_qualified_type(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let own = package(root);
    let known: Vec<String> = imports(root).into_iter().filter(|i| !i.alias).map(|i| i.name).collect();
    let local = declared(root, &["classDeclaration", "objectDeclaration", "typeAlias"]);
    visits(root, &|kind| kind == "userType")
        .into_iter()
        .filter_map(|visit| {
            let (qualifier, class) = split_qualified(visit.node)?;
            // Kotlin's own type of this name hides the `java.lang` one, unless the file imports it.
            if qualifier == "java.lang" && HIDDEN_BY_KOTLIN.contains(&class.as_str()) && !known.contains(&format!("{qualifier}.{class}")) {
                return None;
            }
            let in_scope = qualifier == own
                || DEFAULT_PACKAGES.contains(&qualifier.as_str())
                || known.contains(&format!("{qualifier}.{class}"));
            let taken = local.contains(&class)
                || known.iter().any(|name| name.rsplit('.').next() == Some(class.as_str()) && *name != format!("{qualifier}.{class}"));
            // A class of the same package, which a rule that reads one file cannot see, may stand for a
            // `java.lang` name (as the multiplatform mirrors of the JDK exceptions do), so that finding is low.
            let certainty = if qualifier == "java.lang" && own != qualifier { Certainty::Low } else { Certainty::High };
            (in_scope && !taken).then(|| RuleMatch::at(visit.node.span, options.say(&format!("{qualifier}.{class}"))).with_certainty(certainty))
        })
        .collect()
}

/// The package and the class of a type written as `a.b.Class`, with a lower-case package.
fn split_qualified(user_type: &SyntaxNode) -> Option<(String, String)> {
    let names: Vec<String> = user_type
        .children
        .iter()
        .filter(|c| c.kind == "simpleUserType")
        .map(|c| child(c, "simpleIdentifier").map(text).unwrap_or_default())
        .collect();
    let at = names.iter().position(|n| n.chars().next().is_some_and(char::is_uppercase))?;
    let package_like = at > 0 && names[..at].iter().all(|n| n.chars().next().is_some_and(char::is_lowercase));
    package_like.then(|| (names[..at].join("."), names[at].clone()))
}
