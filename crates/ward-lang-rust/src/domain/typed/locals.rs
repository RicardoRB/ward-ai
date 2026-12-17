//! The types of the parameters and locals of one Rust function, as written type text: stated, made
//! by a creating expression, returned by a function of the file (through `?`, `unwrap` and
//! `expect`), or the item of a known collection that a `for` loop or an iterator closure binds.
use super::ascii;
use super::names::{UNKNOWN, classify, declared_text, element, of_creation};
use super::returns::ReturnTypes;
use crate::domain::trees::{child, find, is_token, name, text};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

static SUFFIX: LazyLock<StdBuiltin> = LazyLock::new(|| {
    ascii(r"(\?|\.unwrap\(\)|\.unwrap_or_default\(\)|\.expect\([^()]*\))$")
});
static CALL: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^(?:(\w+)\.)?(\w+)\([^()]*\)$"));
static ITEMS: LazyLock<StdBuiltin> =
    LazyLock::new(|| ascii(r"^&?(?:mut)?(\w+)(?:\.(?:iter|iter_mut|into_iter)\(\))?$"));
static CLOSURE: LazyLock<StdBuiltin> =
    LazyLock::new(|| ascii(r"^(\w+)\.(?:iter|iter_mut|into_iter)\(\)\.\w+\(\|&?(\w+)\|"));

/// The type of each parameter and local of `function` whose type is stated, by name. A name that
/// is bound twice with different types is left out.
pub fn of(function: &SyntaxNode, owner: &str, returns: &ReturnTypes) -> BTreeMap<String, String> {
    let mut binder = Binder {
        owner,
        returns,
        found: BTreeMap::new(),
        clashing: BTreeSet::new(),
    };
    binder.bind(function);
    let Binder {
        mut found,
        clashing,
        ..
    } = binder;
    clashing.iter().for_each(|name| {
        found.remove(name);
    });
    found
}

/// Walks a function in source order and records what each binding is.
struct Binder<'a> {
    owner: &'a str,
    returns: &'a ReturnTypes,
    found: BTreeMap<String, String>,
    clashing: BTreeSet<String>,
}

impl Binder<'_> {
    fn bind(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "letStatement" => {
                let ty = self.let_type(node);
                self.declare(child(node, "patternNoTopAlt"), ty);
            }
            "functionParamPattern" => self.declare(child(node, "pattern"), declared_text(node)),
            "iteratorLoopExpression" => self.for_loop(node),
            "expression" => self.closure(&text(node)),
            _ => {}
        }
        node.children.iter().for_each(|c| self.bind(c));
    }

    fn for_loop(&mut self, node: &SyntaxNode) {
        if let (Some(pattern), Some(source)) = (child(node, "pattern"), child(node, "expression")) {
            let ty = self.items(&text(source));
            self.declare(Some(pattern), ty);
        }
    }

    fn closure(&mut self, text: &str) {
        if let Some(found) = CLOSURE.captures(text) {
            let ty = element(self.found.get(&found[1]).map_or("", String::as_str));
            self.record(found[2].to_owned(), ty);
        }
    }

    fn items(&self, source: &str) -> String {
        ITEMS.captures(source).map_or_else(
            || UNKNOWN.to_owned(),
            |items| element(self.found.get(&items[1]).map_or("", String::as_str)),
        )
    }

    fn let_type(&self, node: &SyntaxNode) -> String {
        let stated = declared_text(node);
        if stated != UNKNOWN {
            return stated;
        }
        node.children
            .windows(2)
            .find(|pair| is_token(&pair[0], "'='"))
            .map_or_else(|| UNKNOWN.to_owned(), |pair| self.initializer(&pair[1]))
    }

    fn initializer(&self, value: &SyntaxNode) -> String {
        let made = of_creation(value);
        if made != UNKNOWN {
            return made;
        }
        let mut text = text(value);
        while let Some(end) = SUFFIX.find(&text) {
            text.truncate(end.start());
        }
        let Some(call) = CALL.captures(&text) else {
            return UNKNOWN.to_owned();
        };
        let owner = self.owner_of(call.get(1).map(|m| m.as_str()));
        self.returns.returned(&owner, &call[2])
    }

    fn owner_of(&self, receiver: Option<&str>) -> String {
        match receiver {
            None => String::new(),
            Some("self") => self.owner.to_owned(),
            Some(local) => classify(self.found.get(local).map_or("", String::as_str)),
        }
    }

    fn declare(&mut self, pattern: Option<&SyntaxNode>, ty: String) {
        if let Some(bound) = pattern.and_then(|p| find(p, "identifier")) {
            self.record(name(bound), ty);
        }
    }

    fn record(&mut self, key: String, ty: String) {
        match self.found.get(&key) {
            Some(before) if *before != ty => {
                self.clashing.insert(key);
            }
            Some(_) => {}
            None => {
                self.found.insert(key, ty);
            }
        }
    }
}
