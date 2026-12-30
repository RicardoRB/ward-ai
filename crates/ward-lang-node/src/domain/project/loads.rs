//! The files a module loads other than by import: `new URL('./file', import.meta.url)`,
//! `require.resolve`, `import.meta.resolve`, a `require` that `createRequire` builds,
//! `module.register`, and the script that a worker or a child process takes as
//! `path.join(__dirname, ..)`. Knip takes each as an entry file.
//!
//! shortcut: reads a specifier written as a string in the call, and a binding counts in the whole
//! file; upgrade by following constant bindings.

use super::imports::ImportedName;
use super::tokens::{STRING, Tokens, signed, unquote};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const MODULE_PACKAGES: [&str; 2] = ["module", "node:module"];
const PROCESS_PACKAGES: [&str; 2] = ["child_process", "node:child_process"];
const STARTERS: [&str; 3] = ["fork", "spawn", "execFile"];
const WORKER: &str = "Worker";
const CREATE_REQUIRE: &str = "createRequire";
const REGISTER: &str = "register";
const RESOLVE: &str = "resolve";
/// The tokens of `import . meta . url`.
const META_URL: [&str; 5] = ["import", ".", "meta", ".", "url"];
/// The tokens of `path . join ( __dirname`.
const JOIN_DIRNAME: [&str; 5] = ["path", ".", "join", "(", "__dirname"];

/// How many tokens `createRequire ( import . meta . url )` takes.
const CREATE_REQUIRE_CALL: isize = 8;
/// Where the argument of `new URL(` and `require.resolve(` stands, and where the string of
/// `new URL` ends, from the first of their tokens.
const URL_ARGUMENT: isize = 3;
const URL_COMMA: isize = 4;
const URL_BASE: isize = 5;
/// The same in `import.meta.resolve(`.
const META_RESOLVE_ARGUMENT: isize = 6;
/// The argument of `.resolve(` from the `.`, and of `x.register(` and `x.resolve(` from `x`.
const AFTER_DOT: isize = 3;
const AFTER_MEMBER: isize = 4;
/// How far before the script the `new` of `new Worker(script)` stands.
const BEFORE_WORKER: isize = 3;
/// How far before the script the `spawn` of `spawn(program, [script])` stands.
const BEFORE_LIST: isize = 5;

/// The names the file binds to the loaders.
#[derive(Default)]
struct Loaders {
    create_require: BTreeSet<String>,
    requires: BTreeSet<String>,
    register: BTreeSet<String>,
    modules: BTreeSet<String>,
    starts_processes: bool,
}

impl Loaders {
    fn of(tokens: &Tokens<'_>, imports: &[ImportedName]) -> Self {
        let mut loaders = Self {
            starts_processes: imports.iter().any(|import| PROCESS_PACKAGES.contains(&import.specifier.as_str())),
            ..Self::default()
        };
        for import in imports.iter().filter(|import| MODULE_PACKAGES.contains(&import.specifier.as_str())) {
            match import.member.as_str() {
                CREATE_REQUIRE => loaders.create_require.insert(import.local.clone()),
                REGISTER => loaders.register.insert(import.local.clone()),
                "*" | "default" => loaders.modules.insert(import.local.clone()),
                _ => false,
            };
        }
        for i in 0..signed(tokens.len()) {
            if loaders.creates(tokens, i) && tokens.text(i - 1) == "=" {
                loaders.requires.insert(tokens.text(i - 2).to_owned());
            }
        }
        loaders
    }

    /// Whether `createRequire(import.meta.url)` starts at token `i`.
    fn creates(&self, tokens: &Tokens<'_>, i: isize) -> bool {
        self.create_require.contains(tokens.text(i)) && tokens.text(i + 1) == "(" && spells(tokens, i + 2, &META_URL)
    }
}

/// The relative or package specifiers that the file of `tree` loads.
#[must_use]
pub fn loads(tree: &SyntaxNode, imports: &[ImportedName]) -> BTreeSet<String> {
    let tokens = Tokens::of(tree);
    let loaders = Loaders::of(&tokens, imports);
    let mut found = BTreeSet::new();
    for i in 0..signed(tokens.len()) {
        found.extend(url(&tokens, i));
        found.extend(resolved(&tokens, i, &loaders));
        found.extend(required(&tokens, i, &loaders));
        found.extend(registered(&tokens, i, &loaders));
        found.extend(joined(&tokens, i, &loaders));
    }
    found
}

fn spells(tokens: &Tokens<'_>, at: isize, words: &[&str]) -> bool {
    (at..).zip(words).all(|(i, word)| tokens.text(i) == *word)
}

/// The string that is the whole argument at `at`.
fn argument(tokens: &Tokens<'_>, at: isize) -> Option<String> {
    let whole = tokens.kind(at) == STRING && matches!(tokens.text(at + 1), ")" | ",");
    whole.then(|| unquote(tokens.text(at)))
}

/// A path that a URL resolves against the file, so `w.js` is `./w.js`.
fn relative(path: String) -> String {
    if path.starts_with('.') { path } else { format!("./{path}") }
}

/// `new URL('file', import.meta.url)`.
fn url(tokens: &Tokens<'_>, i: isize) -> Option<String> {
    let found = spells(tokens, i, &["new", "URL", "("]) && tokens.text(i + URL_COMMA) == "," && spells(tokens, i + URL_BASE, &META_URL);
    found.then(|| argument(tokens, i + URL_ARGUMENT)).flatten().map(relative)
}

/// `require.resolve('file')` and `import.meta.resolve('file')`.
fn resolved(tokens: &Tokens<'_>, i: isize, loaders: &Loaders) -> Option<String> {
    if tokens.is_keyword(i, "require") || loaders.requires.contains(tokens.text(i)) {
        return spells(tokens, i + 1, &[".", RESOLVE, "("]).then(|| argument(tokens, i + AFTER_MEMBER)).flatten();
    }
    let meta = tokens.is_keyword(i, "import") && spells(tokens, i + 1, &[".", "meta", ".", RESOLVE, "("]);
    meta.then(|| argument(tokens, i + META_RESOLVE_ARGUMENT)).flatten()
}

/// `createRequire(import.meta.url)('file')`, its `.resolve`, and a call of the `require` it built.
fn required(tokens: &Tokens<'_>, i: isize, loaders: &Loaders) -> Option<String> {
    if loaders.requires.contains(tokens.text(i)) && tokens.text(i - 1) != "." && tokens.text(i + 1) == "(" {
        return argument(tokens, i + 2);
    }
    if !loaders.creates(tokens, i) {
        return None;
    }
    let after = i + CREATE_REQUIRE_CALL;
    if tokens.text(after) == "(" {
        return argument(tokens, after + 1);
    }
    spells(tokens, after, &[".", RESOLVE, "("]).then(|| argument(tokens, after + AFTER_DOT)).flatten()
}

/// `module.register('file')` of `node:module`.
fn registered(tokens: &Tokens<'_>, i: isize, loaders: &Loaders) -> Option<String> {
    if loaders.register.contains(tokens.text(i)) && tokens.text(i - 1) != "." && tokens.text(i + 1) == "(" {
        return argument(tokens, i + 2);
    }
    let member = loaders.modules.contains(tokens.text(i)) && spells(tokens, i + 1, &[".", REGISTER, "("]);
    member.then(|| argument(tokens, i + AFTER_MEMBER)).flatten()
}

/// The script of `new Worker(path.join(__dirname, ..))` and of a child process started with such a
/// path as its program or as its first argument.
fn joined(tokens: &Tokens<'_>, i: isize, loaders: &Loaders) -> Option<String> {
    if !spells(tokens, i, &JOIN_DIRNAME) || !is_started(tokens, i, loaders) {
        return None;
    }
    let mut parts = vec![".".to_owned()];
    let mut at = i + signed(JOIN_DIRNAME.len());
    while tokens.text(at) == "," && tokens.kind(at + 1) == STRING {
        parts.push(unquote(tokens.text(at + 1)));
        at += 2;
    }
    (tokens.text(at) == ")" && parts.len() > 1).then(|| parts.join("/"))
}

/// Whether the expression at `i` is the script that a worker or a child process runs.
fn is_started(tokens: &Tokens<'_>, i: isize, loaders: &Loaders) -> bool {
    let starter = |at: isize| loaders.starts_processes && STARTERS.contains(&tokens.text(at));
    match tokens.text(i - 1) {
        "(" => starter(i - 2) || (tokens.text(i - 2) == WORKER && tokens.text(i - BEFORE_WORKER) == "new"),
        // `spawn(program, [path.join(..)])`
        "[" => tokens.text(i - 2) == "," && tokens.text(i - AFTER_MEMBER) == "(" && starter(i - BEFORE_LIST),
        _ => false,
    }
}
