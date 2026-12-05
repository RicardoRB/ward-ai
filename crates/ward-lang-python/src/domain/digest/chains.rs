//! The uses of a digest in a chain of calls, attributes and subscripts, as in `h.hexdigest()`, and
//! the callees that decide what a call does with it.

use super::climb::Step;
use super::tree::{OPEN_INDEX, collapse, is_call_trailer, text, tokens};
use super::{DigestUse, Kind};
use ward_analysis_api::domain::ir::SyntaxNode;

const DOT: &str = "'.'";
const UPDATE: &str = "update";
const VALUE_METHODS: [&str; 9] = [
    "hexdigest", "digest", "copy", "encode", "decode", "hex", "lower", "upper", "strip",
];
const PATHS: [&str; 18] = [
    "open",
    "os.path.join",
    "os.path.exists",
    "os.path.isfile",
    "os.path.isdir",
    "os.makedirs",
    "os.mkdir",
    "os.rename",
    "os.replace",
    "os.remove",
    "os.unlink",
    "shutil.copy",
    "shutil.copyfile",
    "shutil.move",
    "Path",
    "PurePath",
    "pathlib.Path",
    "pathlib.PurePath",
];
const CONVERSIONS: [&str; 4] = ["str", "bytes", "bytearray", "repr"];
const COMPARE: &str = "compare_digest";
const HMAC: &str = "hmac.";

/// What a call does with a digest that it takes as an argument, told by the callee as written.
enum Callee {
    Security,
    Benign,
    Carries,
    Other,
}

fn callee_of(name: &str) -> Callee {
    if name == COMPARE || name.ends_with(&format!(".{COMPARE}")) || name.starts_with(HMAC) {
        Callee::Security
    } else if PATHS.contains(&name) {
        Callee::Benign
    } else if CONVERSIONS.contains(&name) || name.ends_with(".format") || name.ends_with(".join") {
        Callee::Carries
    } else {
        Callee::Other
    }
}

fn done(kind: Kind, detail: &str) -> Step {
    Step::Done(DigestUse::of(kind, detail))
}

/// A node of an atom_expr: the base, or a trailer that holds the value.
pub(super) fn in_chain(path: &[&SyntaxNode], parent: usize, child: usize) -> Step {
    let trailer = &path[parent].children[child];
    if trailer.kind != "trailer" {
        return walk(path, parent, child + 1);
    }
    if trailer.children.first().is_some_and(|open| open.kind == OPEN_INDEX) {
        return done(Kind::Benign, "a key");
    }
    callee(path, parent, child)
}

fn callee(path: &[&SyntaxNode], parent: usize, child: usize) -> Step {
    let name = tokens(&path[parent].children[..child]);
    match callee_of(&name) {
        Callee::Security => done(Kind::Security, &format!("passed to {name}")),
        Callee::Benign => done(Kind::Benign, &format!("passed to {name}")),
        Callee::Carries => walk(path, parent, child + 1),
        Callee::Other => done(Kind::Unknown, &format!("passed to {name}")),
    }
}

/// Follows the trailers after a value: the methods and slices that only carry it on.
pub(super) fn walk(path: &[&SyntaxNode], parent: usize, from: usize) -> Step {
    let parts = &path[parent].children;
    let mut index = from;
    while index < parts.len() {
        let trailer = &parts[index];
        let head = trailer.children.first().map_or("", |first| first.kind.as_str());
        if head == OPEN_INDEX {
            index += 1;
        } else if head == DOT && index + 1 < parts.len() && is_call_trailer(&parts[index + 1]) {
            let Some(name) = trailer.children.get(1) else {
                return done(Kind::Unknown, "an attribute or a call");
            };
            let method = text(collapse(name));
            if method == UPDATE {
                return done(Kind::Neutral, "fed data");
            }
            if !VALUE_METHODS.contains(&method) {
                return done(Kind::Unknown, &format!("the method {method}"));
            }
            index += 2;
        } else {
            return done(Kind::Unknown, "an attribute or a call");
        }
    }
    Step::Up(parent)
}
