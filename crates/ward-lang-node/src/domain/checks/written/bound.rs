//! The type of a name that a pattern takes out of an object the file writes the type of, and of a
//! member of the variable of a `for ... of` over an array of such objects. Only an object type the
//! file writes itself is read: one literal type, interface or alias, never a union.

use super::Written;
use super::functions::annotation;
use super::syntax::{child, joined, only_child_chain, peeled, unwrap};
use super::types::{element_of, union};
use crate::domain::checks::type_text::written_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::Binding;
use ward_analysis_engine::domain::check::leaf_text;

/// The nodes between a pattern and the parameter or declaration it belongs to.
const PATTERN_WRAPPERS: [&str; 3] = ["assignable", "bindingPattern", "identifierOrPattern"];
const HOLDERS: [&str; 4] = ["formalParameterArg", "requiredParameter", "optionalParameter", "variableDeclaration"];

impl<'u> Written<'u> {
    /// The written type of `expression` when a pattern or a loop gives its name a member of an
    /// object type; none when the file does not say for sure.
    #[must_use]
    pub fn bound_type(&self, expression: &SyntaxNode) -> Option<String> {
        let expression = unwrap(expression);
        let root = self.index.root?;
        match expression.children.as_slice() {
            [] => self.taken(expression, root),
            [object, dot, member] if dot.kind == "'.'" => self.of_element(peeled(object), &joined(member), root),
            _ => None,
        }
    }

    /// A name that a property of an object pattern declares.
    fn taken(&self, leaf: &SyntaxNode, root: &'u SyntaxNode) -> Option<String> {
        let binding = self.single(leaf)?;
        let declared = binding.declaration.start_offset();
        let path = path_to(root, declared);
        let at = path.iter().rposition(|node| node.kind == "propertyAssignment")?;
        let (key, defaulted) = property(path[at], declared)?;
        let pattern = at.checked_sub(1)?;
        let holder = path[..pattern].iter().rposition(|node| !PATTERN_WRAPPERS.contains(&node.kind.as_str()))?;
        let node = path[holder];
        if path[pattern].kind != "objectLiteral" || !HOLDERS.contains(&node.kind.as_str()) {
            return None;
        }
        let ty = match annotation(node) {
            Some(written) => self.member_of(written, &key, &path[..holder])?,
            None => self.member_of_value(node, &key)?,
        };
        Some(if defaulted { without_undefined(&ty) } else { ty })
    }

    /// `const { key } = source`, where nothing read `source` before, which could have narrowed it.
    fn member_of_value(&self, declaration: &SyntaxNode, key: &str) -> Option<String> {
        let value = peeled(super::syntax::initial_value(declaration)?);
        let source = self.name(value)?;
        let declared = source.declaration.start_offset();
        if self.index.first_uses.get(&declared) != Some(&value.span.start_offset()) {
            return None;
        }
        let holder = self.index.declarations.get(&declared)?;
        self.member_of(annotation(holder.node)?, key, &holder.ancestors)
    }

    /// `x.key` of the `x` of `for (const x of xs)`.
    fn of_element(&self, object: &SyntaxNode, key: &str, root: &'u SyntaxNode) -> Option<String> {
        let declared = self.name(object)?.declaration.start_offset();
        let path = path_to(root, declared);
        let at = path.iter().rposition(|node| node.kind == "iterationStatement")?;
        // the name is the variable of the loop, not one declared in its body
        if path.get(at + 1)?.kind != "singleVariableDeclaration" {
            return None;
        }
        let parts = &path[at].children;
        let of = parts.iter().position(|part| leaf_text(part) == "of")?;
        let list = peeled(parts.get(of + 1)?);
        let holder = self.index.declarations.get(&self.name(list)?.declaration.start_offset())?;
        let element = element_of(&written_text(annotation(holder.node)?))?;
        self.member_of_named(&element, key, &holder.ancestors)
    }

    /// The binding of `value` when it is a name as it stands: a cast gives it another type.
    fn name(&self, value: &SyntaxNode) -> Option<&'u Binding> {
        value.children.is_empty().then(|| self.single(value)).flatten()
    }

    /// The binding of a name that its scope declares once.
    fn single(&self, leaf: &SyntaxNode) -> Option<&'u Binding> {
        self.binding(leaf).filter(|binding| self.index.declarations_of(binding) == 1)
    }

    /// The member `key` of the object type that `written` writes or names.
    fn member_of(&self, written: &SyntaxNode, key: &str, ancestors: &[&SyntaxNode]) -> Option<String> {
        let ty = only_child_chain(written);
        if ty.kind == "objectType" {
            return self.property_type(ty, key, ancestors);
        }
        self.member_of_named(&written_text(written), key, ancestors)
    }

    /// The member `key` of the one interface or alias `name` of the file, without parameters.
    fn member_of_named(&self, name: &str, key: &str, ancestors: &[&SyntaxNode]) -> Option<String> {
        let name = self.known_type(name, ancestors)?;
        let interfaces = self.index.interfaces.get(&name).map_or(&[][..], Vec::as_slice);
        let aliases = self.index.aliases.get(&name).map_or(&[][..], Vec::as_slice);
        let object = match (interfaces, aliases) {
            ([only], []) => child(only, "typeParameters").is_none().then(|| child(only, "objectType")).flatten()?,
            ([], [Some(value)]) => only_child_chain(value),
            _ => return None,
        };
        (object.kind == "objectType").then(|| self.property_type(object, key, ancestors)).flatten()
    }

    fn property_type(&self, object: &SyntaxNode, key: &str, ancestors: &[&SyntaxNode]) -> Option<String> {
        let list = child(child(object, "typeBody")?, "typeMemberList")?;
        let mut named = list
            .children
            .iter()
            .filter_map(|member| child(member, "propertySignatur"))
            .filter(|property| child(property, "propertyName").is_some_and(|name| joined(name) == key));
        let (Some(property), None) = (named.next(), named.next()) else { return None };
        let ty = self.known_type(&self.expanded(&written_text(annotation(property)?)), ancestors)?;
        let optional = child(property, "'?'").is_some();
        Some(if optional { union([ty.as_str(), "undefined"]) } else { ty })
    }
}

/// The key that the property of a pattern takes into the name at `declared`, and whether it has a
/// default; none for a rest element and for a nested pattern.
fn property(property: &SyntaxNode, declared: usize) -> Option<(String, bool)> {
    let (key, value) = match property.children.as_slice() {
        [name, colon, value] if colon.kind == "':'" => (Some(joined(name)), value),
        _ => (None, property),
    };
    let (target, defaulted) = match only_child_chain(value).children.as_slice() {
        [target, equals, _] if equals.kind == "'='" => (target, true),
        _ => (value, false),
    };
    let name = only_child_chain(target);
    (name.children.is_empty() && name.span.start_offset() == declared).then(|| (key.unwrap_or_else(|| leaf_text(name).to_owned()), defaulted))
}

fn without_undefined(ty: &str) -> String {
    union(super::types::members(ty).into_iter().filter(|member| *member != "undefined"))
}

/// The nodes from `root` down to the leaf that starts at `offset`.
fn path_to(root: &SyntaxNode, offset: usize) -> Vec<&SyntaxNode> {
    let mut path = vec![root];
    let mut at = root;
    loop {
        let after = at.children.partition_point(|child| child.span.start_offset() <= offset);
        let Some(next) = after.checked_sub(1).and_then(|last| at.children.get(last)) else { return path };
        path.push(next);
        at = next;
    }
}
