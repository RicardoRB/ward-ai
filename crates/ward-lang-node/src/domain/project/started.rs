//! The commands that a file starts as processes: the words of the first argument of a call of
//! `child_process`, `execa` or `cross-spawn`, resolved by the import or `require()` that binds the
//! function, never by its name alone. `promisify` of such a function starts processes too. The
//! words of the argument list are read only after a command that runs another package, such as
//! `npx`.
//!
//! shortcut: a command held in a variable or joined from parts is not read, and a binding counts in
//! the whole file; upgrade by following constant bindings.

use super::imports::ImportedName;
use super::tokens::{IDENTIFIER, STRING, Tokens, signed, unquote};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const MODULES: [&str; 4] = ["child_process", "node:child_process", "execa", "cross-spawn"];
/// Modules whose default or whole import is itself a function that starts a process.
const CALLABLE_MODULES: [&str; 2] = ["execa", "cross-spawn"];
const FUNCTIONS: [&str; 13] = [
    "spawn", "spawnSync", "exec", "execSync", "execFile", "execFileSync", "execa", "execaSync",
    "execaCommand", "execaCommandSync", "sync", "$", "default",
];
/// Commands whose arguments name the program of a package.
const RUNNERS: [&str; 6] = ["npx", "npm", "pnpm", "yarn", "bun", "bunx"];
const BIN_FOLDER: &str = "node_modules/.bin/";
const PROMISIFY: &str = "promisify";
const TEMPLATE_ATOM: &str = "TemplateStringAtom";
const BACKTICK: &str = "`";

/// The names that a file binds to the process modules.
#[derive(Default)]
struct Bindings {
    functions: BTreeSet<String>,
    modules: BTreeSet<String>,
}

impl Bindings {
    fn add(&mut self, member: &str, local: &str, specifier: &str) {
        if matches!(member, "*" | "default") {
            self.modules.insert(local.to_owned());
            if CALLABLE_MODULES.contains(&specifier) {
                self.functions.insert(local.to_owned());
            }
        } else if FUNCTIONS.contains(&member) {
            self.functions.insert(local.to_owned());
        }
    }
}

/// The words of the commands that the file of `tree` starts. `specifiers` are the modules it names,
/// so a file that names no process module is not walked.
#[must_use]
pub fn started_commands<'s>(
    tree: &SyntaxNode,
    imports: &[ImportedName],
    mut specifiers: impl Iterator<Item = &'s str>,
) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    if !specifiers.any(|specifier| MODULES.contains(&specifier)) {
        return words;
    }
    let tokens = Tokens::of(tree);
    let mut bindings = Bindings::default();
    for import in imports.iter().filter(|import| MODULES.contains(&import.specifier.as_str())) {
        bindings.add(&import.member, &import.local, &import.specifier);
    }
    let size = signed(tokens.len());
    for i in 0..size {
        if let Some(module) = required_module(&tokens, i) {
            bind_required(&tokens, i, &module, &mut bindings);
        }
    }
    for i in 0..size {
        if let Some(local) = promisified(&tokens, i, &bindings) {
            bindings.functions.insert(local.to_owned());
        }
    }
    for i in 0..size {
        if let Some(argument) = argument_of_start(&tokens, i, &bindings) {
            add_command(&tokens, argument, &mut words);
        }
    }
    words
}

/// The process module that the `require(..)` or `import(..)` starting at `i` names.
fn required_module(tokens: &Tokens<'_>, i: isize) -> Option<String> {
    let open = tokens.call_paren(i)?;
    let module = unquote(tokens.text(open + 1));
    (tokens.kind(open + 1) == STRING && MODULES.contains(&module.as_str())).then_some(module)
}

/// Binds the name or the names of the braces that the `require()` at `i` is assigned to.
fn bind_required(tokens: &Tokens<'_>, i: isize, module: &str, bindings: &mut Bindings) {
    let mut equals = i - 1;
    if tokens.text(equals) == "await" {
        equals -= 1;
    }
    if tokens.text(equals) != "=" {
        return;
    }
    if tokens.text(equals - 1) != "}" {
        bindings.add("*", tokens.text(equals - 1), module);
        return;
    }
    let mut at = equals - 2;
    while at >= 0 && tokens.text(at) != "{" {
        let renamed = tokens.text(at - 1) == ":";
        let member = if renamed { tokens.text(at - 2) } else { tokens.text(at) };
        bindings.add(member, tokens.text(at), module);
        at -= if renamed { 3 } else { 1 };
    }
}

/// The index of the first argument, or of the template, of the call that token `i` starts, when it
/// starts a process; a `promisify` of such a function binds a new one and starts none.
fn argument_of_start(tokens: &Tokens<'_>, i: isize, bindings: &Bindings) -> Option<isize> {
    let name = tokens.text(i);
    let property = tokens.text(i - 1) == ".";
    let after = if !property && bindings.functions.contains(name) {
        i + 1
    } else if !property && bindings.modules.contains(name) && tokens.text(i + 1) == "." && FUNCTIONS.contains(&tokens.text(i + 2)) {
        i + 3
    } else if let Some(module) = required_module(tokens, i) {
        // `require('child_process').execSync(..)`, and `require('cross-spawn')(..)`
        let close = tokens.call_paren(i)? + 2;
        if tokens.text(close + 1) == "." && FUNCTIONS.contains(&tokens.text(close + 2)) {
            close + 3
        } else if CALLABLE_MODULES.contains(&module.as_str()) {
            close + 1
        } else {
            return None;
        }
    } else {
        return None;
    };
    // `execa.sync(..)` and `execa.$`
    let after = if tokens.text(after) == "." && FUNCTIONS.contains(&tokens.text(after + 1)) { after + 2 } else { after };
    match tokens.text(after) {
        "(" => Some(after + 1),
        BACKTICK => Some(after),
        _ => None,
    }
}

/// Binds `local` in `const local = promisify(function)`.
fn promisified<'t>(tokens: &Tokens<'t>, i: isize, bindings: &Bindings) -> Option<&'t str> {
    let argument = i + 2;
    let starts = bindings.functions.contains(tokens.text(argument))
        || (bindings.modules.contains(tokens.text(argument)) && FUNCTIONS.contains(&tokens.text(argument + 2)));
    if tokens.text(i) != PROMISIFY || tokens.text(i + 1) != "(" || !starts {
        return None;
    }
    // `util.promisify` starts two tokens earlier
    let before = if tokens.text(i - 1) == "." { i - 3 } else { i - 1 };
    (tokens.text(before) == "=" && tokens.kind(before - 1) == IDENTIFIER).then(|| tokens.text(before - 1))
}

/// The words of the command at `at`: of a string or the start of a template, and of the argument
/// list after a runner.
fn add_command(tokens: &Tokens<'_>, at: isize, words: &mut BTreeSet<String>) {
    let line = if tokens.kind(at) == STRING {
        unquote(tokens.text(at))
    } else if tokens.text(at) == BACKTICK {
        (at + 1..).take_while(|i| tokens.kind(*i) == TEMPLATE_ATOM).map(|i| tokens.text(i)).collect()
    } else {
        return;
    };
    add_words(&line, words);
    if line.split_whitespace().next().is_some_and(|first| RUNNERS.contains(&first)) && tokens.text(at + 1) == "," && tokens.text(at + 2) == "[" {
        (at + 3..)
            .take_while(|i| !matches!(tokens.text(*i), "]" | ""))
            .filter(|i| tokens.kind(*i) == STRING)
            .for_each(|i| add_words(&unquote(tokens.text(i)), words));
    }
}

fn add_words(line: &str, words: &mut BTreeSet<String>) {
    let parts = line.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | ';' | '&' | '|' | '(' | ')'));
    words.extend(
        parts
            .filter(|word| !word.is_empty())
            .map(|word| word.rsplit_once(BIN_FOLDER).map_or(word, |(_, command)| command).to_owned()),
    );
}
