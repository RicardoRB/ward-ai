//! What the name of a call without a receiver reaches: the functions, constructors and values the
//! file declares, the members a class inherits and those of an implicit receiver.
use super::callee::{Args, class_body, class_parameters, declarations};
use super::collections::{type_name, written_type};
use super::scopes::{
    CLASS_LIKE, Extension, Given, binds, declarations_of_file, extension_receiver, lambda_receiver, members, supertypes,
};
use super::visibility::{Callee, File, Lookup};
use super::{child, operand};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// What a receiver of a named type gives a call.
pub(super) enum Named {
    /// A member of a class of the file that has the name.
    Reaches(Callee),
    /// A type of the file or of the standard library with no member of the name.
    Nothing,
    /// A type that neither the file nor the standard library describes.
    Unknown,
}

impl<'a> File<'a> {
    /// What the name of a call without a receiver, with `ancestors` around it, reaches.
    pub(super) fn resolve(&self, name: &str, args: &Args, ancestors: &[&'a SyntaxNode]) -> Callee {
        self.reached(&Lookup::new(name, args), ancestors)
    }

    /// As `resolve`, for a lookup that says how to take an unread receiver.
    pub(super) fn reached(&self, call: &Lookup<'_>, ancestors: &[&'a SyntaxNode]) -> Callee {
        for (at, node) in ancestors.iter().enumerate().rev() {
            if let Some(found) = self.level(node, &ancestors[..at], call) {
                return found;
            }
        }
        Callee::Free
    }

    /// What one enclosing node makes the call reach, if anything.
    pub(super) fn level(&self, node: &'a SyntaxNode, above: &[&'a SyntaxNode], call: &Lookup<'_>) -> Option<Callee> {
        if binds(node, call.name) {
            return Some(Callee::Value);
        }
        match node.kind.as_str() {
            "statements" => Self::among(declarations(node), call),
            "functionDeclaration" | "propertyDeclaration" => self.written_receiver(node, above, call),
            "functionLiteral" => match lambda_receiver(node, above)? {
                Given::Expression(expression) => self.expression_receiver(expression, above, call),
                Given::Unknown => unread(call),
            },
            kind if CLASS_LIKE.contains(&kind) => self.class_level(node, call),
            "kotlinFile" => self.file_level(node, call),
            _ => None,
        }
    }

    /// The imports and the top-level declarations of the file.
    fn file_level(&self, root: &'a SyntaxNode, call: &Lookup<'_>) -> Option<Callee> {
        let own = |path: &str| path.rsplit_once('.').map_or("", |(package, _)| package) == self.package;
        if let Some((_, path)) = self.imports.iter().find(|(simple, path)| simple == call.name && !own(path)) {
            return Some(Callee::Imported(path.clone()));
        }
        Self::among(declarations_of_file(root), call)
    }

    /// The members of a class or an object, and those it inherits.
    fn class_level(&self, class: &'a SyntaxNode, call: &Lookup<'_>) -> Option<Callee> {
        if let Some(found) = Self::among(members(class), call) {
            return Some(found);
        }
        if class_parameters(class).iter().any(|p| child(p, "simpleIdentifier").is_some_and(|n| text(n) == call.name)) {
            return Some(Callee::Value);
        }
        self.inherited(class, call, &mut BTreeSet::new())
    }

    /// What a member call of an instance of `class` reaches: a member of the class is not certain
    /// when a supertype that the file does not declare may give another one.
    pub(super) fn instance_reaches(&self, class: &'a SyntaxNode, call: &Lookup<'_>) -> Option<Callee> {
        let found = self.class_level(class, call)?;
        let open = matches!(self.inherited(class, call, &mut BTreeSet::new()), Some(Callee::Hidden));
        Some(if open { Callee::Hidden } else { found })
    }

    /// What the supertypes of `class` and of its companion give the name: those of the file by
    /// their declarations, the others by the facts of the class.
    fn inherited(&self, class: &'a SyntaxNode, call: &Lookup<'_>, seen: &mut BTreeSet<usize>) -> Option<Callee> {
        if !seen.insert(class.span.start_offset()) {
            return None;
        }
        let companions = class_body(class).flat_map(declarations).filter(|d| d.kind == "companionObject");
        let mut outside = Vec::new();
        for holder in std::iter::once(class).chain(companions) {
            for supertype in supertypes(holder) {
                let Some(found) = supertype.as_ref().and_then(|name| self.classes.get(name)) else {
                    outside.push((holder, supertype));
                    continue;
                };
                for declared in found {
                    let level = Self::among(members(declared), call).or_else(|| self.inherited(declared, call, seen));
                    if level.is_some() {
                        return level;
                    }
                }
            }
        }
        if outside.is_empty() {
            return None;
        }
        let from_class = outside.iter().all(|(holder, _)| std::ptr::eq(*holder, class));
        let written: Vec<Option<String>> = outside.into_iter().map(|(_, name)| name).collect();
        (!from_class || !self.facts_rule_out(class, &written, call)).then_some(Callee::Hidden)
    }

    /// What the receiver of the extension `node`, written as its type, gives the call. An
    /// extension writes its receiver down, so an unread one may have the name; a lambda does not
    /// say whether it has one, and only the functions of `lambda_receiver` are taken to give it.
    fn written_receiver(&self, node: &SyntaxNode, above: &[&SyntaxNode], call: &Lookup<'_>) -> Option<Callee> {
        let receiver = match extension_receiver(node) {
            Extension::Not => return None,
            Extension::Unread => return unread(call),
            Extension::Of(receiver) => receiver,
        };
        let Some(name) = type_name(receiver) else { return unread(call) };
        match self.named_receiver(&name, call) {
            Named::Reaches(callee) => Some(callee),
            Named::Nothing => None,
            Named::Unknown => {
                if call.past_unread && !self.has_facts(receiver) {
                    return None;
                }
                let lacks = self.receiver_lacks(receiver, &name, (node, above), call.name);
                (!lacks).then_some(Callee::Hidden)
            }
        }
    }

    /// What a receiver of the type `name` gives the call, as far as the file and the standard
    /// library say.
    pub(super) fn named_receiver(&self, name: &str, call: &Lookup<'_>) -> Named {
        if let Some(found) = self.classes.get(name) {
            let level = found.iter().find_map(|class| self.class_level(class, call));
            return level.map_or(Named::Nothing, Named::Reaches);
        }
        if self.is_standard_type(name) { Named::Nothing } else { Named::Unknown }
    }

    /// What the receiver `expression` of a lambda gives the call.
    fn expression_receiver(&self, expression: &'a SyntaxNode, above: &[&'a SyntaxNode], call: &Lookup<'_>) -> Option<Callee> {
        let value = operand(expression);
        let written = (value.kind == "simpleIdentifier").then(|| written_type(&text(value), above)).flatten();
        match written.map(|name| self.named_receiver(&name, call)) {
            Some(Named::Reaches(callee)) => return Some(callee),
            Some(Named::Nothing) => return None,
            Some(Named::Unknown) | None => {}
        }
        let Some(members) = self.types.members_of(&expression.span) else { return unread(call) };
        self.may_have(members, call.name).then_some(Callee::Hidden)
    }
}

/// What a receiver that nothing describes gives the call.
fn unread(call: &Lookup<'_>) -> Option<Callee> {
    (!call.past_unread).then_some(Callee::Hidden)
}
