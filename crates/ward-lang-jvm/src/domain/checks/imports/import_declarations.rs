//! Java checks that read the import declarations of a file.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{first_descendant, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const IMPORT: &str = "importDeclaration";
const NAME: &str = "qualifiedName";

/// One `import` of a file, without module imports.
pub struct Import {
    pub name: String,
    pub is_static: bool,
    pub star: bool,
    pub span: Span,
}

impl Import {
    /// The name as written, with the star when there is one.
    pub fn full_name(&self) -> String {
        if self.star {
            format!("{}.*", self.name)
        } else {
            self.name.clone()
        }
    }

    /// The name without its last segment.
    pub fn parent(&self) -> &str {
        self.name.rsplit_once('.').map_or("", |(parent, _)| parent)
    }

    /// The name without its last segment; for a star import, the name itself.
    pub fn class_part(&self) -> &str {
        if self.star { &self.name } else { self.parent() }
    }
}

fn keyword_before(all: &[&SyntaxNode], start: usize, word: &str) -> bool {
    all.iter()
        .any(|leaf| leaf.span.start_offset() < start && leaf_text(leaf) == word)
}

fn parse(node: &SyntaxNode) -> Option<(Import, bool)> {
    let name = node.children.iter().find(|c| c.kind == NAME)?;
    let all = leaves(node);
    let module = keyword_before(&all, name.span.start_offset(), "module");
    let star = all
        .iter()
        .any(|leaf| leaf.span.start_offset() >= name.span.end_offset() && leaf_text(leaf) == "*");
    let import = Import {
        name: text(name),
        is_static: keyword_before(&all, name.span.start_offset(), "static"),
        star,
        span: node.span,
    };
    Some((import, module))
}

/// Every import of `root`, in source order, with whether it is a module import.
pub(super) fn all_imports(root: &SyntaxNode) -> Vec<(Import, bool)> {
    visits(root, &|k| k == IMPORT)
        .into_iter()
        .filter_map(|visit| parse(visit.node))
        .collect()
}

/// The type and static imports of `root`, in source order.
pub fn declarations(root: &SyntaxNode) -> Vec<Import> {
    all_imports(root)
        .into_iter()
        .filter(|(_, module)| !module)
        .map(|(import, _)| import)
        .collect()
}

/// A module import past the first `max_allowed` that are not excluded.
pub fn avoid_module_import(excludes: BTreeSet<String>, max_allowed: usize) -> FindBoxed {
    Box::new(move |root, _| {
        all_imports(root)
            .into_iter()
            .filter(|(import, module)| *module && !excludes.contains(&import.name))
            .skip(max_allowed)
            .map(|(import, _)| Hit::with(import.span, import.name))
            .collect()
    })
}

/// A static import that is not excluded.
pub fn static_import(excludes: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        declarations(root)
            .into_iter()
            .filter(|d| d.is_static)
            .filter(|d| {
                !excludes.contains(&d.full_name())
                    && !excludes.contains(&format!("{}.*", d.class_part()))
            })
            .map(|d| Hit::with(d.span, d.full_name()))
            .collect()
    })
}

/// How the illegal packages and classes of `illegal-import` are matched.
pub struct IllegalImports {
    /// Package names, or patterns.
    pub packages: BTreeSet<String>,
    /// Class names, or patterns.
    pub classes: BTreeSet<String>,
    /// Whether the entries are regular expressions.
    pub regexp: bool,
}

fn compile(entries: &BTreeSet<String>) -> Result<Vec<JavaRegex>, String> {
    entries
        .iter()
        .map(|entry| JavaRegex::new(entry).map_err(|e| format!("invalid pattern '{entry}': {e}")))
        .collect()
}

/// An import of an illegal package or class.
///
/// # Errors
/// Fails when `regexp` is set and an entry is not a valid pattern.
pub fn illegal_import(config: IllegalImports) -> Result<FindBoxed, String> {
    let patterns = if config.regexp {
        Some((compile(&config.packages)?, compile(&config.classes)?))
    } else {
        None
    };
    Ok(Box::new(move |root, _| {
        declarations(root)
            .into_iter()
            .filter(|d| illegal(&config, patterns.as_ref(), &d.name))
            .map(|d| Hit::with(d.span, d.full_name()))
            .collect()
    }))
}

fn illegal(
    config: &IllegalImports,
    patterns: Option<&(Vec<JavaRegex>, Vec<JavaRegex>)>,
    name: &str,
) -> bool {
    match patterns {
        Some((packages, classes)) => packages
            .iter()
            .chain(classes.iter())
            .any(|p| p.is_match(name)),
        None => {
            config
                .packages
                .iter()
                .any(|p| name == p || name.starts_with(&format!("{p}.")))
                || config.classes.contains(name)
        }
    }
}

pub(crate) fn package_of(root: &SyntaxNode) -> Option<String> {
    let declaration = visits(root, &|k| k == "packageDeclaration")
        .into_iter()
        .next()?;
    let skip: BTreeSet<String> = BTreeSet::from(["annotation".to_owned()]);
    first_descendant(declaration.node, NAME, &skip).map(text)
}

/// A duplicated import, or an import of `java.lang` or of the file's own package.
pub fn redundant_import() -> FindBoxed {
    Box::new(|root, _| {
        let own = package_of(root);
        let mut seen = BTreeSet::new();
        declarations(root)
            .into_iter()
            .filter(|d| {
                let key = format!(
                    "{}{}",
                    if d.is_static { "static " } else { "" },
                    d.full_name()
                );
                let fresh = seen.insert(key);
                let class = !d.is_static && !d.star;
                let local =
                    class && (d.parent() == "java.lang" || own.as_deref() == Some(d.parent()));
                !fresh || local
            })
            .map(|d| Hit::with(d.span, d.full_name()))
            .collect()
    })
}
