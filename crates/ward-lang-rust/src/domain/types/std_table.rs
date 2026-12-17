//! What Ward knows about the standard library without reading it: the type names a file may use,
//! the constructors that make a value of a named type, and the types that some methods return.
//! A name or method that is not listed is unknown, and a check reports nothing that rests on it.
use ward_analysis_api::domain::types::TypeRef;

/// Types that the prelude brings into every file.
pub(super) const PRELUDE_TYPES: [&str; 5] = ["Vec", "String", "Option", "Result", "Box"];

/// Types a file may import from `std`, `core` or `alloc`, which keep their short name.
pub(super) const STD_TYPES: [&str; 28] = [
    "Vec", "String", "Option", "Result", "Box", "Rc", "Arc", "HashMap", "HashSet", "BTreeMap", "BTreeSet",
    "VecDeque", "BinaryHeap", "RwLock", "Mutex", "Cell", "RefCell", "Peekable", "Any", "NonZero",
    "NonZeroU8", "NonZeroU16", "NonZeroU32", "NonZeroU64", "NonZeroUsize", "NonZeroI32", "NonZeroI64", "NonZeroIsize",
];

const INTEGERS: [(&str, bool, u32); 12] = [
    ("u8", false, 8), ("u16", false, 16), ("u32", false, 32), ("u64", false, 64), ("u128", false, 128), ("usize", false, 64),
    ("i8", true, 8), ("i16", true, 16), ("i32", true, 32), ("i64", true, 64), ("i128", true, 128), ("isize", true, 64),
];

const FLOATS: [&str; 2] = ["f32", "f64"];

/// The primitive types.
pub(super) fn is_primitive(name: &str) -> bool {
    name == "bool" || name == "char" || name == "str" || FLOATS.contains(&name) || integer(name).is_some()
}

/// The signedness and width of an integer type; `usize` and `isize` have the width the target gives,
/// which is never known here, so they are 0.
pub(super) fn integer(name: &str) -> Option<(bool, u32)> {
    INTEGERS.iter().find(|(known, _, _)| *known == name).map(|(known, signed, bits)| (*signed, if known.ends_with("size") { 0 } else { *bits }))
}

/// A type with no arguments.
pub(super) fn plain(name: &str) -> TypeRef {
    TypeRef { name: name.to_owned(), arguments: Vec::new(), array_depth: 0, primitive: is_primitive(name) }
}

/// A type with arguments.
pub(super) fn with(name: &str, arguments: Vec<TypeRef>) -> TypeRef {
    TypeRef { arguments, ..plain(name) }
}

/// The type whose value `Type::function(..)` makes.
pub(super) fn constructed(type_name: &str, function: &str) -> bool {
    let makes = matches!(type_name, "Vec" | "String" | "VecDeque" | "BinaryHeap" | "HashMap" | "HashSet" | "BTreeMap" | "BTreeSet");
    let wraps = matches!(type_name, "Box" | "Rc" | "Arc" | "RwLock" | "Mutex" | "Cell" | "RefCell");
    (makes && matches!(function, "new" | "with_capacity" | "default")) || (wraps && function == "new")
}

/// Whether the type is an iterator the table knows.
pub fn is_iterator(name: &str) -> bool {
    matches!(name, "Iter" | "IterMut" | "IntoIter" | "Peekable" | "Adapter" | "Chars" | "Bytes" | "Lines")
}

fn is_collection(name: &str) -> bool {
    matches!(name, "Vec" | "VecDeque" | "BinaryHeap" | "HashMap" | "HashSet" | "BTreeMap" | "BTreeSet" | "[]" | "Option" | "Result") || name.starts_with("[;")
}

fn is_text(name: &str) -> bool {
    name == "String" || name == "str"
}

/// The type a method of a standard type returns, for a receiver already stripped of references.
pub(super) fn method(receiver: &TypeRef, name: &str) -> Option<TypeRef> {
    let owner = receiver.name.as_str();
    if is_iterator(owner) {
        return iterator_method(receiver, name);
    }
    if integer(owner).is_some() {
        return matches!(name, "leading_zeros" | "trailing_zeros" | "count_ones" | "count_zeros").then(|| plain("u32"));
    }
    if owner.starts_with("NonZero") {
        return (name == "get").then(|| non_zero_value(receiver)).flatten();
    }
    collection_method(owner, name).or_else(|| text_method(owner, name)).or_else(|| unwrap_method(receiver, name))
}

fn collection_method(owner: &str, name: &str) -> Option<TypeRef> {
    if !is_collection(owner) {
        return None;
    }
    match name {
        "len" => Some(plain("usize")),
        "is_empty" => Some(plain("bool")),
        "iter" => Some(plain("Iter")),
        "iter_mut" => Some(plain("IterMut")),
        "into_iter" => Some(plain("IntoIter")),
        _ => None,
    }
}

fn text_method(owner: &str, name: &str) -> Option<TypeRef> {
    if !is_text(owner) {
        return None;
    }
    match name {
        "len" => Some(plain("usize")),
        "is_empty" => Some(plain("bool")),
        "chars" => Some(plain("Chars")),
        "bytes" => Some(plain("Bytes")),
        "lines" => Some(plain("Lines")),
        "to_string" => Some(plain("String")),
        _ => None,
    }
}

fn unwrap_method(receiver: &TypeRef, name: &str) -> Option<TypeRef> {
    let unwraps = matches!(name, "unwrap" | "expect" | "unwrap_or_default") && matches!(receiver.name.as_str(), "Option" | "Result");
    if unwraps { receiver.arguments.first().cloned() } else { None }
}

fn iterator_method(receiver: &TypeRef, name: &str) -> Option<TypeRef> {
    match name {
        "peekable" => Some(plain("Peekable")),
        "by_ref" => Some(with("&mut", vec![receiver.clone()])),
        "take" | "skip" | "cloned" | "copied" | "rev" | "enumerate" | "map" | "filter" | "chain" | "zip" | "step_by" | "take_while" | "skip_while" => Some(plain("Adapter")),
        _ => None,
    }
}

/// The integer type a `NonZero` type holds: `NonZeroU32` holds `u32`, `NonZero<u32>` holds `u32`.
fn non_zero_value(receiver: &TypeRef) -> Option<TypeRef> {
    if let Some(argument) = receiver.arguments.first() {
        return integer(&argument.name).map(|_| argument.clone());
    }
    let suffix = receiver.name.strip_prefix("NonZero")?.to_ascii_lowercase();
    integer(&suffix).map(|_| plain(&suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_zero_type_holds_the_integer_its_name_or_argument_gives() {
        assert_eq!(method(&plain("NonZeroU32"), "get"), Some(plain("u32")));
        assert_eq!(method(&with("NonZero", vec![plain("u8")]), "get"), Some(plain("u8")));
        assert_eq!(method(&plain("NonZero"), "get"), None);
    }

    #[test]
    fn an_unknown_method_gives_no_type() {
        assert_eq!(method(&plain("Vec"), "frobnicate"), None);
        assert_eq!(method(&plain("Vec"), "len"), Some(plain("usize")));
    }
}
