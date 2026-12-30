//! Proves that an expression is text escaped for markup: a chain of `.replace` and `.replaceAll`
//! calls that replaces every `&`, `<`, `>` and `"` by its entity, or removes it. A step that only
//! touches whitespace, or trims it, keeps what the other steps escaped. The site walk marks
//! such an expression with `<escaped-markup>`, which the markup sinks of the specification drop.
//! The proof reads the syntax of the calls and the constant tables of the file, never a name of a
//! helper: a helper is followed like any other function.
//!
//! shortcut: a later step that the proof does not know, such as one that replaces any character
//! other than whitespace or computes its replacement, voids what the earlier steps escaped, and a
//! table of another file is not read.

use super::shapes::{argument_values, is_member, is_parenthesized_list, parenthesized_values};
use super::syntax::{SKIPPED, first_identifier, parameter_list, statements, unwrap};
use crate::domain::syntax::{first_of, parts, text};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use super::{BINARY_PARTS, INDEXED_PARTS};

/// The characters that markup gives a meaning to, each with the entities that stand for it. The
/// first `REQUIRED` of them must all be replaced.
const SPECIALS: [(char, &[&str]); 5] = [
    ('&', &["&amp;", "&#38;", "&#x26;"]),
    ('<', &["&lt;", "&#60;", "&#x3c;", "&#x3C;"]),
    ('>', &["&gt;", "&#62;", "&#x3e;", "&#x3E;"]),
    ('"', &["&quot;", "&#34;", "&#x22;"]),
    ('\'', &["&#39;", "&#x27;", "&apos;"]),
];
const REQUIRED: usize = 4;
const REPLACE: &str = "replace";
const REPLACE_ALL: &str = "replaceAll";
/// The flags a replacing regex may have besides `g`; `y` would stop at the first miss.
const PLAIN_FLAGS: &str = "imsu";
/// The methods that take whitespace off the ends of a text.
const TRIMS: [&str; 3] = ["trim", "trimStart", "trimEnd"];

/// Which of `SPECIALS` are replaced, one bit each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Covered(u8);

impl Covered {
    fn of(character: char) -> Self {
        SPECIALS
            .iter()
            .position(|(special, _)| *special == character)
            .map_or(Self(0), |at| Self(1 << at))
    }

    fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    fn holds_required(self) -> bool {
        let required = (1 << REQUIRED) - 1;
        self.0 & required == required
    }
}

/// A top-level constant that may be a table of entities.
struct Table<'t> {
    name: String,
    declaration: &'t SyntaxNode,
    covered: Covered,
}

/// The constant tables of a file that give characters their entities, by name.
#[derive(Debug, Default)]
pub(super) struct EscapeTables(HashMap<String, Covered>);

impl EscapeTables {
    /// The tables of the file of `program`: top-level `const` object literals that are not
    /// exported, hold only entities and are only ever read by key.
    pub(super) fn of(program: &SyntaxNode) -> Self {
        let tables: Vec<Table<'_>> = parts(program)
            .into_iter()
            .filter(|part| part.kind == "sourceElements")
            .flat_map(|elements| elements.children.iter())
            .filter_map(constant_table)
            .collect();
        if tables.is_empty() {
            return Self::default();
        }
        let misused = Uses::misused(program, &tables);
        let found = tables
            .into_iter()
            .filter(|table| !misused.contains(&table.name))
            .map(|table| (table.name, table.covered))
            .collect();
        Self(found)
    }

    /// Whether `expression` is a chain of replacements that escapes every required character.
    pub(super) fn proves(&self, expression: &SyntaxNode) -> bool {
        let mut steps = Vec::new();
        let mut at = strip(expression);
        while let Some((receiver, step)) = self.step(at) {
            steps.push(step);
            at = strip(receiver);
        }
        steps
            .into_iter()
            .rev()
            .fold(Covered::default(), |covered, step| step.map_or_else(Covered::default, |more| covered.with(more)))
            .holds_required()
    }

    /// The receiver of a `.replace`, `.replaceAll` or trim call and what the call escapes, none
    /// when it may undo an escape.
    fn step<'t>(&self, call: &'t SyntaxNode) -> Option<(&'t SyntaxNode, Option<Covered>)> {
        let inner = parts(call);
        if inner.len() != 2 {
            return None;
        }
        let callee = parts(inner[0]);
        if !is_member(&callee) {
            return None;
        }
        let method = text(callee[callee.len() - 1]);
        let values = call_values(inner[1]);
        let escaped = match method.as_str() {
            REPLACE | REPLACE_ALL => self.replaced(&method, &values),
            trim if TRIMS.contains(&trim) && values.is_empty() => Some(Covered::default()),
            _ => return None,
        };
        Some((callee[0], escaped))
    }

    fn replaced(&self, method: &str, values: &[&SyntaxNode]) -> Option<Covered> {
        let [pattern, replacement] = values else {
            return None;
        };
        if only_whitespace(&text(pattern)) {
            return constant_text(replacement).map(|_| Covered::default());
        }
        self.escaped(method, pattern, replacement)
    }

    fn escaped(&self, method: &str, pattern: &SyntaxNode, replacement: &SyntaxNode) -> Option<Covered> {
        let written = text(pattern);
        let characters = if written.starts_with('/') {
            global_characters(&written)?
        } else {
            let single = single_character(&unquoted(&written)?)?;
            (method == REPLACE_ALL).then(|| vec![single])?
        };
        if let Some(entity) = unquoted(&text(replacement)) {
            return replaced_by(&characters, &entity);
        }
        self.looked_up(&characters, replacement)
    }

    /// What a callback that looks each match up in a table escapes.
    fn looked_up(&self, characters: &[char], callback: &SyntaxNode) -> Option<Covered> {
        let (parameter, body) = callback_parts(callback)?;
        let table = lookup(body, &parameter)?;
        let covered = match literal_table(table) {
            Some(covered) => covered,
            None => *self.0.get(&text(table))?,
        };
        // A character the table lacks is not counted: it is kept by a fallback, and without one it
        // becomes the text `undefined`, which the table was not written to do.
        let matched = characters.iter().fold(Covered::default(), |all, character| all.with(Covered::of(*character)));
        Some(Covered(matched.0 & covered.0))
    }
}

/// `expression` without the parentheses, `!` and `as` around it.
pub(super) fn strip(expression: &SyntaxNode) -> &SyntaxNode {
    let value = unwrap(expression);
    let inner = parts(value);
    let asserted = inner.len() == 2 && text(inner[1]) == "!";
    let converted = inner.len() == BINARY_PARTS && text(inner[1]) == "as";
    if asserted || converted { strip(inner[0]) } else { value }
}

fn call_values(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    let found = if arguments.kind == "arguments" {
        argument_values(arguments)
    } else if is_parenthesized_list(arguments) {
        parenthesized_values(arguments)
    } else {
        Vec::new()
    };
    found
        .into_iter()
        .map(|argument| match parts(argument).as_slice() {
            [only] if argument.kind == "argument" => strip(only),
            _ => argument,
        })
        .collect()
}

/// Whether a string or a regex pattern can match nothing but whitespace.
fn only_whitespace(pattern: &str) -> bool {
    if pattern.starts_with('/') {
        return whitespace_regex(pattern);
    }
    unquoted(pattern).is_some_and(|written| !written.is_empty() && written.chars().all(char::is_whitespace))
}

/// Whether a regex is built only of whitespace, classes of it, groups, `|`, `?`, `+` and `*`.
fn whitespace_regex(written: &str) -> bool {
    let Some((body, flags)) = written.strip_prefix('/').and_then(|rest| rest.rsplit_once('/')) else {
        return false;
    };
    flags.chars().all(|flag| flag == 'g' || PLAIN_FLAGS.contains(flag)) && whitespace_body(&body.replace("(?:", "("))
}

fn whitespace_body(body: &str) -> bool {
    let mut characters = body.chars();
    let mut in_class = false;
    while let Some(character) = characters.next() {
        let allowed = match character {
            '\\' => characters.next().is_some_and(|next| matches!(next, 'n' | 'r' | 't' | 's')),
            ' ' => true,
            '[' => !std::mem::replace(&mut in_class, true),
            ']' => std::mem::replace(&mut in_class, false),
            '(' | ')' | '|' | '?' | '+' | '*' => !in_class,
            _ => false,
        };
        if !allowed {
            return false;
        }
    }
    !in_class
}

/// The text of a replacement that is written out and takes nothing from the match.
fn constant_text(replacement: &SyntaxNode) -> Option<String> {
    unquoted(&text(replacement)).filter(|written| !written.contains('$'))
}

/// The entity or removal that `entity` is for `characters`: an empty text removes all of them,
/// and an entity replaces the one character it stands for.
fn replaced_by(characters: &[char], entity: &str) -> Option<Covered> {
    let all = characters.iter().fold(Covered::default(), |all, character| all.with(Covered::of(*character)));
    if entity.is_empty() {
        return Some(all);
    }
    match characters {
        [only] if stands_for(entity, *only) => Some(all),
        _ => None,
    }
}

fn stands_for(entity: &str, character: char) -> bool {
    SPECIALS
        .iter()
        .any(|(special, entities)| *special == character && entities.contains(&entity))
}

fn single_character(written: &str) -> Option<char> {
    let mut characters = written.chars();
    characters.next().filter(|_| characters.next().is_none())
}

/// The text of a string literal or of a template without substitutions. Only quotes,
/// backslashes, `\n`, `\r` and `\t` may be escaped in it.
fn unquoted(written: &str) -> Option<String> {
    let quote = written.chars().next().filter(|quote| matches!(quote, '\'' | '"' | '`'))?;
    let body = written.strip_prefix(quote)?.strip_suffix(quote)?;
    if quote == '`' && body.contains("${") {
        return None;
    }
    let mut found = String::new();
    let mut characters = body.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => found.push(unescaped(characters.next()?)?),
            _ if character == quote => return None,
            _ => found.push(character),
        }
    }
    Some(found)
}

fn unescaped(escaped: char) -> Option<char> {
    match escaped {
        '\'' | '"' | '`' | '\\' => Some(escaped),
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        _ => None,
    }
}

/// The characters that a global regex of one character, or of one class, matches.
fn global_characters(written: &str) -> Option<Vec<char>> {
    let (body, flags) = written.strip_prefix('/')?.rsplit_once('/')?;
    let global = flags.matches('g').count() == 1;
    if !global || flags.chars().any(|flag| flag != 'g' && !PLAIN_FLAGS.contains(flag)) {
        return None;
    }
    match body.strip_prefix('[').and_then(|class| class.strip_suffix(']')) {
        Some(class) => class_characters(class),
        None => match read_characters(body)?.as_slice() {
            [(only, escaped)] if *escaped || !"^$.*+?()[]{}|".contains(*only) => Some(vec![*only]),
            _ => None,
        },
    }
}

/// The characters of the inside of a class that is not negated and holds no range.
fn class_characters(class: &str) -> Option<Vec<char>> {
    if class.starts_with('^') {
        return None;
    }
    let read = read_characters(class)?;
    let last = read.len().saturating_sub(1);
    let range = read
        .iter()
        .enumerate()
        .any(|(at, (character, escaped))| *character == '-' && !escaped && at != 0 && at != last);
    let closes = read.iter().any(|(character, escaped)| *character == ']' && !escaped);
    (!range && !closes).then(|| read.into_iter().map(|(character, _)| character).collect())
}

/// The characters of a regex body and whether each is escaped; none when an escape names a class,
/// a code or anything but punctuation.
fn read_characters(body: &str) -> Option<Vec<(char, bool)>> {
    let mut found = Vec::new();
    let mut characters = body.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            found.push((characters.next().filter(char::is_ascii_punctuation)?, true));
        } else {
            found.push((character, false));
        }
    }
    Some(found)
}

/// The first parameter of an arrow or function expression and the one expression it gives.
fn callback_parts(callback: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let [anonymous] = parts(callback)[..] else {
        return None;
    };
    if anonymous.kind != "anonymousFunction" {
        return None;
    }
    // An arrow function is a node of its own inside it; a `function` expression is not.
    let function = first_of(&parts(anonymous), "arrowFunctionDeclaration").unwrap_or(anonymous);
    let parameter = first_parameter(function)?;
    let inner = parts(function);
    let body = first_of(&inner, "arrowFunctionBody").or_else(|| first_of(&inner, "functionBody"))?;
    let expression = first_of(&parts(body), "singleExpression").or_else(|| returned(body))?;
    Some((parameter, expression))
}

fn first_parameter(function: &SyntaxNode) -> Option<String> {
    let list = parameter_list(function).or_else(|| first_of(&parts(function), "identifier"))?;
    let written = text(first_identifier(list)?);
    let rest = text(list).trim_start_matches('(').starts_with("...");
    let pattern = text(list).trim_start_matches('(').starts_with(['{', '[']);
    (!rest && !pattern).then_some(written)
}

/// The value of a body whose only statement returns it.
fn returned(body: &SyntaxNode) -> Option<&SyntaxNode> {
    let statements = statements(first_of(&parts(body), "functionBody").unwrap_or(body));
    let [only] = statements.as_slice() else {
        return None;
    };
    let statement = parts(only).first().copied()?;
    if statement.kind != "returnStatement" {
        return None;
    }
    let sequence = first_of(&parts(statement), "expressionSequence")?;
    match parts(sequence).as_slice() {
        [value] => Some(value),
        _ => None,
    }
}

/// The table that `body` reads by `parameter`: `table[c]`, `table[c] ?? c` or `table[c] || c`.
fn lookup<'t>(body: &'t SyntaxNode, parameter: &str) -> Option<&'t SyntaxNode> {
    let value = strip(body);
    let inner = parts(value);
    if inner.len() == BINARY_PARTS && matches!(text(inner[1]).as_str(), "??" | "||") {
        let table = lookup(inner[0], parameter)?;
        return (text(strip(inner[2])) == parameter).then_some(table);
    }
    if inner.len() != INDEXED_PARTS || text(inner[1]) != "[" || text(inner[3]) != "]" {
        return None;
    }
    let key = parts(inner[2]);
    let by_match = matches!(key.as_slice(), [key] if text(strip(key)) == parameter);
    by_match.then(|| strip(inner[0]))
}

/// The characters that an object literal gives their own entity; none when a value of it is not
/// an entity or a key is computed, spread or a method.
fn literal_table(table: &SyntaxNode) -> Option<Covered> {
    let [literal] = parts(table)[..] else {
        return None;
    };
    if literal.kind != "objectLiteral" {
        return None;
    }
    let mut covered = Covered::default();
    for property in literal.children.iter().filter(|child| !matches!(text(child).as_str(), "{" | "}" | ",")) {
        let (key, value) = property_of(property)?;
        let character = single_character(&key);
        match character.map(Covered::of) {
            Some(special) if special != Covered::default() => {
                if !character.is_some_and(|character| stands_for(&value, character)) {
                    return None;
                }
                covered = covered.with(special);
            }
            _ if is_entity(&value) => {}
            _ => return None,
        }
    }
    Some(covered)
}

/// The key and the text of a `key: "value"` property.
fn property_of(property: &SyntaxNode) -> Option<(String, String)> {
    let inner = parts(property);
    if property.kind != "propertyAssignment" || inner.len() != BINARY_PARTS || text(inner[1]) != ":" {
        return None;
    }
    let written = text(inner[0]);
    if inner[0].kind != "propertyName" || written.starts_with('[') {
        return None;
    }
    let key = unquoted(&written).unwrap_or(written);
    Some((key, unquoted(&text(strip(inner[2])))?))
}

/// Whether a text is one character reference, such as `&#96;`.
fn is_entity(written: &str) -> bool {
    written
        .strip_prefix('&')
        .and_then(|rest| rest.strip_suffix(';'))
        .is_some_and(|name| {
            let name = name.strip_prefix('#').unwrap_or(name);
            !name.is_empty() && name.chars().all(|character| character.is_ascii_alphanumeric())
        })
}

/// The name, declaration and entities of a `const name = { ... }` element that is not exported.
fn constant_table(element: &SyntaxNode) -> Option<Table<'_>> {
    let [statement] = parts(element)[..] else {
        return None;
    };
    let [variables] = parts(statement)[..] else {
        return None;
    };
    if variables.kind != "variableStatement" {
        return None;
    }
    let list = first_of(&parts(variables), "variableDeclarationList")?;
    // The TypeScript grammar puts `const` beside the list, the JavaScript grammar inside it.
    let constant = [variables, list]
        .iter()
        .any(|node| first_of(&parts(node), "varModifier").is_some_and(|modifier| text(modifier) == "const"));
    let declarations: Vec<&SyntaxNode> = parts(list).into_iter().filter(|part| part.kind == "variableDeclaration").collect();
    let ([declaration], true) = (declarations.as_slice(), constant) else {
        return None;
    };
    let declaration = *declaration;
    let written = parts(declaration);
    let (name, value) = (written.first()?, written.last()?);
    let covered = literal_table(unfrozen(strip(value)))?;
    Some(Table { name: text(name), declaration, covered })
}

/// The object of `Object.freeze(object)`, or `value` itself.
fn unfrozen(value: &SyntaxNode) -> &SyntaxNode {
    let [callee, arguments] = parts(value)[..] else {
        return value;
    };
    match call_values(arguments).as_slice() {
        [object] if text(callee) == "Object.freeze" => object,
        _ => value,
    }
}

/// Finds the names that a file uses in another way than reading them by key, in one walk for all
/// the tables: a walk for each table makes a file of many constant objects slow.
struct Uses<'t> {
    declarations: HashMap<*const SyntaxNode, &'t str>,
}

impl<'t> Uses<'t> {
    /// The names that `program` uses besides a read by key and their one declaration of `tables`.
    fn misused(program: &SyntaxNode, tables: &'t [Table<'t>]) -> HashSet<String> {
        let mut found = HashSet::new();
        let mut names = HashSet::new();
        found.extend(tables.iter().filter(|table| !names.insert(&table.name)).map(|table| table.name.clone()));
        let declarations = tables.iter().map(|table| (std::ptr::from_ref(table.declaration), table.name.as_str())).collect();
        Self { declarations }.collect(program, &mut found);
        found
    }

    fn collect(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        if let Some(name) = self.declarations.get(&std::ptr::from_ref(node)) {
            return self.declaration(node, name, found);
        }
        if SKIPPED.contains(&node.kind.as_str()) || matches!(node.kind.as_str(), "propertyName" | "asExpression") {
            return;
        }
        let inner = parts(node);
        if node.children.is_empty() || writes(&inner) {
            return mentions(node, found);
        }
        if inner.len() == INDEXED_PARTS && text(inner[1]) == "[" {
            self.read_by_key(inner[0], found);
            return self.collect(inner[2], found);
        }
        if is_member(&inner) {
            return self.collect(inner[0], found);
        }
        node.children.iter().for_each(|child| self.collect(child, found));
    }

    /// The declaration of the table `name`: its name is no use of it, and what its value mentions
    /// is a use of any other table.
    fn declaration(&self, node: &SyntaxNode, name: &str, found: &mut HashSet<String>) {
        let mut others = HashSet::new();
        if writes(&parts(node)) {
            mentions(node, &mut others);
        } else {
            node.children.iter().for_each(|child| self.collect(child, &mut others));
        }
        others.remove(name);
        found.extend(others);
        node.children.iter().skip(1).for_each(|child| self.collect(child, found));
    }

    /// The object of an access by key: the one name it consists of is read as a table is.
    fn read_by_key(&self, object: &SyntaxNode, found: &mut HashSet<String>) {
        let mut others = HashSet::new();
        self.collect(object, &mut others);
        others.remove(&text(strip(object)));
        found.extend(others);
    }
}

/// Whether the parts assign, delete, increment or decrement.
fn writes(inner: &[&SyntaxNode]) -> bool {
    let assigns = inner.len() == BINARY_PARTS && (text(inner[1]) == "=" || inner[1].kind == "assignmentOperator");
    let changes = inner.iter().any(|part| part.children.is_empty() && matches!(text(part).as_str(), "delete" | "++" | "--"));
    assigns || changes
}

/// Adds every identifier below `node`.
fn mentions(node: &SyntaxNode, found: &mut HashSet<String>) {
    if node.children.is_empty() {
        if node.kind == "Identifier" {
            found.insert(text(node));
        }
        return;
    }
    node.children.iter().for_each(|child| mentions(child, found));
}
