//! Maps the path of a Rust source file to the module it declares and says which files count.

const SRC: &str = "src/";
const EXTENSION: &str = ".rs";
const NOT_API: [&str; 2] = ["main", "build"];

/// Whether the file is outside the library API: a binary, a build script or not Rust.
pub(super) fn skipped(path: &str) -> bool {
    let rest = rest(path);
    rest.strip_suffix(EXTENSION).is_none_or(|stem| NOT_API.contains(&stem)) || rest.starts_with("bin/")
}

/// Whether the file is the root of a library crate.
pub(super) fn is_root(path: &str) -> bool {
    rest(path) == "lib.rs"
}

/// The dotted module path the file declares, starting with the crate name: `crate` for
/// `src/lib.rs` and the directory name for a workspace member.
pub(super) fn module(path: &str) -> String {
    let rest = rest(path);
    let mut parts: Vec<&str> = rest.strip_suffix(EXTENSION).unwrap_or(rest).split('/').collect();
    if parts.last() == Some(&"mod") || parts == ["lib"] {
        parts.pop();
    }
    let krate = krate(path);
    if parts.is_empty() { krate } else { format!("{krate}.{}", parts.join(".")) }
}

fn krate(path: &str) -> String {
    match source_root(path) {
        Some(at) if at > 0 => {
            let prefix = &path[..at - 1];
            prefix.rsplit('/').next().unwrap_or(prefix).replace('.', "_")
        }
        _ => "crate".to_owned(),
    }
}

fn rest(path: &str) -> &str {
    source_root(path).map_or(path, |at| &path[at + SRC.len()..])
}

/// Where the `src/` directory starts.
fn source_root(path: &str) -> Option<usize> {
    if path.starts_with(SRC) {
        return Some(0);
    }
    path.find("/src/").map(|inner| inner + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_map_to_modules_of_their_crate() {
        assert_eq!(module("src/lib.rs"), "crate");
        assert_eq!(module("src/net/mod.rs"), "crate.net");
        assert_eq!(module("core/src/a/lib.rs"), "core.a.lib");
        assert_eq!(module("my.crate/src/lib.rs"), "my_crate");
        assert!(skipped("src/main.rs") && skipped("src/bin/x.rs") && skipped("build.rs") && !skipped("src/a.rs"));
        assert!(is_root("core/src/lib.rs") && !is_root("src/a.rs"));
    }
}
