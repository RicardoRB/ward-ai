//! The packages that the files of a project import, by the manifest directory that owns each file.

use super::manifests::nearest_entry;
use super::modules::ModuleSpecifier;
use super::tokens::{STRING, Tokens, signed};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kind of one character of the text of a template literal.
const TEMPLATE_ATOM: &str = "TemplateStringAtom";
const NODE_TYPES: &str = "@types/node";
const NODE_PREFIX: &str = "node:";

/// The Node built-in module names that an import may name without a package.
const BUILTINS: [&str; 43] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "sys",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
    "test",
];

/// Whether a specifier names a Node built-in module, with or without the `node:` prefix.
#[must_use]
pub fn is_node_builtin(specifier: &str) -> bool {
    specifier.starts_with(NODE_PREFIX) || BUILTINS.contains(&first_segment(specifier))
}

fn first_segment(specifier: &str) -> &str {
    specifier.split('/').next().unwrap_or(specifier)
}

/// Whether a specifier starts with a scheme, as `npm:x`, `jsr:x`, `bun:test`, `deno:x` or
/// `https://host/x`: the runtime resolves it, so it names no package of the manifest.
fn has_scheme(specifier: &str) -> bool {
    specifier.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_lowercase())
            && scheme.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
    })
}

/// The package a bare specifier names, such as `@scope/pkg` for `@scope/pkg/sub`; empty for a
/// relative, absolute, subpath, scheme (`npm:`, `jsr:`, `bun:`) or Node built-in import.
#[must_use]
pub fn package_name(specifier: &str) -> String {
    if specifier.starts_with(['.', '/', '#']) || has_scheme(specifier) || is_node_builtin(specifier) {
        return String::new();
    }
    let mut parts = specifier.split('/');
    let first = parts.next().unwrap_or_default();
    if !specifier.starts_with('@') {
        return first.to_owned();
    }
    parts
        .next()
        .map_or_else(String::new, |second| format!("{first}/{second}"))
}

/// The packages that each directory's files import, from the specifiers and the generated imports
/// of each file, by path: a file counts toward the nearest manifest.
#[must_use]
pub fn imports_by_directory<'f, T>(
    files: impl IntoIterator<Item = (&'f str, &'f [ModuleSpecifier], &'f BTreeSet<String>)>,
    manifests: &BTreeMap<String, T>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, specifiers, generated) in files {
        let Some((directory, _)) = nearest_entry(path, manifests) else {
            continue;
        };
        let packages = imports.entry(directory.clone()).or_default();
        packages.extend(specifiers.iter().map(|module| package_of(&module.specifier)).filter(|name| !name.is_empty()));
        packages.extend(generated.iter().cloned());
    }
    imports
}

/// The packages named by import statements written inside string and template literals: a
/// generator that emits `import x from "pkg"` code uses `pkg` as much as the code it emits does.
pub fn generated_imports(tree: &SyntaxNode) -> BTreeSet<String> {
    let tokens = Tokens::of(tree);
    let mut literals: Vec<String> = Vec::new();
    let mut template = String::new();
    for i in 0..signed(tokens.len()) {
        if tokens.kind(i) == TEMPLATE_ATOM {
            template.push_str(tokens.text(i));
            continue;
        }
        literals.push(std::mem::take(&mut template));
        if tokens.kind(i) == STRING {
            literals.push(tokens.text(i).to_owned());
        }
    }
    literals.push(template);
    literals
        .iter()
        .filter(|text| text.contains("import") && text.contains("from"))
        .flat_map(|text| emitted_specifiers(text))
        .map(|specifier| package_of(&specifier))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The quoted specifier after each `from` of a literal's text.
fn emitted_specifiers(text: &str) -> Vec<String> {
    text.split("from")
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.trim_start();
            let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let body = &rest[1..];
            body.find(quote).map(|end| body[..end].to_owned())
        })
        .collect()
}

/// The package a specifier uses: a built-in uses `@types/node`, a bare specifier its package.
fn package_of(specifier: &str) -> String {
    if is_node_builtin(specifier) {
        NODE_TYPES.to_owned()
    } else {
        package_name(specifier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_of_a_bare_specifier() {
        assert_eq!(package_name("react"), "react");
        assert_eq!(package_name("lodash/fp"), "lodash");
        assert_eq!(package_name("@scope/pkg/sub"), "@scope/pkg");
        assert_eq!(package_name("@scope"), "");
        assert_eq!(package_name("./a"), "");
        assert_eq!(package_name("#internal"), "");
        assert_eq!(package_name("node:fs"), "");
        assert_eq!(package_name("npm:mitata"), "");
        assert_eq!(package_name("jsr:@std/assert"), "");
        assert_eq!(package_name("bun:test"), "");
        assert_eq!(package_name("https://x.dev/m.ts"), "");
        assert_eq!(package_name("fs/promises"), "");
        assert!(is_node_builtin("node:anything"));
        assert_eq!(package_of("path"), NODE_TYPES);
    }
}
