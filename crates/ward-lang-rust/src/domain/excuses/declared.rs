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
    aliases: Names,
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
        let ty = self.declared.type_of(expression, names)?;
        Some(aliased(&self.declared, ty))
    }
}

/// The type that the `impl` around the node is for.
fn implemented(above: &[&SyntaxNode]) -> Option<String> {
    let block = above.iter().rev().find(|one| matches!(one.kind.as_str(), "traitImpl" | "inherentImpl"))?;
    child(block, "type_").map(type_text)
}

fn state(names: &mut Names, key: String, ty: Option<String>) {
    let entry = names.entry(key).or_insert_with(|| ty.clone());
    if *entry != ty {
        *entry = None;
    }
}

impl Declared {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut declared = Self { fields: Names::new(), structs: HashMap::new(), constants: Names::new(), returns: Names::new(), aliases: Names::new() };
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
            state(names, name(id), Some(type_text(ty)));
        }
        match node.kind.as_str() {
            "structStruct" => self.structure(node, all(node, "structField").into_iter().filter_map(|field| {
                Some((name(child(field, "identifier")?), child(field, "type_").map(type_text)))
            })),
            "tupleStruct" => {
                for (index, field) in all(node, "tupleField").into_iter().enumerate() {
                    state(&mut self.fields, index.to_string(), child(field, "type_").map(type_text));
                }
                self.structure(node, all(node, "tupleField").into_iter().enumerate().map(|(index, field)| {
                    (index.to_string(), child(field, "type_").map(type_text))
                }));
            }
            "typeAlias" => {
                if let (Some(id), Some(ty)) = (child(node, "identifier"), child(node, "type_")) {
                    state(&mut self.aliases, name(id), Some(type_text(ty)));
                }
            }
            "function_" => {
                if let Some(id) = child(node, "identifier") {
                    let ty = child(node, "functionReturnType").and_then(|one| child(one, "type_")).map(type_text);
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
    pub(super) fn bind(&self, node: &SyntaxNode, names: &mut Names) {
        self.bind_below(node, names, &mut Offered::new());
    }

    fn bind_below(&self, node: &SyntaxNode, names: &mut Names, offered: &mut Offered) {
        let handled = match node.kind.as_str() {
            "letStatement" => self.let_statement(node, names),
            "functionParamPattern" | "closureParam" => {
                let ty = child(node, "type_");
                let known = ty.map(type_text).or_else(|| offered.remove(&place(node)));
                bind_pattern(child(node, "pattern").or_else(|| child(node, "patternNoTopAlt")), ty, known, names)
            }
            "iteratorLoopExpression" => for_loop(self, node, names),
            "identifierPattern" => bind_pattern(Some(node), None, None, names),
            "structPatternField" => {
                shorthand(node, names);
                None
            }
            "expression" => {
                offer_items(self, node, names, offered);
                None
            }
            _ => None,
        };
        node.children
            .iter()
            .filter(|below| handled.is_none_or(|pattern| !std::ptr::eq(*below, pattern)))
            .for_each(|below| self.bind_below(below, names, offered));
    }

    fn let_statement<'a>(&self, node: &'a SyntaxNode, names: &mut Names) -> Option<&'a SyntaxNode> {
        let pattern = child(node, "patternNoTopAlt");
        let written = child(node, "type_");
        let ty = written.map(type_text).or_else(|| {
            let value = child(node, "expression")?;
            self.type_of(value, names)
        });
        bind_pattern(pattern, written, ty, names)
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
                operand(self, rest, locals)
            }
            [base, open, index, close] if text(open) == "[" && text(close) == "]" => indexed(self, base, index, locals),
            [base, dot, member] if text(dot) == "." && matches!(member.kind.as_str(), "identifier" | "tupleIndex") => {
                self.field(base, &name(member), locals)
            }
            [_, keyword, ty] if text(keyword) == "as" => Some(type_text(ty)),
            [receiver, dot, segment, ..] if text(dot) == "." && segment.kind == "pathExprSegment" => {
                self.returned_by(receiver, segment, locals)
            }
            [callee, open, ..] if text(open) == "(" => returned(self, &text(callee)),
            [left, operator, right] if matches!(text(operator).as_str(), "+" | "-" | "*" | "/" | "%") => {
                combined([self.type_of(left, locals), self.type_of(right, locals)])
            }
            _ => None,
        }
    }

    fn type_of_leaf(&self, node: &SyntaxNode, locals: &Names) -> Option<String> {
        match node.kind.as_str() {
            "literalExpression" => literal(&text(node)),
            "pathExpression" => {
                let key = text(node);
                let last = key.rsplit("::").next().unwrap_or(&key);
                match locals.get(&key) {
                    Some(local) => local.clone(),
                    None if key.starts_with("Duration::") => Some("Duration".to_owned()),
                    None => self.constants.get(last).cloned().flatten(),
                }
            }
            "macroInvocation" => made_by_macro(&text(node)),
            "expression" => self.type_of(node, locals),
            _ => text(node).starts_with('[').then(|| "[_]".to_owned()),
        }
    }

    fn returned_by(&self, receiver: &SyntaxNode, segment: &SyntaxNode, locals: &Names) -> Option<String> {
        let method = find(segment, "identifier").map(name)?;
        let ty = match method.as_str() {
            "len" | "capacity" | "count" => "usize",
            "to_string" => "String",
            "to_lowercase" | "to_uppercase"
                if self.type_of(receiver, locals).is_none_or(|ty| string_like(&ty)) => "String",
            "replace" | "replacen" if self.type_of(receiver, locals).is_some_and(|ty| string_like(&ty)) => {
                "String"
            }
            "join" if self.type_of(receiver, locals).is_some_and(|ty| matches!(head(&ty), "[" | "Vec")) => "String",
            "as_bytes" => "&[u8]",
            "to_owned" => {
                let ty = self.type_of(receiver, locals)?;
                return Some(if head(&ty) == "str" { "String".to_owned() } else { ty });
            }
            "count_ones" | "count_zeros" | "leading_zeros" | "trailing_zeros" | "subsec_nanos" | "subsec_millis" => "u32",
            "as_secs" => "u64",
            "as_millis" | "as_micros" | "as_nanos" => "u128",
            "to_vec" => "Vec<_>",
            "matches" if self.type_of(receiver, locals).is_some_and(|ty| head(&ty) == "RegexSet") => "SetMatches",
            "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "saturating_add" | "saturating_sub" | "clone" | "max"
            | "min" | "clamp" | "pow" => {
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

/// A loop binds the items of what it runs over: a value of the bounds of a range, or an element of a collection.
fn for_loop<'a>(declared: &Declared, node: &'a SyntaxNode, names: &mut Names) -> Option<&'a SyntaxNode> {
    let pattern = child(node, "pattern")?;
    let source = child(node, "expression")?;
    bind_pattern(Some(pattern), None, item_of(declared, source, names), names)
}

/// The types of the items that closures take, by the place of the parameter.
type Offered = HashMap<Place, String>;

/// The adapters that hand each item of their receiver to a closure of one parameter.
const PER_ITEM: [&str; 16] = [
    "map", "filter", "filter_map", "all", "any", "find", "find_map", "position", "for_each", "flat_map", "take_while",
    "skip_while", "map_while", "inspect", "max_by_key", "min_by_key",
];

/// Notes for `receiver.adapter(|item| ..)` what the parameter of the closure holds.
fn offer_items(declared: &Declared, node: &SyntaxNode, names: &Names, offered: &mut Offered) {
    let [receiver, dot, segment, _, arguments, ..] = node.children.as_slice() else { return };
    let adapter = text(dot) == "."
        && find(segment, "identifier").is_some_and(|one| PER_ITEM.contains(&name(one).as_str()));
    let Some(parameter) = argument_closure(arguments).and_then(|one| child(child(one, "closureParameters")?, "closureParam")) else {
        return;
    };
    if adapter && let Some(item) = item_of(declared, receiver, names) {
        offered.insert(place(parameter), item);
    }
}

/// The closure that is itself an argument of the call, not one inside another call or closure of an argument.
fn argument_closure(arguments: &SyntaxNode) -> Option<&SyntaxNode> {
    children(arguments, "expression").find_map(|argument| match argument.children.as_slice() {
        [only] if only.kind == "closureExpression" => Some(only),
        _ => None,
    })
}

fn item_of(declared: &Declared, source: &SyntaxNode, locals: &Names) -> Option<String> {
    if let [open, inner, close] = source.children.as_slice()
        && text(open) == "("
        && text(close) == ")"
    {
        return item_of(declared, inner, locals);
    }
    if source.children.iter().any(|one| matches!(text(one).as_str(), ".." | "..=")) {
        let bound = children(source, "expression").find_map(|bound| {
            declared.type_of(bound, locals).filter(|ty| ty != INTEGER)
        });
        return Some(bound.unwrap_or_else(|| INTEGER.to_owned()));
    }
    if let [receiver, dot, segment, ..] = source.children.as_slice()
        && text(dot) == "."
        && segment.kind == "pathExprSegment"
    {
        return match find(segment, "identifier").map(name)?.as_str() {
            "iter" | "iter_mut" | "into_iter" => element(&declared.type_of(receiver, locals)?),
            "copied" | "cloned" | "rev" | "skip" | "take" | "peekable" | "step_by" | "filter" | "skip_while"
            | "take_while" | "inspect" => item_of(declared, receiver, locals),
            "enumerate" => {
                let item = item_of(declared, receiver, locals);
                Some(format!("(usize,{})", item.as_deref().unwrap_or("_")))
            }
            "chars" => Some("char".to_owned()),
            "bytes" => Some("u8".to_owned()),
            _ => None,
        };
    }
    element(&declared.type_of(source, locals)?)
}

/// The element that `base[index]` reads; a range reads a part of the sequence.
fn indexed(declared: &Declared, base: &SyntaxNode, index: &SyntaxNode, locals: &Names) -> Option<String> {
    let range = index.children.iter().any(|one| matches!(text(one).as_str(), ".." | "..="));
    if range { None } else { element(&declared.type_of(base, locals)?) }
}

/// The type of an arithmetic of two operands: that of the one a literal does not leave open.
fn combined(of: [Option<String>; 2]) -> Option<String> {
    let settled = of.iter().flatten().find(|ty| *ty != INTEGER).cloned();
    settled.or_else(|| of.into_iter().flatten().next())
}

/// What the call of a path returns: a constructor of the standard library, or a function of the file.
fn returned(declared: &Declared, callee: &str) -> Option<String> {
    let own = callee.strip_prefix("Self::").unwrap_or(callee);
    created(callee).or_else(|| declared.returns.get(own).cloned().flatten())
}

/// The type of the operand after a prefix operator.
fn operand(declared: &Declared, rest: &[SyntaxNode], locals: &Names) -> Option<String> {
    rest.iter().find(|one| one.kind == "expression").and_then(|one| declared.type_of(one, locals))
}

/// The type that a `type` alias of the file stands for, else the type as it is.
fn aliased(declared: &Declared, ty: String) -> String {
    declared.aliases.get(head(&ty)).cloned().flatten().unwrap_or(ty)
}

/// The type of an integer literal without a suffix.
pub(super) const INTEGER: &str = "{integer}";

/// The element of a sequence or set of a written type.
fn element(ty: &str) -> Option<String> {
    let ty = referred(ty);
    let item = if let Some(slice) = ty.strip_prefix('[') {
        let inner = slice.strip_suffix(']')?;
        inner.rsplit_once(';').map_or(inner, |(item, _)| item)
    } else {
        matches!(head(ty), "Vec" | "VecDeque" | "HashSet" | "BTreeSet" | "BinaryHeap").then_some(())?;
        ty.split_once('<')?.1.strip_suffix('>')?
    };
    (item != "_").then(|| item.to_owned())
}

fn made_by_macro(written: &str) -> Option<String> {
    if written.starts_with("vec!") {
        return Some("Vec<_>".to_owned());
    }
    written.starts_with("format!").then(|| "String".to_owned())
}

/// `Vec::new()` and its kin: a call of a constructor of a standard type.
fn created(callee: &str) -> Option<String> {
    let mut path = callee.rsplit("::");
    let function = path.next()?;
    let owner = path.next()?.trim_end_matches('>').split('<').next()?;
    if owner == "Duration" && (function == "new" || function.starts_with("from_")) || owner == "Instant" && function == "now" {
        return Some(owner.to_owned());
    }
    let made = matches!(function, "new" | "default" | "with_capacity" | "from" | "with_hasher") && is_collection(owner);
    made.then(|| if owner == "String" { owner.to_owned() } else { format!("{owner}<_>") })
}

fn is_collection(name: &str) -> bool {
    matches!(name, "Vec" | "VecDeque" | "HashMap" | "HashSet" | "BTreeMap" | "BTreeSet" | "IndexMap" | "String")
}

/// The type a literal states: by its suffix, or by its form.
fn literal(written: &str) -> Option<String> {
    let ty = if written.starts_with("b'") {
        "u8"
    } else if written.starts_with('\'') {
        "char"
    } else if written.starts_with('"') || written.starts_with("r\"") || written.starts_with("r#") {
        "&str"
    } else if matches!(written, "true" | "false") {
        "bool"
    } else if written.starts_with(|c: char| c.is_ascii_digit()) {
        number(written)
    } else {
        return None;
    };
    Some(ty.to_owned())
}

fn number(written: &str) -> &str {
    let suffix = ["usize", "u128", "u64", "u32", "u16", "u8", "isize", "i128", "i64", "i32", "i16", "i8", "f32", "f64"]
        .into_iter()
        .find(|suffix| written.ends_with(suffix));
    let float = written.contains('.') || !written.starts_with("0x") && written.contains(['e', 'E']);
    suffix.unwrap_or(if float { "f64" } else { INTEGER })
}

/// The names that the field patterns below `node` without a `:` bind, such as `x` of `P { x }`, of no known type.
fn shorthand(node: &SyntaxNode, names: &mut Names) {
    if node.kind == "structPatternField" && !node.children.iter().any(|one| text(one) == ":") {
        if let Some(bound) = find(node, "identifier") {
            state(names, name(bound), None);
        }
        return;
    }
    node.children.iter().for_each(|below| shorthand(below, names));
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
    shorthand(pattern, names);
    if let Some(tuple) = find(pattern, "tuplePattern") {
        let parts = child(tuple, "tuplePatternItems").map(|items| children(items, "pattern").collect::<Vec<_>>());
        let types = written.and_then(|ty| find(ty, "tupleType")).map(|ty| children(ty, "type_").collect::<Vec<_>>());
        let counted = ty.as_deref().and_then(|one| one.strip_prefix("(usize,")?.strip_suffix(')'));
        let counted = counted.map(|item| [Some("usize"), (item != "_").then_some(item)]);
        for (index, part) in parts.unwrap_or_default().into_iter().enumerate() {
            let ty = types.as_ref().and_then(|all| all.get(index)).map(|one| text(one)).or_else(|| {
                counted.and_then(|all| all.get(index).copied().flatten()).map(str::to_owned)
            });
            bind_pattern(Some(part), None, ty, names);
        }
    } else if let Some(bound) = find(pattern, "identifier") {
        let whole = find(pattern, "identifierPattern").is_some();
        state(names, name(bound), ty.filter(|_| whole));
    }
    Some(pattern)
}

/// The text of a written type without its lifetimes, which would otherwise join the name that follows them.
pub(super) fn type_text(node: &SyntaxNode) -> String {
    if node.kind == "lifetime" {
        String::new()
    } else if node.children.is_empty() {
        text(node)
    } else {
        node.children.iter().map(type_text).collect()
    }
}

/// `str`, `String` or a `Cow` of one of them.
fn string_like(ty: &str) -> bool {
    let held = referred(ty).split_once("Cow<").filter(|(path, _)| path.is_empty() || path.ends_with("::"));
    let held = held.and_then(|(_, rest)| rest.strip_suffix('>')).map_or(ty, |rest| rest.trim_start_matches(','));
    matches!(head(held), "str" | "String")
}

/// The written type without references, lifetimes and the smart pointers that deref to what they hold.
pub(super) fn referred(ty: &str) -> &str {
    let mut ty = ty.trim_start_matches('&');
    if let Some(lifetime) = ty.strip_prefix('\'') {
        ty = lifetime.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
    }
    ty = ty.strip_prefix("mut").filter(|rest| !rest.starts_with(['_', ':'])).unwrap_or(ty);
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
