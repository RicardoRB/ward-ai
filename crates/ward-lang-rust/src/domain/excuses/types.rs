//! The excuses that rest on what the file declares of a type: whether it is `Copy`, and how large it is. A type that
//! the file does not declare is unknown, and both rules are silent for it.
use super::{ITEM_DEPTH, Place, at_places, function_name, place};
use crate::domain::trees::{all, child, find, name, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The size up to which a value is returned without a `Box`.
const LARGEST_BY_VALUE: u64 = 128;
/// How many types inside types are followed before a type is unknown, which also ends a type that holds itself.
const NESTING: usize = 8;

/// The sizes in bytes of half a word, a word, a wide pointer, a growable buffer and a hash table.
const HALF: u64 = 4;
const WORD: u64 = 8;
const PAIR: u64 = 16;
const BUFFER: u64 = 32;
const TABLE: u64 = 48;

/// A type of the file, by the module that declares it.
type Key = (Place, String);

#[derive(Default)]
struct Types<'a> {
    declared: HashMap<Key, Vec<(&'a SyntaxNode, bool)>>,
    modules: HashMap<(Place, String), Place>,
    named: HashMap<String, BTreeSet<Place>>,
    copied: BTreeSet<String>,
}

fn module_of(above: &[&SyntaxNode]) -> Place {
    above.iter().rev().find(|one| one.kind == "module").map_or((0, 0), |one| place(one))
}

fn derives_copy(node: &SyntaxNode) -> bool {
    node.children.iter().filter(|one| one.kind == "outerAttribute").map(text).any(|one| one.contains("derive") && one.contains("Copy"))
}

impl<'a> Types<'a> {
    fn of(root: &'a SyntaxNode) -> Self {
        let mut types = Self::default();
        types.collect(root, &mut Vec::new());
        types
    }

    fn collect(&mut self, node: &'a SyntaxNode, above: &mut Vec<&'a SyntaxNode>) {
        match node.kind.as_str() {
            "structStruct" | "tupleStruct" | "enumeration" | "union_" => self.declare(node, above),
            "module" => {
                if let Some(id) = child(node, "identifier") {
                    self.modules.insert((module_of(above), name(id)), place(node));
                }
            }
            "traitImpl" if child(node, "typePath").is_some_and(|path| text(path).ends_with("Copy")) => {
                self.copied.extend(child(node, "type_").map(|ty| last_segment(bare(&text(ty))).to_owned()));
            }
            _ => {}
        }
        above.push(node);
        node.children.iter().for_each(|below| self.collect(below, above));
        above.pop();
    }

    fn declare(&mut self, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        let Some(id) = child(node, "identifier") else { return };
        let copy = derives_copy(node) || above.iter().rev().take(ITEM_DEPTH).any(|one| derives_copy(one));
        self.named.entry(name(id)).or_default().insert(module_of(above));
        self.declared.entry((module_of(above), name(id))).or_default().push((node, copy));
    }

    /// The module and name that `written`, read in `module`, declares: a plain name, or a path into modules below.
    /// A name that is not declared there, plain or through `super` or `crate`, is the one type of the file with it.
    fn resolve(&self, written: &str, module: Place) -> Option<Key> {
        let mut path: Vec<&str> = bare(written).split("::").collect();
        let last = path.pop()?;
        let below = path
            .iter()
            .filter(|part| **part != "self")
            .try_fold(module, |at, part| self.modules.get(&(at, (*part).to_owned())).copied())
            .map(|at| (at, last.to_owned()))
            .filter(|key| self.declared.contains_key(key));
        below.or_else(|| self.only(&path, last))
    }

    fn only(&self, path: &[&str], name: &str) -> Option<Key> {
        let outward = path.iter().all(|part| matches!(*part, "self" | "super" | "crate"));
        let modules = self.named.get(name).filter(|all_of| outward && all_of.len() == 1)?;
        modules.first().map(|module| (*module, name.to_owned()))
    }

    fn known_not_copy(&self, written: &str, module: Place) -> bool {
        self.resolve(written, module).is_some_and(|key| {
            !self.copied.contains(&key.1) && self.declared[&key].iter().all(|(_, copy)| !copy)
        })
    }

    /// The bytes of a value of the written type, without padding; none where the file does not say.
    fn size(&self, ty: &str, module: Place, generics: &HashMap<String, u64>, depth: usize) -> Option<u64> {
        let depth = depth.checked_sub(1)?;
        if let Some(referred) = ty.strip_prefix('&') {
            let wide = referred.ends_with("str") || referred.contains("dyn") || referred.ends_with(']');
            return Some(if wide { PAIR } else { WORD });
        }
        if let Some(array) = ty.strip_prefix('[') {
            let (item, count) = array.strip_suffix(']')?.rsplit_once(';')?;
            return self.size(item, module, generics, depth)?.checked_mul(count.replace('_', "").parse().ok()?);
        }
        if let Some(tuple) = ty.strip_prefix('(') {
            return split(tuple.strip_suffix(')')?)
                .into_iter()
                .try_fold(0, |sum: u64, part| sum.checked_add(self.size(part, module, generics, depth)?));
        }
        if let Some(size) = primitive(ty).or_else(|| generics.get(ty).copied()) {
            return Some(size);
        }
        let (head, arguments) = ty.split_once('<').map_or((ty, ""), |(head, rest)| (head, rest.strip_suffix('>').unwrap_or(rest)));
        match self.resolve(head, module) {
            Some(key) => self.declared_size(&key, &split(arguments), module, generics, depth),
            None => match head.rsplit("::").next()? {
                "Option" => self.size(arguments, module, generics, depth)?.checked_add(WORD),
                library => library_size(library),
            },
        }
    }

    /// The size of the largest declaration of `key`: each `cfg` variant of a type declares it once.
    fn declared_size(
        &self,
        key: &Key,
        arguments: &[&str],
        module: Place,
        generics: &HashMap<String, u64>,
        depth: usize,
    ) -> Option<u64> {
        self.declared[key].iter().try_fold(0, |largest: u64, (node, _)| {
            let parameters = child(node, "genericParams").map(|all_of| all(all_of, "typeParam")).unwrap_or_default();
            let bound: HashMap<String, u64> = parameters
                .into_iter()
                .zip(arguments.iter().filter(|one| !one.starts_with('\'')))
                .filter_map(|(parameter, argument)| {
                    Some((name(child(parameter, "identifier")?), self.size(argument, module, generics, depth)?))
                })
                .collect();
            let size = if node.kind == "enumeration" {
                all(node, "enumItem")
                    .into_iter()
                    .try_fold(0, |most: u64, variant| Some(most.max(self.fields_size(variant, key.0, &bound, depth)?)))?
                    .checked_add(WORD)?
            } else {
                self.fields_size(node, key.0, &bound, depth)?
            };
            Some(largest.max(size))
        })
    }

    fn fields_size(&self, node: &SyntaxNode, module: Place, bound: &HashMap<String, u64>, depth: usize) -> Option<u64> {
        all(node, "structField").into_iter().chain(all(node, "tupleField")).try_fold(0, |sum: u64, field| {
            sum.checked_add(self.size(&text(find(field, "type_")?), module, bound, depth)?)
        })
    }
}

/// The written type without its arguments.
fn bare(ty: &str) -> &str {
    ty.split('<').next().unwrap_or(ty)
}

fn last_segment(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

/// The parts of a list of types, apart from the commas inside one of them.
fn split(list: &str) -> Vec<&str> {
    let mut depth = 0_i32;
    list.split(|c: char| {
        depth += i32::from(matches!(c, '<' | '(' | '[')) - i32::from(matches!(c, '>' | ')' | ']'));
        c == ',' && depth == 0
    })
    .filter(|part| !part.is_empty())
    .collect()
}

fn primitive(ty: &str) -> Option<u64> {
    Some(match ty {
        "bool" | "u8" | "i8" => 1,
        "u16" | "i16" => 2,
        "u32" | "i32" | "f32" | "char" => HALF,
        "u64" | "i64" | "f64" | "usize" | "isize" => WORD,
        "u128" | "i128" => PAIR,
        _ => return None,
    })
}

/// The most a type of the standard library takes on its own, whatever it holds.
fn library_size(name: &str) -> Option<u64> {
    Some(match name {
        "PhantomData" => 0,
        "Box" | "Rc" | "Arc" => PAIR,
        "Vec" | "String" | "PathBuf" | "OsString" | "VecDeque" | "BTreeMap" | "BTreeSet" => BUFFER,
        "HashMap" | "HashSet" => TABLE,
        _ => return None,
    })
}

/// `is_` or `to_` taking `self` by value of a type that the file does not show to be other than `Copy`.
pub fn wrong_self_convention(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let types = Types::of(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let by_value = find(node, "selfParam").map(text).is_some_and(|one| one == "self");
        let asks = function_name(node).is_some_and(|one| one.starts_with("is_") || one.starts_with("to_"));
        if node.kind != "function_" || !by_value || !asks {
            return;
        }
        let own = above.iter().rev().find(|one| one.kind == "inherentImpl").and_then(|block| child(block, "type_"));
        if !own.is_some_and(|ty| types.known_not_copy(&text(ty), module_of(above))) {
            excused.insert(place(node));
        }
    });
    excused
}

/// A returned `Box` of a type that is large, or whose size the file does not say.
pub fn unnecessary_box_returns(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let types = Types::of(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let written = text(node);
        let boxed = written.strip_prefix("->Box<").and_then(|rest| rest.strip_suffix('>'));
        let size = boxed.and_then(|ty| types.size(ty, module_of(above), &HashMap::new(), NESTING));
        if node.kind == "functionReturnType" && size.is_none_or(|bytes| bytes > LARGEST_BY_VALUE) {
            excused.insert(place(node));
        }
    });
    excused
}
