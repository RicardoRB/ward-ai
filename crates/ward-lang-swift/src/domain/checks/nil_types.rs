//! How many optionals a written Swift type has, for `swift-redundant-nil-coalescing`, given the
//! names of the file that may themselves stand for an optional.
use super::nil_declarations::Optionality;
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names the usual generic types give their parameters, which an extension or a protocol reads
/// without declaring them.
const PLACEHOLDERS: [&str; 5] = ["Element", "Value", "Wrapped", "Output", "Success"];

/// A member of an array or a set that gives one of its elements, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Member {
    First,
    Last,
    FirstWhere,
    LastWhere,
    Min,
    Max,
    RandomElement,
    PopLast,
}

impl Member {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::First | Self::FirstWhere => "first",
            Self::Last | Self::LastWhere => "last",
            Self::Min => "min",
            Self::Max => "max",
            Self::RandomElement => "randomElement",
            Self::PopLast => "popLast",
        }
    }

    /// A set has no order to take the last element of.
    fn of_a_set(self) -> bool {
        !matches!(self, Self::Last | Self::LastWhere | Self::PopLast)
    }
}

/// The collection types the rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Collection {
    Array,
    Set,
    Dictionary,
}

/// The type names of one file.
pub(super) struct TypeNames<'a> {
    /// Names whose type may be an optional: generic parameters, associated types and aliases.
    optional: BTreeSet<String>,
    /// Every type and alias the file declares.
    declared: BTreeSet<String>,
    root: &'a SyntaxNode,
}

impl<'a> TypeNames<'a> {
    pub(super) fn of(root: &'a SyntaxNode) -> Self {
        let mut names = Self { optional: BTreeSet::from(["Optional".to_owned()]), declared: BTreeSet::new(), root };
        names.declare_types();
        names.declare_generics();
        names.follow_aliases();
        names
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.declared.contains(name)
    }

    fn declare_types(&mut self) {
        for kind in ["class_name", "struct_name", "enum_name", "protocol_name", "actor_name", "typealias_name"] {
            self.declared.extend(descendants(self.root, kind).into_iter().map(compact));
        }
    }

    fn declare_generics(&mut self) {
        for generic in descendants(self.root, "generic_parameter") {
            self.optional.extend(leaves(generic).first().and_then(|leaf| token(leaf)).map(str::to_owned));
        }
        for associated in descendants(self.root, "protocol_associated_type_declaration") {
            self.optional.extend(child(associated, "typealias_name").map(compact));
        }
        let borrows = ["extension_declaration", "protocol_declaration"].iter().any(|kind| !descendants(self.root, kind).is_empty());
        if borrows {
            let unnamed = PLACEHOLDERS.iter().filter(|name| !self.declared.contains(**name));
            self.optional.extend(unnamed.map(|name| (*name).to_owned()));
        }
    }

    /// Adds each alias of an optional, and each alias of such an alias.
    fn follow_aliases(&mut self) {
        let aliases = descendants(self.root, "typealias_declaration");
        loop {
            let before = self.optional.len();
            for alias in &aliases {
                let target = child(alias, "typealias_assignment").and_then(|a| child(a, "type_"));
                let may_be = target.is_none_or(|target| {
                    let (marks, core) = self.peel(target);
                    marks > 0 || self.may_be_optional(core)
                });
                if may_be {
                    self.optional.extend(child(alias, "typealias_name").map(compact));
                }
            }
            if self.optional.len() == before {
                return;
            }
        }
    }

    /// `T?` is a single optional, `T??` a double one; a type that is not written with `?`, or whose
    /// name may stand for an optional, is not known.
    pub(super) fn depth(&self, type_: &SyntaxNode) -> Optionality {
        let (marks, core) = self.peel(type_);
        self.of_depth(marks, core)
    }

    fn of_depth(&self, marks: usize, core: &SyntaxNode) -> Optionality {
        match marks {
            n if n >= 2 => Optionality::Double,
            1 if !self.may_be_optional(core) => Optionality::Single,
            _ => Optionality::Unknown,
        }
    }

    /// What a subscript of a value of `type_` is: an element of `[V]` is optional when `V` is; a
    /// lookup in `[K: V]` adds one level to that.
    pub(super) fn element(&self, type_: &SyntaxNode) -> Optionality {
        match self.collection(type_) {
            Some((Collection::Array, value)) => self.of_value(value, 0),
            Some((Collection::Dictionary, value)) => self.of_value(value, 1),
            _ => Optionality::Unknown,
        }
    }

    /// What `member` of a value of `type_` is: one optional more than an element.
    pub(super) fn member(&self, type_: &SyntaxNode, member: Member) -> Optionality {
        match self.collection(type_) {
            Some((Collection::Array, value)) => self.of_value(value, 1),
            Some((Collection::Set, value)) if member.of_a_set() => self.of_value(value, 1),
            _ => Optionality::Unknown,
        }
    }

    /// What a `value` of a collection is after the collection wraps it in `added` optionals.
    fn of_value(&self, value: &SyntaxNode, added: usize) -> Optionality {
        let (marks, core) = self.peel(value);
        if marks == 0 && self.may_be_optional(core) {
            return Optionality::Unknown;
        }
        self.of_depth(marks + added, core)
    }

    /// The collection a type that is not optional names, with the type of its values.
    fn collection<'t>(&self, type_: &'t SyntaxNode) -> Option<(Collection, &'t SyntaxNode)> {
        let (marks, core) = self.peel(type_);
        if marks != 0 {
            return None;
        }
        let sugar = core.children.iter().find(|c| matches!(c.kind.as_str(), "array_type" | "dictionary_type"));
        if let Some(sugar) = sugar {
            let kind = if sugar.kind == "array_type" { Collection::Array } else { Collection::Dictionary };
            return sugar.children.iter().rfind(|c| c.kind == "type_").map(|value| (kind, value));
        }
        let (name, arguments) = self.standard_generic(core)?;
        match (name, arguments.as_slice()) {
            ("Array", [value]) => Some((Collection::Array, value)),
            ("Set", [value]) => Some((Collection::Set, value)),
            ("Dictionary", [_, value]) => Some((Collection::Dictionary, value)),
            _ => None,
        }
    }

    /// The name and arguments of `Name<…>` or `Swift.Name<…>`, unless the file declares a type of
    /// that name itself.
    fn standard_generic<'t>(&self, core: &'t SyntaxNode) -> Option<(&'t str, Vec<&'t SyntaxNode>)> {
        let identifier = child(core, "type_identifier")?;
        let part = match identifier.children.as_slice() {
            [module, dot, rest] if token(dot) == Some(".") && compact(module) == "Swift" => rest,
            _ => identifier,
        };
        // any other qualified name has no generic arguments of its own here
        let name = child(part, "type_name").and_then(simple_name)?;
        let list = child(part, "generic_argument_clause").and_then(|clause| child(clause, "generic_argument_list"))?;
        let arguments = list.children.iter().filter_map(|argument| child(argument, "type_")).collect();
        (!self.declares(name)).then_some((name, arguments))
    }

    /// The number of optionals a type is written with and the type below them, looking through
    /// `?`, `Optional<…>`, parentheses and `any`/`some`.
    fn peel<'t>(&self, type_: &'t SyntaxNode) -> (usize, &'t SyntaxNode) {
        match type_.children.as_slice() {
            [inner, mark] if inner.kind == "type_" && token(mark) == Some("?") => self.wrapped_in_one(inner),
            [keyword, inner] if keyword.kind == "contextual_keyword" && inner.kind == "type_" => self.peel(inner),
            [tuple] if tuple.kind == "tuple_type" => parenthesized(tuple).map_or((0, type_), |inner| self.peel(inner)),
            _ => match self.standard_generic(type_) {
                Some(("Optional", arguments)) if arguments.len() == 1 => self.wrapped_in_one(arguments[0]),
                _ => (0, type_),
            },
        }
    }

    fn wrapped_in_one<'t>(&self, inner: &'t SyntaxNode) -> (usize, &'t SyntaxNode) {
        let (marks, core) = self.peel(inner);
        (marks + 1, core)
    }

    /// Whether a type written without `?` may still be an optional: a name in `optional` or an
    /// implicitly unwrapped type.
    fn may_be_optional(&self, core: &SyntaxNode) -> bool {
        if core.children.iter().any(|c| token(c) == Some("!")) {
            return true;
        }
        child(core, "type_identifier").is_some_and(|name| self.names_optional(name))
    }

    /// Whether a part of the qualified name, its generic arguments left out, may be an optional.
    fn names_optional(&self, identifier: &SyntaxNode) -> bool {
        identifier.children.iter().any(|part| match part.kind.as_str() {
            "type_identifier" => self.names_optional(part),
            "type_name" => simple_name(part).is_some_and(|name| self.optional.contains(name)),
            _ => false,
        })
    }
}

/// The name of a `type_name`, its generic arguments left out.
fn simple_name(type_name: &SyntaxNode) -> Option<&str> {
    child(type_name, "declaration_identifier").and_then(|name| leaves(name).first().copied()).and_then(token)
}

/// The type in parentheses that hold exactly one type and no label.
fn parenthesized(tuple: &SyntaxNode) -> Option<&SyntaxNode> {
    let list = child(tuple, "tuple_type_element_list")?;
    match list.children.as_slice() {
        [element] => match element.children.as_slice() {
            [type_] if type_.kind == "type_" => Some(type_),
            _ => None,
        },
        _ => None,
    }
}
