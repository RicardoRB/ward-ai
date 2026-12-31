//! `swift-typesafe-array-init`, as `SwiftTypesafeArrayInitCheck` finds it: an identity `map` over
//! a sequence, which `Array(...)` writes type-safely. The receiver is a sequence by its type facts
//! or, without them, by the text of the file (`SwiftSyntaxSequence`).
use super::trees::{compact, descendants, leaves, token};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const SEQUENCE_NAMES: [&str; 5] = ["Array", "ArraySlice", "ContiguousArray", "Set", "Dictionary"];
const SEQUENCE_TYPES: [&str; 2] = ["Sequence", "Collection"];

fn java(pattern: &str) -> Option<JavaRegex> {
    JavaRegex::new(pattern).ok()
}

/// Group of `IDENTITY_MAP` that holds the value the closure returns.
const RETURNED_GROUP: usize = 3;

static IDENTITY_MAP: LazyLock<Option<JavaRegex>> = LazyLock::new(|| java(r"^(.+)\.map\(?\{(?:(\w+)in)?(?:return)?(\$0|\w+)\}\)?$"));
static ARRAY_LITERAL: LazyLock<Option<JavaRegex>> = LazyLock::new(|| java(r"^\[.*\]$"));
/// Characters that end a line: a pattern that matches the whole text of the file fails on one.
const LINE_ENDS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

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
        let file = FileText::of(&compact(root));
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
fn is_sequence(receiver_leaves: &[&SyntaxNode], receiver: &str, types: Option<&UnitTypeFacts>, file: &FileText) -> Option<Certainty> {
    let span = span_of(receiver_leaves);
    if let Some(types) = types
        && let Some(span) = span
        && let Some(type_) = types.type_of(&span)
    {
        let supertypes = types.shape_of(&span).map(|shape| shape.supertypes.as_slice()).unwrap_or_default();
        return is_sequence_type(type_, supertypes).then_some(Certainty::High);
    }
    file.holds(receiver).then_some(Certainty::Low)
}

fn is_sequence_type(type_: &TypeRef, supertypes: &[TypeRef]) -> bool {
    type_.array_depth > 0 || SEQUENCE_NAMES.contains(&type_.name.as_str()) || supertypes.iter().any(|s| matches!(s.name.as_str(), "Sequence" | "Collection"))
}

fn span_of(leaves: &[&SyntaxNode]) -> Option<Span> {
    let (first, last) = (leaves.first()?.span, leaves.last()?.span);
    Span::new(first.start_line(), first.start_column(), last.end_line(), last.end_column(), first.start_offset(), last.end_offset()).ok()
}

/// What the text of a file shows about sequences, read once for all its receivers
/// (`SwiftSyntaxSequence.holds`).
#[derive(Default)]
struct FileText {
    /// Names written with an array, `Array` or `Set` type.
    typed: HashSet<String>,
    /// The type names that a name is written with.
    named: HashMap<String, Vec<String>>,
    /// Generic parameters that a clause bounds by a sequence protocol.
    bounded: HashSet<String>,
    /// Types declared with a sequence protocol among what they inherit.
    conforming: HashSet<String>,
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn names_a_sequence(text: &str) -> bool {
    SEQUENCE_TYPES.iter().any(|protocol| text.contains(protocol))
}

impl FileText {
    fn of(file: &str) -> Self {
        let mut read = Self::default();
        if file.contains(LINE_ENDS) {
            return read;
        }
        // whether a `<` is open, since the last `>`
        let mut generic = false;
        let mut word = 0;
        for (at, character) in file.char_indices() {
            match character {
                '<' => generic = true,
                '>' => generic = false,
                ':' if word < at => read.annotation(&file[word..at], &file[at + 1..], generic),
                _ => {}
            }
            if !is_word(character) {
                word = at + character.len_utf8();
            }
        }
        read.conformances(file);
        read
    }

    /// `name:` followed by `rest`.
    fn annotation(&mut self, name: &str, rest: &str, generic: bool) {
        if ["[", "Array<", "Set<"].iter().any(|start| rest.starts_with(start)) {
            self.typed.insert(name.to_owned());
        }
        let type_: String = rest.chars().take_while(|&c| is_word(c)).collect();
        if !type_.is_empty() {
            self.named.entry(name.to_owned()).or_default().push(type_);
        }
        if generic && names_a_sequence(&rest[..rest.find(['>', ',']).unwrap_or(rest.len())]) {
            self.bounded.insert(name.to_owned());
        }
    }

    /// `struct Name: …Sequence` and the like, before the body of the type.
    fn conformances(&mut self, file: &str) {
        // where the next `{` and the last protocol before it stand, found once for each body head
        for keyword in ["struct", "class", "enum"] {
            let (mut brace, mut protocol) = (0, None);
            for (at, _) in file.match_indices(keyword) {
                let rest = &file[at + keyword.len()..];
                let name: String = rest.chars().take_while(|&c| is_word(c)).collect();
                let Some(inherited) = rest[name.len()..].strip_prefix(':') else { continue };
                let start = file.len() - inherited.len();
                if start > brace || brace == 0 {
                    brace = file[start..].find('{').map_or(file.len(), |found| start + found);
                    let head = &file[start..brace];
                    protocol = SEQUENCE_TYPES.iter().filter_map(|p| head.rfind(p)).max().map(|found| start + found);
                }
                if protocol.is_some_and(|found| found >= start) {
                    self.conforming.insert(name);
                }
            }
        }
    }

    /// Whether the text shows that `receiver` is a sequence.
    fn holds(&self, receiver: &str) -> bool {
        if ARRAY_LITERAL.as_ref().is_some_and(|literal| literal.is_whole_match(receiver)) {
            return true;
        }
        if let Some(constructor) = CONSTRUCTOR.as_ref().and_then(|c| c.whole_captures(receiver)) {
            return self.conforming.contains(constructor.text(1));
        }
        NAME.as_ref().is_some_and(|name| name.is_whole_match(receiver)) && self.has_sequence_type(receiver)
    }

    fn has_sequence_type(&self, name: &str) -> bool {
        self.typed.contains(name) || self.named.get(name).is_some_and(|types| types.iter().any(|type_| self.bounded.contains(type_)))
    }
}

#[cfg(test)]
mod tests {
    use super::FileText;

    fn holds(receiver: &str, file: &str) -> bool {
        FileText::of(file).holds(receiver)
    }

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

    #[test]
    fn a_text_of_several_lines_shows_nothing() {
        assert!(!holds("items", "lets=\"\"\"\nx\n\"\"\"funcf(items:[Int]){}"));
    }
}
