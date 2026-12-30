//! Returned boxes whose value the file shows to be larger than 128 bytes, which is worth keeping off the stack. A
//! size is the least the type can have: a part that the file does not say the size of counts as nothing.
use crate::domain::trees::{all, text};
use super::declared_paths::Declared;
use super::structs::definitions;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The largest value that is cheaper to return than to box.
const LARGEST_RETURNED: u64 = 128;
/// How deep a type may name other types of the file before its parts count as nothing.
const DEPTH: u8 = 8;

/// The sizes of the primitive types, and of the three words of a `String` or `Vec` on a 64-bit target.
const ONE_BYTE: u64 = 1;
const TWO_BYTES: u64 = 2;
const FOUR_BYTES: u64 = 4;
const EIGHT_BYTES: u64 = 8;
const SIXTEEN_BYTES: u64 = 16;
const THREE_WORDS: u64 = 24;

/// The return types of the file that box a large value.
pub fn large_boxes(root: &SyntaxNode) -> Vec<Span> {
    let structs: BTreeMap<String, Vec<String>> = definitions(root)
        .into_iter()
        .map(|def| (def.name, def.fields.into_iter().map(|(_, ty)| ty).collect()))
        .collect();
    let types = Declared::of(root, &["structStruct", "tupleStruct", "enumeration", "union_"], &["functionReturnType"]);
    all(root, "functionReturnType")
        .into_iter()
        .filter(|returned| {
            let written = text(returned);
            boxed_type(&written).is_some_and(|inner| {
                // A name of the file's structs means the one that the path names from here.
                let elsewhere = structs.contains_key(inner) && types.resolve(inner, returned.span).is_none();
                !elsewhere && size(inner, &structs, DEPTH) > LARGEST_RETURNED
            })
        })
        .map(|returned| returned.span)
        .collect()
}

fn boxed_type(written: &str) -> Option<&str> {
    written.strip_prefix("->")?.strip_prefix("Box<")?.strip_suffix('>')
}

fn size(written: &str, structs: &BTreeMap<String, Vec<String>>, depth: u8) -> u64 {
    if let Some(array) = written.strip_prefix('[').and_then(|a| a.strip_suffix(']')) {
        let Some((element, length)) = array.rsplit_once(';') else { return 0 };
        let length = length.replace('_', "").parse::<u64>().unwrap_or(0);
        return size(element, structs, depth).saturating_mul(length);
    }
    match written {
        "bool" | "u8" | "i8" => ONE_BYTE,
        "u16" | "i16" => TWO_BYTES,
        "u32" | "i32" | "f32" | "char" => FOUR_BYTES,
        "u64" | "i64" | "f64" | "usize" | "isize" => EIGHT_BYTES,
        "u128" | "i128" => SIXTEEN_BYTES,
        "String" => THREE_WORDS,
        _ if written.starts_with("Vec<") => THREE_WORDS,
        _ => depth.checked_sub(1).map_or(0, |left| {
            structs
                .get(written)
                .map_or(0, |fields| fields.iter().map(|field| size(field, structs, left)).fold(0, u64::saturating_add))
        }),
    }
}
