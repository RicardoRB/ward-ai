//! `swift-typesafe-array-init`, as `SwiftTypesafeArrayInitCheck` finds it: an identity `map` over
//! a sequence, which `Array(...)` writes type-safely. The receiver is a sequence by its type facts
//! or, without them, by the text of the file (`SwiftSyntaxSequence`).
use super::trees::{compact, descendants, leaves, token};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const SEQUENCE_NAMES: [&str; 5] = ["Array", "ArraySlice", "ContiguousArray", "Set", "Dictionary"];
const SEQUENCE_TYPES: &str = "Sequence|Collection";

fn java(pattern: &str) -> Option<JavaRegex> {
    JavaRegex::new(pattern).ok()
}

/// Group of `IDENTITY_MAP` that holds the value the closure returns.
const RETURNED_GROUP: usize = 3;

static IDENTITY_MAP: LazyLock<Option<JavaRegex>> = LazyLock::new(|| java(r"^(.+)\.map\(?\{(?:(\w+)in)?(?:return)?(\$0|\w+)\}\)?$"));
static ARRAY_LITERAL: LazyLock<Option<JavaRegex>> = LazyLock::new(|| java(r"^\[.*\]$"));
static CONSTRUCTOR: LazyLock<Option<JavaRegex>> = LazyLock::new(|| java(r"^(\w+)\(\)$"));
static NAME: LazyLock<Option<JavaRegex>> = LazyLock::new(|| java(r"^\w+$"));

/// The check of the rule.
pub struct TypesafeArrayInit {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for TypesafeArrayInit {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.find(root, None)
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["postfix_expression"], &[FactKind::Type, FactKind::Shape])
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.find(root, Some(types))
    }
}

impl TypesafeArrayInit {
    fn find(&self, root: &SyntaxNode, types: Option<&UnitTypeFacts>) -> Vec<RuleMatch> {
        let Some(identity_map) = IDENTITY_MAP.as_ref() else {
            return Vec::new();
        };
        let file = compact(root);
        let mut found = Vec::new();
        for call in descendants(root, "postfix_expression") {
            let Some(identity) = identity_map.whole_captures(&compact(call)) else {
                continue;
            };
            if identity.get(2).unwrap_or("$0") != identity.text(RETURNED_GROUP) {
                continue;
            }
            let tokens = leaves(call);
            let map = (1..tokens.len()).find(|&i| token(tokens[i]) == Some("map") && token(tokens[i - 1]) == Some("."));
            if let Some(dot) = map.filter(|&dot| dot > 1)
                && let Some(by) = is_sequence(&tokens[..dot - 1], identity.text(1), types, &file)
            {
                found.push(RuleMatch::at(tokens[dot].span, self.message.clone()).with_certainty(by));
            }
        }
        found
    }
}

/// How sure the rule is that the receiver is a sequence, or none when it is not: `high` by its type
/// facts, `low` by the text of the file alone, which cannot tell a type from a name that looks like
/// one (#1030).
fn is_sequence(receiver_leaves: &[&SyntaxNode], receiver: &str, types: Option<&UnitTypeFacts>, file: &str) -> Option<Certainty> {
    let span = span_of(receiver_leaves);
    if let Some(types) = types
        && let Some(span) = span
        && let Some(type_) = types.type_of(&span)
    {
        let supertypes = types.shape_of(&span).map(|shape| shape.supertypes.as_slice()).unwrap_or_default();
        return is_sequence_type(type_, supertypes).then_some(Certainty::High);
    }
    holds(receiver, file).then_some(Certainty::Low)
}

fn is_sequence_type(type_: &TypeRef, supertypes: &[TypeRef]) -> bool {
    type_.array_depth > 0 || SEQUENCE_NAMES.contains(&type_.name.as_str()) || supertypes.iter().any(|s| matches!(s.name.as_str(), "Sequence" | "Collection"))
}

fn span_of(leaves: &[&SyntaxNode]) -> Option<Span> {
    let (first, last) = (leaves.first()?.span, leaves.last()?.span);
    Span::new(first.start_line(), first.start_column(), last.end_line(), last.end_column(), first.start_offset(), last.end_offset()).ok()
}

/// Whether the text of the file shows `receiver` is a sequence (`SwiftSyntaxSequence.holds`).
fn holds(receiver: &str, file: &str) -> bool {
    let whole = |pattern: &str| java(pattern).is_some_and(|regex| regex.is_whole_match(file));
    if ARRAY_LITERAL.as_ref().is_some_and(|literal| literal.is_whole_match(receiver)) {
        return true;
    }
    if let Some(constructor) = CONSTRUCTOR.as_ref().and_then(|c| c.whole_captures(receiver)) {
        let name = regex::escape(constructor.text(1));
        return whole(&format!(".*(?:struct|class|enum){name}:[^{{]*(?:{SEQUENCE_TYPES}).*"));
    }
    NAME.as_ref().is_some_and(|name| name.is_whole_match(receiver)) && has_sequence_type(receiver, file)
}

fn has_sequence_type(name: &str, file: &str) -> bool {
    let name = regex::escape(name);
    if java(&format!(r".*\b{name}:(?:\[|Array<|Set<).*")).is_some_and(|regex| regex.is_whole_match(file)) {
        return true;
    }
    let Some(generic) = java(&format!(r"\b{name}:(\w+)\b")) else {
        return false;
    };
    generic.captures_all(file).iter().any(|found| {
        let type_ = regex::escape(found.text(1));
        java(&format!(r".*<[^>]*\b{type_}:[^>,]*(?:{SEQUENCE_TYPES}).*")).is_some_and(|regex| regex.is_whole_match(file))
    })
}

#[cfg(test)]
mod tests {
    use super::holds;

    #[test]
    fn the_file_text_shows_a_sequence() {
        assert!(holds("[1,2]", ""));
        assert!(holds("Bag()", "structBag:Sequence{}"));
        assert!(!holds("Bag()", "structBag{}"));
        // compacted text glues `let` to the name, so only a parameter or member after punctuation counts
        assert!(holds("items", "funcf(items:[Int]){}"));
        assert!(!holds("items", "letitems:[Int]=[]"));
        assert!(holds("items", "funcf<T:Collection>(items:T){}"));
        assert!(!holds("items", "letitems:Int=0"));
    }
}
