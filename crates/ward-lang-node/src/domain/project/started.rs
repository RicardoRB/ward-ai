//! The command lines that a file starts as processes: the first argument of a call of
//! `child_process`, `execa` or `cross-spawn`, resolved by the import or `require()` that binds the
//! function, never by its name alone. `promisify` of such a function starts processes too. The
//! argument list is part of the line only after a command that runs another package, such as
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
/// The tokens of `object . member` up to what follows it.
const MEMBER_TOKENS: isize = 3;
/// The tokens of `member : local` in the braces of a binding, with the comma before them.
const RENAMED_TOKENS: isize = 3;
/// The tokens of `command , [` before the first item of an argument list.
const LIST_OPENING_TOKENS: isize = 3;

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

/// The command lines that the file of `tree` starts. `specifiers` are the modules it names,
/// so a file that names no process module is not walked.
#[must_use]
pub fn started_commands<'s>(
    tree: &SyntaxNode,
    imports: &[ImportedName],
    mut specifiers: impl Iterator<Item = &'s str>,
) -> BTreeSet<String> {
    let mut lines = BTreeSet::new();
    if !specifiers.any(|specifier| MODULES.contains(&specifier)) {
        return lines;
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
            lines.extend(command_at(&tokens, argument));
        }
    }
    lines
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
        at -= if renamed { RENAMED_TOKENS } else { 1 };
    }
}

/// The index after the name or the `require()` of a process module that starts at token `i`.
fn after_callee(tokens: &Tokens<'_>, i: isize, bindings: &Bindings) -> Option<isize> {
    let name = tokens.text(i);
    let property = tokens.text(i - 1) == ".";
    if !property && bindings.functions.contains(name) {
        return Some(i + 1);
    }
    if !property && bindings.modules.contains(name) && is_function_member(tokens, i + 1) {
        return Some(i + MEMBER_TOKENS);
    }
    // `require('child_process').execSync(..)`, and `require('cross-spawn')(..)`
    let module = required_module(tokens, i)?;
    let close = tokens.call_paren(i)? + 2;
    if is_function_member(tokens, close + 1) {
        return Some(close + MEMBER_TOKENS);
    }
    CALLABLE_MODULES.contains(&module.as_str()).then_some(close + 1)
}

/// Whether the tokens from `dot` are `.` and the name of a function that starts a process.
fn is_function_member(tokens: &Tokens<'_>, dot: isize) -> bool {
    tokens.text(dot) == "." && FUNCTIONS.contains(&tokens.text(dot + 1))
}

/// The index of the first argument, or of the template, of the call that token `i` starts, when it
/// starts a process; a `promisify` of such a function binds a new one and starts none.
fn argument_of_start(tokens: &Tokens<'_>, i: isize, bindings: &Bindings) -> Option<isize> {
    let after = after_callee(tokens, i, bindings)?;
    // `execa.sync(..)` and `execa.$`
    let after = if is_function_member(tokens, after) { after + 2 } else { after };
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
    let before = if tokens.text(i - 1) == "." { i - MEMBER_TOKENS } else { i - 1 };
    (tokens.text(before) == "=" && tokens.kind(before - 1) == IDENTIFIER).then(|| tokens.text(before - 1))
}

/// The command line of the call at `at`: a string or the start of a template, with the argument
/// list after a runner. The program that a `node_modules/.bin` path starts is read by its name.
fn command_at(tokens: &Tokens<'_>, at: isize) -> Option<String> {
    let mut line = if tokens.kind(at) == STRING {
        unquote(tokens.text(at))
    } else if tokens.text(at) == BACKTICK {
        (at + 1..).take_while(|i| tokens.kind(*i) == TEMPLATE_ATOM).map(|i| tokens.text(i)).collect()
    } else {
        return None;
    };
    if let Some((_, command)) = line.rsplit_once(BIN_FOLDER) {
        line = command.to_owned();
    }
    if line.split_whitespace().next().is_some_and(|first| RUNNERS.contains(&first)) && tokens.text(at + 1) == "," && tokens.text(at + 2) == "[" {
        let arguments = (at + LIST_OPENING_TOKENS..)
            .take_while(|i| !matches!(tokens.text(*i), "]" | ""))
            .filter(|i| tokens.kind(*i) == STRING);
        for argument in arguments {
            line.push(' ');
            line.push_str(&unquote(tokens.text(argument)));
        }
    }
    Some(line)
}
