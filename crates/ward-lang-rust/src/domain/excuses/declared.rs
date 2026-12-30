//! The type that the source of a file states for a name or an expression: of a parameter or local, of a field, of
//! a constant, or of an expression that says what it makes. A name stated twice with different types, or bound once
//! without one, is unknown.
use super::{Place, place};
use crate::domain::trees::{all, child, children, find, name, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The type of each name, none when the file does not settle it.
pub(super) type Names = HashMap<String, Option<String>>;

/// The written types of the fields, constants and statics of a file.
pub(super) struct Declared {
    fields: Names,
    structs: HashMap<String, Names>,
    constants: Names,
    returns: Names,
}

/// The types of the expressions of a file, reading the names of each function once.
pub(super) struct Typer {
    declared: Declared,
    locals: HashMap<Place, Names>,
}

impl Typer {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        Self { declared: Declared::of(root), locals: HashMap::new() }
    }

    /// The type that the source states for `expression`, which sits below the nodes of `above`.
    pub(super) fn type_of(&mut self, expression: &SyntaxNode, above: &[&SyntaxNode]) -> Option<String> {
        let empty = Names::new();
        let function = above.iter().rev().find(|one| one.kind == "function_");
        let names = function.map_or(&empty, |one| {
            &*self.locals.entry(place(one)).or_insert_with(|| {
                let mut names = Names::new();
                if let Some(own) = implemented(above) {
                    names.insert("self".to_owned(), Some(own));
                }
                self.declared.bind(one, &mut names);
                names
            })
        });
        self.declared.type_of(expression, names)
    }
}

/// The type that the `impl` around the node is for.
fn implemented(above: &[&SyntaxNode]) -> Option<String> {
    let block = above.iter().rev().find(|one| matches!(one.kind.as_str(), "traitImpl" | "inherentImpl"))?;
    child(block, "type_").map(text)
}

fn state(names: &mut Names, key: String, ty: Option<String>) {
    let entry = names.entry(key).or_insert_with(|| ty.clone());
    if *entry != ty {
        *entry = None;
    }
}

impl Declared {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut declared = Self { fields: Names::new(), structs: HashMap::new(), constants: Names::new(), returns: Names::new() };
        declared.collect(root);
        declared
    }

    fn collect(&mut self, node: &SyntaxNode) {
        let target = match node.kind.as_str() {
            "structField" => Some(&mut self.fields),
            "constantItem" | "staticItem" => Some(&mut self.constants),
            _ => None,
        };
        if let (Some(names), Some(id), Some(ty)) = (target, child(node, "identifier"), child(node, "type_")) {
            state(names, name(id), Some(text(ty)));
        }
        match node.kind.as_str() {
            "structStruct" => self.structure(node, all(node, "structField").into_iter().filter_map(|field| {
                Some((name(child(field, "identifier")?), child(field, "type_").map(text)))
            })),
            "tupleStruct" => {
                for (index, field) in all(node, "tupleField").into_iter().enumerate() {
                    state(&mut self.fields, index.to_string(), child(field, "type_").map(text));
                }
                self.structure(node, all(node, "tupleField").into_iter().enumerate().map(|(index, field)| {
                    (index.to_string(), child(field, "type_").map(text))
                }));
            }
            "function_" => {
                if let Some(id) = child(node, "identifier") {
                    let ty = child(node, "functionReturnType").and_then(|one| child(one, "type_")).map(text);
                    state(&mut self.returns, name(id), ty);
                }
            }
            _ => {}
        }
        node.children.iter().for_each(|below| self.collect(below));
    }

    fn structure(&mut self, node: &SyntaxNode, fields: impl Iterator<Item = (String, Option<String>)>) {
        let Some(id) = child(node, "identifier") else { return };
        let names = self.structs.entry(name(id)).or_default();
        for (field, ty) in fields {
            state(names, field, ty);
        }
    }

    /// The type of the field `key` of `base`. A base of a known type that this file does not declare leaves its
    /// fields unknown; a base of an unknown type takes the type that the fields of that name in the file share.
    fn field(&self, base: &SyntaxNode, key: &str, locals: &Names) -> Option<String> {
        let fields = match self.type_of(base, locals) {
            Some(owner) => self.structs.get(head(&owner))?,
            None => &self.fields,
        };
        fields.get(key).cloned().flatten()
    }

    /// Adds the names that the parameters and patterns below `node` bind.
    fn bind(&self, node: &SyntaxNode, names: &mut Names) {
        let handled = match node.kind.as_str() {
            "letStatement" => self.let_statement(node, names),
            "functionParamPattern" | "closureParam" => {
                let ty = child(node, "type_");
                bind_pattern(child(node, "pattern"), ty, ty.map(text), names)
            }
            "iteratorLoopExpression" => self.for_loop(node, names),
            "identifierPattern" => bind_pattern(Some(node), None, None, names),
            _ => None,
        };
        node.children
            .iter()
            .filter(|below| handled.is_none_or(|pattern| !std::ptr::eq(*below, pattern)))
            .for_each(|below| self.bind(below, names));
    }

    fn let_statement<'a>(&self, node: &'a SyntaxNode, names: &mut Names) -> Option<&'a SyntaxNode> {
        let pattern = child(node, "patternNoTopAlt");
        let written = child(node, "type_");
        let ty = written.map(text).or_else(|| {
            let value = child(node, "expression")?;
            self.type_of(value, names)
        });
        bind_pattern(pattern, written, ty, names)
    }

    /// A loop over a range binds a value of the type of its bounds.
    fn for_loop<'a>(&self, node: &'a SyntaxNode, names: &mut Names) -> Option<&'a SyntaxNode> {
        let pattern = child(node, "pattern");
        let ty = child(node, "expression")
            .filter(|source| source.children.iter().any(|one| matches!(text(one).as_str(), ".." | "..=")))
            .and_then(|range| {
                children(range, "expression").find_map(|bound| self.type_of(bound, names))
            });
        bind_pattern(pattern, None, ty, names)
    }

    /// The type that the source states for `expression`, read with the names of its function.
    pub(super) fn type_of(&self, expression: &SyntaxNode, locals: &Names) -> Option<String> {
        let written = text(expression);
        if written.starts_with('[') && written.ends_with(']') {
            return Some("[_]".to_owned());
        }
        match expression.children.as_slice() {
            [only] => self.type_of_leaf(only, locals),
            [open, inner, close] if text(open) == "(" && text(close) == ")" => self.type_of(inner, locals),
            [first, rest @ ..] if matches!(text(first).as_str(), "&" | "*" | "-" | "!") => {
                rest.iter().find(|one| one.kind == "expression").and_then(|one| self.type_of(one, locals))
            }
            [base, dot, field] if text(dot) == "." && field.kind == "identifier" => {
                self.field(base, &name(field), locals)
            }
            [base, dot, index] if text(dot) == "." && index.kind == "tupleIndex" => {
                self.field(base, &text(index), locals)
            }
            [_, keyword, ty] if text(keyword) == "as" => Some(text(ty)),
            [receiver, dot, segment, ..] if text(dot) == "." && segment.kind == "pathExprSegment" => {
                self.returned_by(receiver, segment, locals)
            }
            [callee, open, ..] if text(open) == "(" => {
                let callee = text(callee);
                let own = callee.strip_prefix("Self::").unwrap_or(&callee);
                created(&callee).or_else(|| self.returns.get(own).cloned().flatten())
            }
            [left, operator, right] if matches!(text(operator).as_str(), "+" | "-" | "*" | "/" | "%") => {
                self.type_of(left, locals).or_else(|| self.type_of(right, locals))
            }
            _ => None,
        }
    }

    fn type_of_leaf(&self, node: &SyntaxNode, locals: &Names) -> Option<String> {
        match node.kind.as_str() {
            "literalExpression" => suffixed(&text(node)),
            "pathExpression" => {
                let key = text(node);
                let last = key.rsplit("::").next().unwrap_or(&key);
                match locals.get(&key) {
                    Some(local) => local.clone(),
                    None => self.constants.get(last).cloned().flatten(),
                }
            }
            "macroInvocation" => text(node).starts_with("vec!").then(|| "Vec<_>".to_owned()),
            "expression" => self.type_of(node, locals),
            _ => text(node).starts_with('[').then(|| "[_]".to_owned()),
        }
    }

    fn returned_by(&self, receiver: &SyntaxNode, segment: &SyntaxNode, locals: &Names) -> Option<String> {
        let method = find(segment, "identifier").map(name)?;
        let ty = match method.as_str() {
            "len" | "capacity" => "usize",
            "count_ones" | "count_zeros" | "leading_zeros" | "trailing_zeros" | "subsec_nanos" | "subsec_millis" => "u32",
            "as_secs" => "u64",
            "as_millis" | "as_micros" | "as_nanos" => "u128",
            "to_vec" => "Vec<_>",
            "matches" if self.type_of(receiver, locals).is_some_and(|ty| head(&ty) == "RegexSet") => "SetMatches",
            "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "saturating_add" | "saturating_sub" | "clone" => {
                return self.type_of(receiver, locals);
            }
            "collect" => {
                let written = text(segment);
                return written.split_once("::<").map(|(_, ty)| ty.trim_end_matches('>').to_owned());
            }
            _ if text(receiver) == "self" => return self.returns.get(&method).cloned().flatten(),
            _ => return None,
        };
        Some(ty.to_owned())
    }
}

/// `Vec::new()` and its kin: a call of a constructor of a standard collection.
fn created(callee: &str) -> Option<String> {
    let mut path = callee.rsplit("::");
    let function = path.next()?;
    let owner = path.next()?.trim_end_matches('>').split('<').next()?;
    let made = matches!(function, "new" | "default" | "with_capacity" | "from" | "with_hasher") && is_collection(owner);
    made.then(|| format!("{owner}<_>"))
}

fn is_collection(name: &str) -> bool {
    matches!(name, "Vec" | "VecDeque" | "HashMap" | "BTreeMap" | "IndexMap" | "String")
}

/// The type a literal states by its suffix.
fn suffixed(literal: &str) -> Option<String> {
    ["usize", "u128", "u64", "u32", "u16", "u8", "isize", "i128", "i64", "i32", "i16", "i8"]
        .into_iter()
        .find(|suffix| literal.ends_with(suffix))
        .map(str::to_owned)
}

/// Binds the names of `pattern` to `ty`, giving each part of a tuple pattern its part of a written tuple type.
/// Returns the pattern, so that the walk does not bind it again as unknown.
fn bind_pattern<'a>(
    pattern: Option<&'a SyntaxNode>,
    written: Option<&SyntaxNode>,
    ty: Option<String>,
    names: &mut Names,
) -> Option<&'a SyntaxNode> {
    let pattern = pattern?;
    if let Some(tuple) = find(pattern, "tuplePattern") {
        let parts = child(tuple, "tuplePatternItems").map(|items| children(items, "pattern").collect::<Vec<_>>());
        let types = written.and_then(|ty| find(ty, "tupleType")).map(|ty| children(ty, "type_").collect::<Vec<_>>());
        for (index, part) in parts.unwrap_or_default().into_iter().enumerate() {
            let ty = types.as_ref().and_then(|all| all.get(index)).map(|one| text(one));
            bind_pattern(Some(part), None, ty, names);
        }
    } else if let Some(bound) = find(pattern, "identifier") {
        let whole = find(pattern, "identifierPattern").is_some();
        state(names, name(bound), ty.filter(|_| whole));
    }
    Some(pattern)
}

/// The written type without references, lifetimes and the smart pointers that deref to what they hold.
pub(super) fn referred(ty: &str) -> &str {
    let mut ty = ty.trim_start_matches('&');
    if let Some(lifetime) = ty.strip_prefix('\'') {
        ty = lifetime.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
    }
    ty = ty.strip_prefix("mut").filter(|rest| !rest.starts_with(|c: char| c == '_' || c == ':')).unwrap_or(ty);
    for pointer in ["Box<", "Arc<", "Rc<"] {
        if let Some(inner) = ty.strip_prefix(pointer).and_then(|rest| rest.strip_suffix('>')) {
            return referred(inner);
        }
    }
    ty
}

/// The last name of a written type, without its path and arguments: `HashMap` of `std::collections::HashMap<K,V>`,
/// and `[` for a slice or an array.
pub(super) fn head(ty: &str) -> &str {
    let ty = referred(ty);
    if ty.starts_with('[') {
        return "[";
    }
    let path = ty.split('<').next().unwrap_or(ty);
    path.rsplit("::").next().unwrap_or(path)
}

/// Whether a written type is a standard collection, a slice or an array: it has `len`, and a reference to it can
/// be iterated.
pub(super) fn standard_collection(ty: &str) -> bool {
    matches!(
        head(ty),
        "[" | "Vec" | "VecDeque" | "HashMap" | "HashSet" | "BTreeMap" | "BTreeSet" | "BinaryHeap" | "LinkedList" | "IndexMap" | "IndexSet"
    )
}
