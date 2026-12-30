//! How many optionals a written Swift type has, for `swift-redundant-nil-coalescing`, given the
//! names of the file that may themselves stand for an optional.
use super::nil_declarations::Optionality;
use super::trees::{child, compact, leaves, token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The type names of one file.
pub(super) struct TypeNames {
    /// Names whose type may be an optional: generic parameters, associated types and aliases.
    pub(super) optional: BTreeSet<String>,
    /// Every type and alias the file declares.
    pub(super) declared: BTreeSet<String>,
}

impl TypeNames {
    pub(super) fn declares(&self, name: &str) -> bool {
        self.declared.contains(name)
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

    /// What a `value` of a collection is after the collection wraps it in `added` optionals.
    pub(super) fn of_value(&self, value: &SyntaxNode, added: usize) -> Optionality {
        let (marks, core) = self.peel(value);
        if marks == 0 && self.may_be_optional(core) {
            return Optionality::Unknown;
        }
        self.of_depth(marks + added, core)
    }

    /// The name and arguments of `Name<…>` or `Swift.Name<…>`, unless the file declares a type of
    /// that name itself.
    pub(super) fn standard_generic<'t>(&self, core: &'t SyntaxNode) -> Option<(&'t str, Vec<&'t SyntaxNode>)> {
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
    pub(super) fn peel<'t>(&self, type_: &'t SyntaxNode) -> (usize, &'t SyntaxNode) {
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
    pub(super) fn may_be_optional(&self, core: &SyntaxNode) -> bool {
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
