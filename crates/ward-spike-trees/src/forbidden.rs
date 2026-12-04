//! Criterion 2 of the spike: a minimal `forbidden-node` check over the rebuilt trees, run on the
//! fixtures of every Java and Python rule whose body is `check = "forbidden-node"`, and compared
//! with `expected.txt`. It follows `ForbiddenNodeCheck`, `NodeFilter`, `Declaration` and
//! `SyntaxWalk` of ward-analysis-engine, for the options those rules use. Rule files whose name
//! starts with `semgrep` are never opened (clean-room rule).

use crate::{java, python};
use fancy_regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The `SyntaxNode` a rule sees.
pub struct Node {
    kind: String,
    line: usize,
    col: usize,
    /// Start index in code points (`Span.startOffset`).
    start: i64,
    /// The `text` field: tokens and comments have one, empty rules do not.
    text: Option<String>,
    children: Vec<Node>,
}

fn token_text(chars: &[char], t: &python::Tok) -> String {
    let n = chars.len() as i64;
    if t.start < n && t.stop < n {
        chars[t.start.max(0) as usize..=(t.stop.max(t.start - 1)) as usize]
            .iter()
            .collect()
    } else {
        "<EOF>".into()
    }
}

fn from_python(n: &python::N, chars: &[char]) -> Node {
    match n {
        python::N::Tok(t) => Node {
            kind: t.kind.clone(),
            line: t.line,
            col: t.col + 1,
            start: t.start,
            text: Some(token_text(chars, t)),
            children: vec![],
        },
        python::N::Rule(kind, children) => {
            let span = python::rule_span(n);
            let start = python::first(n).map_or(0, |t| t.start);
            let children = children.iter().map(|c| from_python(c, chars)).collect();
            Node {
                kind: kind.clone(),
                line: span.0,
                col: span.1,
                start,
                text: None,
                children,
            }
        }
    }
}

fn from_java(n: &java::J, chars: &[char]) -> Node {
    match n {
        java::J::T(t) => Node {
            kind: t.kind.clone(),
            line: t.line,
            col: t.col + 1,
            start: t.start,
            text: Some(token_text(chars, t)),
            children: vec![],
        },
        java::J::C(start, span) => Node {
            kind: "comment".into(),
            line: span.0,
            col: span.1,
            start: *start,
            text: Some(String::new()),
            children: vec![],
        },
        java::J::E(kind, t) => Node {
            kind: (*kind).into(),
            line: t.line,
            col: t.col + 1,
            start: t.start,
            text: None,
            children: vec![],
        },
        java::J::R(kind, children) => {
            let span = java::span_of(n);
            let start = java::first_index(n).unwrap_or(0);
            let children = children.iter().map(|c| from_java(c, chars)).collect();
            Node {
                kind: (*kind).into(),
                line: span.0,
                col: span.1,
                start,
                text: None,
                children,
            }
        }
    }
}

/// Parses a fixture into the rule tree, and tells whether tree-sitter saw a syntax error.
pub fn tree(path: &Path, text: &str) -> (Node, bool) {
    let python = path.extension().is_some_and(|e| e == "py");
    let mut parser = tree_sitter::Parser::new();
    let language: tree_sitter::Language = if python {
        tree_sitter_python::LANGUAGE.into()
    } else {
        tree_sitter_java::LANGUAGE.into()
    };
    parser.set_language(&language).expect("grammar version");
    let parsed = if text.contains('\0') {
        text.replace('\0', "\u{1}")
    } else {
        text.to_string()
    };
    let ts = parser.parse(&parsed, None).expect("parse");
    let src = python::Src::new(text);
    let chars: Vec<char> = text.chars().collect();
    let node = if python {
        from_python(&python::shape(ts.root_node(), &src), &chars)
    } else {
        from_java(&java::shape(ts.root_node(), &src), &chars)
    };
    (node, ts.root_node().has_error())
}

// ---------------------------------------------------------------------------------------------
// SyntaxWalk.

fn leaves<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
    if n.children.is_empty() {
        if n.text.is_some() && n.kind != "comment" {
            out.push(n);
        }
        return;
    }
    for c in &n.children {
        leaves(c, out);
    }
}

fn text(n: &Node) -> String {
    let mut l = Vec::new();
    leaves(n, &mut l);
    l.iter().map(|x| x.text.as_deref().unwrap_or("")).collect()
}

fn first_leaf(n: &Node) -> Option<&Node> {
    let mut l = Vec::new();
    leaves(n, &mut l);
    l.first().copied()
}

// ---------------------------------------------------------------------------------------------
// Java regex dialect.

/// Rewrites the Java escapes whose meaning differs in the regex crate: `\w`, `\d`, `\s` are
/// ASCII in Java and Unicode here.
fn java_regex(p: &str) -> String {
    let mut out = String::new();
    let mut class = 0;
    let mut chars = p.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let Some(n) = chars.next() else { break };
                let (inner, outer) = match n {
                    'w' => ("0-9A-Za-z_", "[0-9A-Za-z_]"),
                    'd' => ("0-9", "[0-9]"),
                    's' => (" \\t\\n\\x0B\\f\\r", "[ \\t\\n\\x0B\\f\\r]"),
                    'W' if class == 0 => ("", "[^0-9A-Za-z_]"),
                    'D' if class == 0 => ("", "[^0-9]"),
                    'S' if class == 0 => ("", "[^ \\t\\n\\x0B\\f\\r]"),
                    'Z' if class == 0 => ("", "(?=\\n?\\z)"),
                    _ => {
                        out.push('\\');
                        out.push(n);
                        continue;
                    }
                };
                out.push_str(if class > 0 { inner } else { outer });
            }
            '[' => {
                class += 1;
                out.push(c);
                if chars.peek() == Some(&'^') {
                    out.push(chars.next().unwrap());
                }
                if chars.peek() == Some(&']') {
                    out.push_str("\\]");
                    chars.next();
                }
            }
            ']' if class > 0 => {
                class -= 1;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn compile(p: &str) -> Result<Regex, String> {
    Regex::new(&java_regex(p)).map_err(|e| format!("regex {p:?}: {e}"))
}

fn find(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

// ---------------------------------------------------------------------------------------------
// The check.

const KEYWORDS: &[&str] = &[
    "assert",
    "new",
    "if",
    "for",
    "while",
    "do",
    "return",
    "throw",
    "try",
    "switch",
    "synchronized",
    "catch",
    "else",
    "super",
];
const FUNCTIONS: &[&str] = &["funcdef", "methodDeclaration", "constructorDeclaration"];

struct Table {
    kinds: HashSet<String>,
    texts: BTreeMap<String, Vec<String>>,
}

struct Rule {
    kinds: Vec<String>,
    modifiers: Vec<String>,
    not_modifiers: Vec<String>,
    inside: Vec<String>,
    not_inside: Vec<String>,
    sources: String,
    text: Option<(String, Regex)>,
    with_child: Vec<String>,
    parent: Vec<String>,
    parent_path: String,
    not_parent_path: String,
    parent_text: Option<Regex>,
    not_parent_text: Option<Regex>,
    not_root_text: Option<Regex>,
    scope_text: String,
    not_scope_text: String,
    ancestor_kinds: Vec<String>,
    not_ancestor_text: Option<Regex>,
}

const KNOWN: &[&str] = &[
    "check",
    "message",
    "kinds",
    "modifiers",
    "not-modifiers",
    "inside",
    "not-inside",
    "sources",
    "text",
    "with-child",
    "parent",
    "parent-path",
    "not-parent-path",
    "parent-text",
    "not-parent-text",
    "not-root-text",
    "scope-text",
    "not-scope-text",
    "ancestor-kinds",
    "not-ancestor-text",
];

fn strings(t: &toml::Table, k: &str) -> Vec<String> {
    t.get(k)
        .and_then(|v| v.as_array())
        .map_or_else(Vec::new, |a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
}

fn string(t: &toml::Table, k: &str) -> String {
    t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn regex(t: &toml::Table, k: &str) -> Result<Option<Regex>, String> {
    t.get(k).and_then(|v| v.as_str()).map(compile).transpose()
}

impl Rule {
    fn parse(body: &toml::Table) -> Result<Rule, String> {
        if let Some(k) = body.keys().find(|k| !KNOWN.contains(&k.as_str())) {
            return Err(format!("option {k} not ported"));
        }
        let text = match body.get("text").and_then(|v| v.as_str()) {
            Some(p) => Some((p.to_string(), compile(p)?)),
            None => None,
        };
        Ok(Rule {
            kinds: strings(body, "kinds"),
            modifiers: strings(body, "modifiers"),
            not_modifiers: strings(body, "not-modifiers"),
            inside: strings(body, "inside"),
            not_inside: strings(body, "not-inside"),
            sources: body
                .get("sources")
                .and_then(|v| v.as_str())
                .unwrap_or("all")
                .to_string(),
            text,
            with_child: strings(body, "with-child"),
            parent: strings(body, "parent"),
            parent_path: string(body, "parent-path"),
            not_parent_path: string(body, "not-parent-path"),
            parent_text: regex(body, "parent-text")?,
            not_parent_text: regex(body, "not-parent-text")?,
            not_root_text: regex(body, "not-root-text")?,
            scope_text: string(body, "scope-text"),
            not_scope_text: string(body, "not-scope-text"),
            ancestor_kinds: strings(body, "ancestor-kinds"),
            not_ancestor_text: regex(body, "not-ancestor-text")?,
        })
    }

    fn run(&self, root: &Node, path: &str, table: &Table) -> Vec<(usize, usize)> {
        if !sources_admit(&self.sources, path) {
            return vec![];
        }
        let plain: HashSet<&str> = self.kinds.iter().map(|k| parent_of(k)).collect();
        let mut out = Vec::new();
        let mut ancestors = Vec::new();
        self.walk(root, &mut ancestors, &plain, table, &mut out);
        out
    }

    fn walk<'n>(
        &self,
        n: &'n Node,
        up: &mut Vec<&'n Node>,
        plain: &HashSet<&str>,
        table: &Table,
        out: &mut Vec<(usize, usize)>,
    ) {
        if plain.contains(n.kind.as_str()) && self.admits(n, up, table) {
            out.push((n.line, n.col));
        }
        up.push(n);
        for c in &n.children {
            self.walk(c, up, plain, table, out);
        }
        up.pop();
    }

    fn admits(&self, n: &Node, up: &[&Node], table: &Table) -> bool {
        let has_ancestor = |sel: &String| up.iter().any(|a| selects(sel, a));
        self.kinds.iter().any(|s| selects(s, n))
            && (self.inside.is_empty() || self.inside.iter().any(has_ancestor))
            && !self.not_inside.iter().any(has_ancestor)
            && self.modifiers_admit(n, up, table)
            && self.holds(n, up)
    }

    fn modifiers_admit(&self, n: &Node, up: &[&Node], table: &Table) -> bool {
        if self.modifiers.is_empty() && self.not_modifiers.is_empty() {
            return true;
        }
        let present = declaration_modifiers(n, up, &table.kinds);
        let has = |name: &String| {
            table.texts.get(name).map_or_else(
                || present.contains(name),
                |t| t.iter().any(|x| present.contains(x)),
            )
        };
        self.modifiers.iter().all(has) && !self.not_modifiers.iter().any(has)
    }

    fn holds(&self, n: &Node, up: &[&Node]) -> bool {
        let parent = up.last();
        (self.with_child.is_empty() || n.children.iter().any(|c| self.with_child.contains(&c.kind)))
            && (self.parent.is_empty() || parent.is_some_and(|p| self.parent.contains(&p.kind)))
            && (self.parent_path.is_empty() || follows(&self.parent_path, up))
            && (self.not_parent_path.is_empty() || !follows(&self.not_parent_path, up))
            && self
                .parent_text
                .as_ref()
                .is_none_or(|re| parent.is_some_and(|p| find(re, &text(p))))
                && self
                .not_root_text
                .as_ref()
                .is_none_or(|re| up.is_empty() || !find(re, &text(up[0])))
                && self
                .not_parent_text
                .as_ref()
                .is_none_or(|re| parent.is_none_or(|p| !find(re, &text(p))))
                && (self.not_scope_text.is_empty() || !scope_matches(n, up, &self.not_scope_text))
                && (self.scope_text.is_empty() || scope_matches(n, up, &self.scope_text))
                && self.not_ancestor_text.as_ref().is_none_or(|re| {
                    up.iter()
                        .rev()
                        .find(|a| self.ancestor_kinds.contains(&a.kind))
                        .is_none_or(|a| !find(re, &text(a)))
                })
                && self
                .text
                .as_ref()
                .is_none_or(|(p, re)| keyword_starts(p, n) && find(re, &text(n)))
    }
}

fn sources_admit(sources: &str, path: &str) -> bool {
    let test = Regex::new(
        r"(^|/)(test|tests|__tests__|spec|Tests)/|(Test|Tests|Spec)\.(java|kt|swift)$|(^|/)test_[^/]*\.py$|_test\.py$|\.(test|spec)\.[jt]sx?$|(^|/)(populate|seed)(_[^/]*)?\.py$",
    )
    .unwrap();
    let config = Regex::new(r"(^|/)[^/]+\.config\.[cm]?[jt]s$").unwrap();
    match sources {
        "main" => !find(&test, path),
        "test" => find(&test, path),
        "app" => !find(&test, path) && !find(&config, path),
        _ => true,
    }
}

fn separator(s: &str) -> Option<usize> {
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        quoted ^= c == '\'';
        if c == '>' && !quoted {
            return Some(i);
        }
    }
    None
}

fn parent_of(s: &str) -> &str {
    separator(s).map_or(s, |i| &s[..i])
}

fn selects(sel: &str, n: &Node) -> bool {
    match separator(sel) {
        None => sel == n.kind,
        Some(i) => sel[..i] == n.kind && n.children.iter().any(|c| selects(&sel[i + 1..], c)),
    }
}

fn follows(path: &str, up: &[&Node]) -> bool {
    let steps: Vec<&str> = path.split('>').collect();
    if up.len() < steps.len() {
        return false;
    }
    steps
        .iter()
        .enumerate()
        .all(|(i, step)| step.split('|').any(|k| k == up[up.len() - 1 - i].kind))
}

fn alternatives(re: &str) -> Vec<&str> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0i32, 0);
    let b = re.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b'|' if depth == 0 => {
                parts.push(&re[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(&re[start..]);
    parts
}

/// `ForbiddenNodeCheck.keywordStarts`: a pattern whose every alternative starts with `^keyword`
/// only matches nodes whose first token is one of those keywords.
fn keyword_starts(pattern: &str, n: &Node) -> bool {
    let mut keywords = Vec::new();
    for alt in alternatives(pattern) {
        let Some(rest) = alt.strip_prefix('^') else {
            return true;
        };
        let word: String = rest
            .chars()
            .take_while(|c| c.is_ascii_lowercase())
            .collect();
        let after = rest[word.len()..].chars().next();
        if word.is_empty()
            || after.is_some_and(|c| c.is_ascii_alphabetic())
            || !KEYWORDS.contains(&word.as_str())
        {
            return true;
        }
        keywords.push(word);
    }
    first_leaf(n).is_none_or(|l| {
        keywords
            .iter()
            .any(|k| Some(k.as_str()) == l.text.as_deref())
    })
}

fn scope_matches(n: &Node, up: &[&Node], re: &str) -> bool {
    let t = text(n);
    let first: String = t
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
        .collect();
    if up.is_empty() || first.is_empty() {
        return false;
    }
    let scope = up
        .iter()
        .rev()
        .find(|a| FUNCTIONS.contains(&a.kind.as_str()))
        .unwrap_or(&up[0]);
    compile(&re.replace("%name%", &fancy_regex::escape(&first)))
        .is_ok_and(|r| find(&r, &text(scope)))
}

/// `Declaration.of(...).modifiers()`.
fn declaration_modifiers(n: &Node, up: &[&Node], kinds: &HashSet<String>) -> Vec<String> {
    let mut chain: Vec<&Node> = up.to_vec();
    chain.push(n);
    let mut index = if chain.len() > 1 { 1 } else { 0 };
    while index < chain.len() - 1 && !only_modifiers_before(chain[index], n, false, kinds) {
        index += 1;
    }
    let mut out = Vec::new();
    let mut l = Vec::new();
    leaves(chain[index], &mut l);
    for leaf in l {
        if leaf.start >= n.start {
            break;
        }
        out.push(leaf.text.clone().unwrap_or_default());
    }
    for c in &n.children {
        if !kinds.contains(&c.kind) {
            break;
        }
        let mut l = Vec::new();
        leaves(c, &mut l);
        out.extend(l.iter().map(|x| x.text.clone().unwrap_or_default()));
    }
    out
}

fn only_modifiers_before(c: &Node, n: &Node, in_modifier: bool, kinds: &HashSet<String>) -> bool {
    let inside = in_modifier || kinds.contains(&c.kind);
    if !c.children.is_empty() {
        return c
            .children
            .iter()
            .all(|x| only_modifiers_before(x, n, inside, kinds));
    }
    if c.text.is_none() || c.kind == "comment" {
        return true;
    }
    inside || c.start >= n.start
}

// ---------------------------------------------------------------------------------------------
// The fixture run.

fn table(repo: &Path, module: &str, lang: &str) -> Table {
    let path = repo.join(format!(
        "{module}/src/main/resources/rules/modifiers/{lang}.toml"
    ));
    let t: toml::Table = fs::read_to_string(path).unwrap().parse().unwrap();
    let texts = t
        .get("texts")
        .and_then(|v| v.as_table())
        .map(|m| {
            m.iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        strings(m, k)
                            .into_iter()
                            .chain(v.as_str().map(String::from))
                            .collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    Table {
        kinds: strings(&t, "kinds").into_iter().collect(),
        texts,
    }
}

fn rule_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if name.starts_with("semgrep") {
            continue; // clean-room: never opened
        }
        if p.is_dir() {
            rule_files(&p, out);
        } else if name.ends_with(".toml") {
            out.push(p);
        }
    }
}

fn unit_name(file: &Path) -> String {
    let stem = file.file_stem().unwrap().to_string_lossy();
    let own = file.with_file_name(format!("filename-{stem}.txt"));
    let named = if own.is_file() {
        own
    } else {
        file.with_file_name("filename.txt")
    };
    fs::read_to_string(&named).map_or_else(
        |_| file.file_name().unwrap().to_string_lossy().into(),
        |s| s.lines().next().unwrap_or("").trim().to_string(),
    )
}

fn positions(found: &[(usize, usize)]) -> Vec<String> {
    let mut found = found.to_vec();
    found.sort();
    found.dedup();
    found.iter().map(|(l, c)| format!("{l}:{c}")).collect()
}

pub fn run(repo: &Path) -> std::process::ExitCode {
    let mut failed_any = false;
    for (lang, module, ext) in [
        ("java", "ward-lang-jvm", "java"),
        ("python", "ward-lang-python", "py"),
    ] {
        let table = table(repo, module, lang);
        let mut files = Vec::new();
        rule_files(
            &repo.join(format!("{module}/src/main/resources/rules")),
            &mut files,
        );
        files.sort();
        let (mut rules, mut passed, mut skipped) = (0, 0, 0);
        let mut failures: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for f in files {
            let doc: toml::Table = fs::read_to_string(&f).unwrap().parse().unwrap();
            let Some(list) = doc.get("rules").and_then(|v| v.as_array()) else {
                continue;
            };
            for r in list {
                let r = r.as_table().unwrap();
                if r.get("language").and_then(|v| v.as_str()) != Some(lang) {
                    continue;
                }
                let Some(body) = r.get("body").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Ok(body) = body.parse::<toml::Table>() else {
                    continue;
                };
                if body.get("check").and_then(|v| v.as_str()) != Some("forbidden-node") {
                    continue;
                }
                rules += 1;
                let id = r.get("id").unwrap().as_str().unwrap();
                let name = id.split_once('/').unwrap().1;
                let dir = repo.join(format!("ward-cli/src/test/resources/rules/{lang}/{name}"));
                let rule = match Rule::parse(&body) {
                    Ok(rule) => rule,
                    Err(e) => {
                        failures
                            .entry(format!("not ported: {e}"))
                            .or_default()
                            .push(id.into());
                        continue;
                    }
                };
                match check_rule(&rule, &dir, ext, &table) {
                    Outcome::Pass => passed += 1,
                    Outcome::Skip(why) => {
                        skipped += 1;
                        failures
                            .entry(format!("skipped: {why}"))
                            .or_default()
                            .push(id.into());
                    }
                    Outcome::Fail(why, detail) => failures
                        .entry(why)
                        .or_default()
                        .push(format!("{id} [{detail}]")),
                }
            }
        }
        let failed = rules - passed - skipped;
        failed_any |= failed > 0;
        println!(
            "{lang}: {rules} forbidden-node rules, {passed} pass, {failed} fail, {skipped} skipped"
        );
        for (why, ids) in &failures {
            println!("  {} × {why}:", ids.len());
            for id in ids {
                println!("      {id}");
            }
        }
    }
    if failed_any {
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}

enum Outcome {
    Pass,
    Skip(String),
    Fail(String, String),
}

fn check_rule(rule: &Rule, dir: &Path, ext: &str, table: &Table) -> Outcome {
    let mut cases: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.strip_prefix("violating")
                .and_then(|r| r.strip_suffix(&format!(".{ext}")))
                .map(String::from)
        })
        .collect();
    cases.sort();
    if cases.is_empty() {
        return Outcome::Skip("no fixture".into());
    }
    for case in cases {
        if dir.join(format!("options{case}.txt")).is_file() || dir.join("options.txt").is_file() {
            return Outcome::Skip("fixture options".into());
        }
        let expected: Vec<String> = fs::read_to_string(dir.join(format!("expected{case}.txt")))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        for (file, want) in [
            (format!("violating{case}.{ext}"), expected),
            (format!("passing{case}.{ext}"), vec![]),
        ] {
            let path = dir.join(&file);
            let Ok(source) = fs::read_to_string(&path) else {
                continue;
            };
            let (root, error) = tree(&path, &source);
            let got = positions(&rule.run(&root, &unit_name(&path), table));
            let mut sorted_want = want.clone();
            sorted_want.sort_by_key(|p| {
                p.split(':')
                    .map(|x| x.parse::<usize>().unwrap_or(0))
                    .collect::<Vec<_>>()
            });
            if got != sorted_want {
                let why = if error {
                    "fixture has a syntax error for tree-sitter"
                } else {
                    "positions differ"
                };
                return Outcome::Fail(
                    why.into(),
                    format!("{file}: expected {sorted_want:?}, got {got:?}"),
                );
            }
        }
    }
    Outcome::Pass
}
