//! The checks that rest on what a name resolves to: a variant of an enum, the fields of a struct, a
//! type of another crate. Each reads the facts the resolver gives for the spans it asks about.
use super::shapes::{call, cast, every};
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, children, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

/// A tuple variant used as a function pointer in a cast, such as `Kind::Named as u8`.
#[must_use]
pub fn cast_enum_constructor(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter_map(|node| cast(node).map(|(operand, _)| (node, operand)))
            .filter(|(_, operand)| types.at(&operand.span).annotations.iter().any(|note| note == "variant:tuple"))
            .map(|(node, _)| node.span)
            .collect()
    })
}

/// The field names a struct pattern lists.
fn listed(pattern: &SyntaxNode) -> BTreeSet<String> {
    every(pattern, "structPatternField").into_iter().filter_map(|field| find(field, "identifier")).map(name).collect()
}

/// The fields of the struct a pattern names, with whether each is public, and whether the struct
/// is `#[non_exhaustive]`; none when the project does not declare the struct.
fn fields_of<'a>(pattern: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<(Vec<(&'a str, bool)>, bool)> {
    let facts = types.at(&pattern.span);
    let members = facts.members.as_deref()?;
    let fields = members.fields.iter().map(|f| (f.name.as_str(), f.annotations.iter().any(|a| a == "pub"))).collect();
    Some((fields, facts.annotations.iter().any(|a| a == "non_exhaustive")))
}

/// A struct pattern with a `..` that omits nothing: every field is named.
#[must_use]
pub fn rest_pat_in_fully_bound_structs(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["structPattern"], |root, types| {
        every(root, "structPattern")
            .into_iter()
            .filter_map(|pattern| {
                let rest = find(pattern, "structPatternEtCetera")?;
                let (fields, non_exhaustive) = fields_of(pattern, types)?;
                let named = listed(pattern);
                let all = !fields.is_empty() && fields.iter().all(|(field, _)| named.contains(*field));
                (all && !non_exhaustive).then_some(rest.span)
            })
            .collect()
    })
}

/// A struct pattern whose `..` leaves out a public field.
#[must_use]
pub fn rest_pattern_accessible_field(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["structPattern"], |root, types| {
        every(root, "structPattern")
            .into_iter()
            .filter_map(|pattern| {
                let rest = find(pattern, "structPatternEtCetera")?;
                let (fields, non_exhaustive) = fields_of(pattern, types)?;
                let named = listed(pattern);
                let leaves_public = fields.iter().any(|(field, public)| *public && !named.contains(*field));
                (leaves_public && !non_exhaustive).then_some(rest.span)
            })
            .collect()
    })
}

const REGEX_TYPES: [&str; 4] = ["regex::Regex", "regex::RegexBuilder", "regex::bytes::Regex", "regex::bytes::RegexBuilder"];

/// A call that builds a `regex` crate regular expression from a literal that does not compile.
#[must_use]
pub fn invalid_regex(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter_map(|node| {
                let target = types.call_target(&node.span)?;
                let owner = target.declaring_type.as_ref()?.name.as_str();
                if target.name != "new" || !REGEX_TYPES.contains(&owner) {
                    return None;
                }
                let argument = *call(node)?.arguments.first()?;
                let pattern = string_value(&text(argument))?;
                let valid = if owner.contains("bytes") { regex::bytes::Regex::new(&pattern).is_ok() } else { regex::Regex::new(&pattern).is_ok() };
                (!valid).then_some(argument.span)
            })
            .collect()
    })
}

/// The value of a string literal written `"..."` or `r"..."`, `r#"..."#`; none for any other text.
fn string_value(literal: &str) -> Option<String> {
    if let Some(raw) = literal.strip_prefix('r') {
        let hashes = raw.chars().take_while(|c| *c == '#').count();
        let inner = raw[hashes..].strip_prefix('"')?;
        let closing = format!("\"{}", "#".repeat(hashes));
        return inner.strip_suffix(closing.as_str()).map(str::to_owned);
    }
    let inner = literal.strip_prefix('"')?.strip_suffix('"')?;
    unescape(inner)
}

fn unescape(inner: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0' => out.push('\0'),
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            '\'' => out.push('\''),
            '\n' => {
                while chars.next_if(|next| next.is_whitespace()).is_some() {}
            }
            'x' => {
                let digits: String = chars.by_ref().take(2).collect();
                out.push(char::from(u8::from_str_radix(&digits, HEX_RADIX).ok().filter(u8::is_ascii)?));
            }
            'u' => {
                chars.next_if_eq(&'{')?;
                let digits: String = chars.by_ref().take_while(|d| *d != '}').collect();
                out.push(char::from_u32(u32::from_str_radix(&digits, HEX_RADIX).ok()?)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// An implementation of the serde `Visitor` trait that has `visit_string` and not `visit_str`.
#[must_use]
pub fn serde_api_misuse(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["typePath"], |root, types| {
        every(root, "traitImpl")
            .into_iter()
            .filter(|implementation| {
                child(implementation, "typePath").and_then(|path| types.type_of(&path.span)).is_some_and(|ty| ty.name == "serde::de::Visitor")
            })
            .filter_map(|implementation| {
                let functions: Vec<&SyntaxNode> = children(implementation, "associatedItem").filter_map(|item| child(item, "function_")).collect();
                let named = |wanted: &str| functions.iter().find(|f| child(f, "identifier").is_some_and(|id| name(id) == wanted)).copied();
                let string = named("visit_string")?;
                named("visit_str").is_none().then(|| child(string, "identifier").map_or(string.span, |id| id.span))
            })
            .collect()
    })
}

/// A trait method that is `async` and never awaits, so it only needs to return a ready value.
struct UnusedAsyncTraitImpl {
    message: String,
}

#[must_use]
pub fn unused_async_trait_impl(message: String) -> Box<dyn RuleCheck> {
    Box::new(UnusedAsyncTraitImpl { message })
}

impl RuleCheck for UnusedAsyncTraitImpl {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        collect_unused(root, &mut found);
        found.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

/// The attribute `#[async_trait]` rewrites the methods of the impl it marks into boxed futures.
fn is_async_trait(item: &SyntaxNode) -> bool {
    children(item, "outerAttribute").any(|attribute| text(attribute).contains("async_trait"))
}

fn collect_unused(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "item" && !is_async_trait(node) {
        for block in every(node, "traitImpl") {
            found.extend(children(block, "associatedItem").filter_map(|item| child(item, "function_")).filter_map(unused_async));
        }
        return;
    }
    node.children.iter().for_each(|c| collect_unused(c, found));
}

fn unused_async(function: &SyntaxNode) -> Option<Span> {
    let qualifiers = child(function, "functionQualifiers")?;
    let body = child(function, "blockExpression")?;
    let never_awaits = every(body, "'await'").is_empty();
    (children(qualifiers, "'async'").next().is_some() && never_awaits).then(|| child(function, "identifier").map_or(function.span, |id| id.span))
}

#[cfg(test)]
mod tests {
    use super::string_value;

    #[test]
    fn a_string_literal_gives_its_value() {
        assert_eq!(string_value(r#""a\n\x41\u{42}\\""#).as_deref(), Some("a\nAB\\"));
        assert_eq!(string_value(r##"r#"a"b"#"##).as_deref(), Some("a\"b"));
        assert_eq!(string_value("\"a\\\n    b\"").as_deref(), Some("ab"));
    }

    #[test]
    fn text_that_is_not_a_plain_string_literal_gives_none() {
        assert_eq!(string_value("name"), None);
        assert_eq!(string_value(r#""\q""#), None);
        assert_eq!(string_value("b\"bytes\""), None);
    }
}
