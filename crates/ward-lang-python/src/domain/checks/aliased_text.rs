//! A text pattern over the tokens of a node after the names it calls are replaced by what they
//! stand for: aliases of callees, imports and locals that hold a quoted identifier.
use crate::domain::syntax::ASSIGNMENT_PARTS;
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use crate::domain::flow::{
    Aliases, Callee, Parameters, Range, close_of, f_string_calls, import_aliases, literal_bindings,
    resolve_callee, split_tokens,
};
use crate::domain::fstring::{is_f_string, names};
use crate::domain::syntax::{text, tokens, words};
use std::collections::{BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::regex::JavaRegex;

/// The tokens of `dict.items()`, `dict.keys()` or `dict.values()`: the dictionary, a dot, the method and the empty parentheses.
const VIEW_TOKENS: usize = 5;
/// The index of the `(` in `"sep".join(...)`: the string, a dot, `join` and then the parenthesis.
const JOIN_OPEN_INDEX: usize = 3;
/// The index of the first token of the argument of `"sep".join(...)`, after the parenthesis.
const JOIN_ARGUMENT_START: usize = 4;
/// The tokens of `target["key"]`: the name, the bracket, the key and the closing bracket.
const SUBSCRIPT_TARGET_TOKENS: usize = 4;

const QUOTE: &str =
    "(?:[\\w.]*\\.ops|schema_editor|[\\w.]*\\.schema_editor)\\.quote_name\\([\\w.]+\\)";
const STRING: &str = "(?:\"[^\"]*\"|'[^']*')";
const QUOTED: &str = "schema_editor.quote_name(x)";
const QUOTED_DICT: &str = "{\"k\":schema_editor.quote_name(x)}";

static SELF_QUOTE: Pattern = Pattern::new(|| java_pattern("(?<![\\w.])self\\.quote_name\\("));
static IDENTIFIER: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*$"));
static DOTTED: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*(?:\\.[A-Za-z_]\\w*)+$"));
static BASE: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*(\\.[A-Za-z_]\\w*)*$"));
static STRING_TOKEN: Pattern = Pattern::new(|| java_pattern(&format!("^{STRING}$")));
static SANITIZED: Pattern = Pattern::new(|| {
    java_pattern(&format!(
        "^(?:{QUOTE}|\"[^\"]*\"\\.join\\(\\[?{QUOTE}for\\w+in[\\w.]+\\]?\\))$"
    ))
});
static DICT: Pattern = Pattern::new(|| {
    let entry = format!("{STRING}:(?:{QUOTE}|{STRING}),?");
    java_pattern(&format!("^\\{{(?:{entry})+\\}}$"))
});
static VALUE: Pattern = Pattern::new(|| java_pattern(&format!("^(?:{QUOTE}|{STRING})$")));

static CHOICE_FIELD: Pattern =
    Pattern::new(|| java_pattern(&format!("\\{{{STRING} if [^{{}}]+? else {STRING}\\}}")));

type Names = HashMap<String, String>;

// ---- callee aliases ----

fn prune(node: &SyntaxNode, root: &SyntaxNode) -> SyntaxNode {
    let nested = node.kind == "funcdef" && !std::ptr::eq(node, root);
    SyntaxNode {
        kind: node.kind.clone(),
        span: node.span,
        fields: node.fields.clone(),
        children: node
            .children
            .iter()
            .filter(|child| !(nested && child.kind == "block"))
            .map(|child| prune(child, root))
            .collect(),
    }
}

fn bind(target: &[String], value: &SyntaxNode, aliases: &mut Names) {
    let dotted = words(value).join("");
    if target.len() == 1 && IDENTIFIER.is_match(&target[0]) && DOTTED.is_match(&dotted) {
        aliases.insert(target[0].clone(), dotted);
    }
}

fn collect_aliases(node: &SyntaxNode, aliases: &mut Names) {
    if node.kind == "expr_stmt" && node.children.len() == ASSIGNMENT_PARTS && text(&node.children[1]) == "=" {
        bind(&words(&node.children[0]), &node.children[2], aliases);
    }
    for child in &node.children {
        collect_aliases(child, aliases);
    }
}

fn own_aliases(scope: &SyntaxNode) -> Names {
    let mut aliases = Names::new();
    collect_aliases(scope, &mut aliases);
    let bound = literal_bindings(scope);
    aliases.retain(|name, _| bound.get(name).copied().unwrap_or(0) == 1);
    aliases
}

fn parameter_names(function: &SyntaxNode) -> HashSet<String> {
    Parameters::of(function, &[], &Default::default())
        .accesses
        .into_iter()
        .map(|access| access.name.into())
        .collect()
}

fn inner_aliases(function: &SyntaxNode, outer: &Names) -> Names {
    let scope = prune(function, function);
    let parameters = parameter_names(function);
    let bound = literal_bindings(&scope);
    let mut visible = outer.clone();
    visible.retain(|name, _| !bound.contains_key(name) && !parameters.contains(name));
    let mut own = own_aliases(&scope);
    own.retain(|name, _| !parameters.contains(name));
    visible.extend(own);
    visible
}

// ---- the resolved text ----

#[derive(Clone)]
struct Scope {
    aliases: Names,
    locals: Names,
    editor: bool,
}

fn callee_text(name: &str, aliases: &Names, imports: &Aliases) -> String {
    let real = resolve_callee(
        &Callee {
            name: name.to_owned(),
            qualifier: String::new(),
        },
        aliases,
        imports,
    );
    if real.qualifier.is_empty() {
        name.to_owned()
    } else {
        format!("{}.{}", real.qualifier, real.name)
    }
}

fn in_f_string(literal: &str, scope: &Scope, imports: &Aliases) -> String {
    let mut out = literal.to_owned();
    for name in scope.aliases.keys() {
        let real = callee_text(name, &scope.aliases, imports);
        out = out.replace(&format!("{{{name}("), &format!("{{{real}("));
    }
    for (name, value) in &scope.locals {
        out = out.replace(&format!("{{{name}}}"), &format!("{{{value}}}"));
    }
    out
}

/// The f-string without the fields that choose between two literals, as `{'ON' if on else 'OFF'}`.
fn without_choice_fields(literal: &str) -> String {
    let chars: Vec<char> = literal.chars().collect();
    let mut out = String::new();
    let mut last = 0;
    for (from, to) in CHOICE_FIELD.find_all(literal) {
        let field: String = chars[from..to].iter().collect();
        // a second `else` means a nested choice, whose first branches may be variables
        if field.split_whitespace().filter(|word| *word == "else").count() == 1 {
            out.extend(&chars[last..from]);
            last = to;
        }
    }
    out.extend(&chars[last..]);
    out
}

/// The start of each `'a' if test else 'b'`, also in parentheses, by its first token's offset:
/// the first token becomes a safe value, the rest vanish.
fn literal_choices(node: &SyntaxNode, replaced: &mut HashMap<usize, String>) {
    if wraps_literal_choice(node) {
        let all = tokens(node);
        for token in &all {
            replaced.insert(token.span.start_offset(), String::new());
        }
        replaced.insert(all[0].span.start_offset(), QUOTED.to_owned());
        return;
    }
    for child in &node.children {
        literal_choices(child, replaced);
    }
}

/// Whether `node` is a choice between two literals, alone or in parentheses.
fn wraps_literal_choice(node: &SyntaxNode) -> bool {
    match node.children.as_slice() {
        [only] => wraps_literal_choice(only),
        [open, inner, close] if text(open) == "(" && text(close) == ")" => wraps_literal_choice(inner),
        _ => is_literal_choice(node),
    }
}

fn is_literal_choice(node: &SyntaxNode) -> bool {
    let [yes, keyword, _, other, no] = node.children.as_slice() else {
        return false;
    };
    let literal = |side: &SyntaxNode| matches!(words(side).as_slice(), [one] if STRING_TOKEN.is_match(one));
    node.kind == "test" && text(keyword) == "if" && text(other) == "else" && literal(yes) && literal(no)
}

fn token_text(all: &[&SyntaxNode], index: usize, scope: &Scope, imports: &Aliases) -> String {
    let word = text(all[index]);
    if is_f_string(word) {
        return without_choice_fields(&in_f_string(word, scope, imports));
    }
    let called = all.get(index + 1).is_some_and(|next| text(next) == "(");
    let member = index > 0 && text(all[index - 1]) == ".";
    if member {
        word.to_owned()
    } else if called {
        callee_text(word, &scope.aliases, imports)
    } else {
        scope
            .locals
            .get(word)
            .cloned()
            .unwrap_or_else(|| word.to_owned())
    }
}

fn resolved(node: &SyntaxNode, scope: &Scope, imports: &Aliases) -> String {
    let all = tokens(node);
    let mut joins = quoted_joins(node, &scope.locals);
    literal_choices(node, &mut joins);
    let mut out = String::new();
    for (index, token) in all.iter().enumerate() {
        match joins.get(&token.span.start_offset()) {
            Some(joined) => out.push_str(joined),
            None => out.push_str(&token_text(&all, index, scope, imports)),
        }
    }
    if scope.editor {
        replace_self_quote(&out)
    } else {
        out
    }
}

fn replace_self_quote(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut last = 0;
    for (from, to) in SELF_QUOTE.find_all(text) {
        out.extend(&chars[last..from]);
        out.push_str("schema_editor.quote_name(");
        last = to;
    }
    out.extend(&chars[last..]);
    out
}

// ---- quoted joins ----

fn is_loop(inside: &[String], dicts: &HashSet<&str>) -> bool {
    let listed = !inside.is_empty()
        && inside[0] == "["
        && close_of(inside, 0) == Some(inside.len() - 1)
        && inside[inside.len() - 1] == "]";
    let looped = if listed {
        &inside[1..inside.len() - 1]
    } else {
        inside
    };
    let clauses = split_tokens(looped, Range::new(0, looped.len()), "for");
    if clauses.len() != 2 {
        return false;
    }
    let rest = &looped[clauses[1].from..clauses[1].to];
    let sides = split_tokens(rest, Range::new(0, rest.len()), "in");
    if sides.len() != 2 {
        return false;
    }
    let variables: Vec<&String> = rest[sides[0].from..sides[0].to]
        .iter()
        .filter(|token| *token != ",")
        .collect();
    let view = &rest[sides[1].from..sides[1].to];
    let element = &looped[clauses[0].from..clauses[0].to];
    is_view(view, &variables, dicts) && is_element(element, &variables)
}

fn is_view(view: &[String], variables: &[&String], dicts: &HashSet<&str>) -> bool {
    let named = variables.iter().all(|v| IDENTIFIER.is_match(v));
    let shaped = view.len() == VIEW_TOKENS
        && dicts.contains(view[0].as_str())
        && view[1] == "."
        && ["items", "keys", "values"].contains(&view[2].as_str())
        && view[3] == "("
        && view[4] == ")";
    let expected = if view.get(2).is_some_and(|word| word == "items") {
        2
    } else {
        1
    };
    named && shaped && variables.len() == expected
}

fn is_element(element: &[String], variables: &[&String]) -> bool {
    !element.is_empty() && element.iter().all(|token| is_part(token, variables))
}

fn is_part(token: &str, variables: &[&String]) -> bool {
    if is_f_string(token) {
        let chars: Vec<char> = token.chars().collect();
        return f_string_calls(&chars).is_empty()
            && names(&chars)
                .iter()
                .all(|usage| variables.iter().any(|v| **v == usage.name));
    }
    variables.iter().any(|v| v.as_str() == token)
        || STRING_TOKEN.is_match(token)
        || ["+", "%", "(", ")", ","].contains(&token)
}

fn is_quoted_join(items: &[String], dicts: &HashSet<&str>) -> bool {
    let Some(last) = items.len().checked_sub(1) else {
        return false;
    };
    if items.len() <= JOIN_ARGUMENT_START
        || !STRING_TOKEN.is_match(&items[0])
        || items[1] != "."
        || items[2] != "join"
        || items[3] != "("
        || close_of(items, JOIN_OPEN_INDEX) != Some(last)
    {
        return false;
    }
    is_loop(&items[JOIN_ARGUMENT_START..last], dicts)
}

fn collect_joins<'t>(node: &'t SyntaxNode, dicts: &HashSet<&str>, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == "atom_expr" && is_quoted_join(&words(node), dicts) {
        found.push(node);
        return;
    }
    for child in &node.children {
        collect_joins(child, dicts, found);
    }
}

/// The tokens of each `", ".join(... for ... in <dict>.items())` over a dict of quoted
/// identifiers, by start offset: the first token becomes a quoted identifier, the rest vanish.
fn quoted_joins(node: &SyntaxNode, locals: &Names) -> HashMap<usize, String> {
    let dicts: HashSet<&str> = locals
        .iter()
        .filter(|(_, value)| value.as_str() == QUOTED_DICT)
        .map(|(name, _)| name.as_str())
        .collect();
    let mut replaced = HashMap::new();
    if dicts.is_empty() {
        return replaced;
    }
    let mut joins = Vec::new();
    collect_joins(node, &dicts, &mut joins);
    for join in joins {
        let all = tokens(join);
        for token in &all {
            replaced.insert(token.span.start_offset(), String::new());
        }
        replaced.insert(all[0].span.start_offset(), QUOTED.to_owned());
    }
    replaced
}

// ---- quoted dicts ----

fn is_literal_key(target: &[String]) -> bool {
    target.len() == SUBSCRIPT_TARGET_TOKENS && target[1] == "[" && target[3] == "]" && STRING_TOKEN.is_match(&target[2])
}

fn collect_safe(
    node: &SyntaxNode,
    resolve: &dyn Fn(&SyntaxNode) -> String,
    counts: &mut HashMap<String, usize>,
) {
    if node.kind == "expr_stmt" && node.children.len() == ASSIGNMENT_PARTS && text(&node.children[1]) == "=" {
        let target = words(&node.children[0]);
        if is_literal_key(&target) && VALUE.is_whole_match(&resolve(&node.children[2])) {
            *counts.entry(target[0].clone()).or_insert(0) += 1;
        }
    }
    for child in &node.children {
        collect_safe(child, resolve, counts);
    }
}

fn touched(all: &[String], index: usize) -> bool {
    let before = if index > 0 {
        all[index - 1].as_str()
    } else {
        ""
    };
    let after = all.get(index + 1).map_or("", String::as_str);
    let augmented = after.chars().count() > 1
        && after.ends_with('=')
        && !["==", "!=", "<=", ">="].contains(&after);
    let method = all.get(index + 2).map_or("", String::as_str);
    let mutating = after == "." && !["items", "keys", "values"].contains(&method);
    mutating || augmented || (["(", ","].contains(&before) && [")", ","].contains(&after))
}

fn grows_safely(all: &[String], name: &str, bound: i32, safe: usize) -> bool {
    let indexed = all
        .windows(2)
        .filter(|pair| pair[0] == name && pair[1] == "[")
        .count();
    let changed = (0..all.len()).any(|index| all[index] == name && touched(all, index));
    i64::from(bound) == 1 + 2 * i64::try_from(safe).unwrap_or(0) && indexed == safe && !changed
}

// ---- sanitized locals ----

struct Facts {
    bound: HashMap<String, i32>,
    parameters: HashSet<String>,
    words: Vec<String>,
}

fn read(
    value: &SyntaxNode,
    found: &Names,
    aliases: &Names,
    imports: &Aliases,
    editor: bool,
) -> String {
    let scope = Scope {
        aliases: aliases.clone(),
        locals: found.clone(),
        editor,
    };
    resolved(value, &scope, imports)
}

fn classify(name: &str, value: &SyntaxNode, state: &mut Pass<'_>) {
    let source = read(
        value,
        state.found,
        state.aliases,
        state.imports,
        state.editor,
    );
    let bound = state.facts.bound.get(name).copied().unwrap_or(0);
    let safe = state.safe.get(name).copied().unwrap_or(0);
    if bound == 1 && SANITIZED.is_whole_match(&source) {
        state.found.insert(name.to_owned(), QUOTED.to_owned());
    } else if DICT.is_whole_match(&source) && grows_safely(&state.facts.words, name, bound, safe) {
        state.found.insert(name.to_owned(), QUOTED_DICT.to_owned());
    }
}

struct Pass<'a> {
    found: &'a mut Names,
    safe: HashMap<String, usize>,
    aliases: &'a Names,
    imports: &'a Aliases,
    editor: bool,
    facts: &'a Facts,
}

fn collect_locals(node: &SyntaxNode, state: &mut Pass<'_>) {
    let parts = &node.children;
    if node.kind == "expr_stmt" && parts.len() == ASSIGNMENT_PARTS && text(&parts[1]) == "=" {
        let target = words(&parts[0]);
        if target.len() == 1 && !state.facts.parameters.contains(&target[0]) {
            classify(&target[0], &parts[2], state);
        }
    }
    for child in parts {
        collect_locals(child, state);
    }
}

fn sanitized_locals(
    function: &SyntaxNode,
    aliases: &Names,
    imports: &Aliases,
    editor: bool,
) -> Names {
    let scope = prune(function, function);
    let facts = Facts {
        bound: literal_bindings(&scope),
        parameters: parameter_names(function),
        words: words(&scope),
    };
    let mut found = Names::new();
    loop {
        let known = found.len();
        let mut safe = HashMap::new();
        let resolve = |value: &SyntaxNode| read(value, &found, aliases, imports, editor);
        collect_safe(&scope, &resolve, &mut safe);
        let mut state = Pass {
            found: &mut found,
            safe,
            aliases,
            imports,
            editor,
            facts: &facts,
        };
        collect_locals(&scope, &mut state);
        if found.len() == known {
            return found;
        }
    }
}

// ---- the check ----

fn base_texts(definition: &SyntaxNode) -> Vec<String> {
    let all: Vec<String> = definition
        .children
        .iter()
        .filter(|child| child.kind != "block")
        .flat_map(|child| tokens(child))
        .map(|token| text(token).to_owned())
        .collect();
    let (Some(open), Some(close)) = (
        all.iter().position(|t| t == "("),
        all.iter().rposition(|t| t == ")"),
    ) else {
        return Vec::new();
    };
    if close < open {
        return Vec::new();
    }
    all[open + 1..close]
        .join("")
        .split(',')
        .filter(|base| BASE.is_whole_match(base))
        .map(str::to_owned)
        .collect()
}

fn is_schema_editor(definition: &SyntaxNode) -> bool {
    base_texts(definition).iter().any(|base| {
        let tail = base.rsplit('.').next().unwrap_or(base);
        tail.ends_with("SchemaEditor")
    })
}

fn inner_scope(node: &SyntaxNode, scope: &Scope, imports: &Aliases) -> Scope {
    match node.kind.as_str() {
        "funcdef" => {
            let aliases = inner_aliases(node, &scope.aliases);
            let locals = sanitized_locals(node, &aliases, imports, scope.editor);
            Scope {
                aliases,
                locals,
                editor: scope.editor,
            }
        }
        "classdef" => Scope {
            aliases: scope.aliases.clone(),
            locals: Names::new(),
            editor: is_schema_editor(node),
        },
        _ => scope.clone(),
    }
}

fn candidates<'t>(
    node: &'t SyntaxNode,
    scope: &Scope,
    kinds: &BTreeSet<String>,
    imports: &Aliases,
    out: &mut Vec<(&'t SyntaxNode, Scope)>,
) {
    if kinds.contains(node.kind.as_str()) {
        out.push((node, scope.clone()));
    }
    let inner = inner_scope(node, scope, imports);
    for child in &node.children {
        candidates(child, &inner, kinds, imports, out);
    }
}

/// A node of `kinds` whose text, with aliased names resolved, matches `pattern`.
pub fn aliased_text(kinds: BTreeSet<String>, pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _unit| {
        let imports = import_aliases(root, None);
        let outer = Scope {
            aliases: own_aliases(&prune(root, root)),
            locals: Names::new(),
            editor: false,
        };
        let mut found = Vec::new();
        candidates(root, &outer, &kinds, &imports, &mut found);
        found
            .into_iter()
            .filter(|(node, scope)| pattern.is_match(&resolved(node, scope, &imports)))
            .map(|(node, _)| Hit::at(node.span))
            .collect()
    })
}
