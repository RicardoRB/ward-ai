//! The class of the file that the receiver of a member call is an instance of: by the written type
//! of the name it is, or by the constructor call that it is or that a `val` is set from.
use super::callee::{Args, Signature};
use super::receivers::{Written, written};
use super::callee::constructors;
use super::scopes::{CLASS_LIKE, outer_receiver, plain_type};
use super::variables::{Variable, variable};
use super::visibility::{Callee, File, Lookup};
use super::{child, operand};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The name of a written type of one segment; a qualified or a function type gives none.
fn simple_type(node: &SyntaxNode) -> Option<String> {
    let qualified = visits(node, &|kind| kind == "userType")
        .iter()
        .any(|user| user.node.children.iter().filter(|c| c.kind == "simpleUserType").count() > 1);
    plain_type(node).filter(|_| !qualified)
}

/// Whether `node` declares a type parameter called `name`.
pub(super) fn has_type_parameter(node: &SyntaxNode, name: &str) -> bool {
    child(node, "typeParameters").is_some_and(|list| {
        list.children.iter().any(|p| child(p, "simpleIdentifier").is_some_and(|n| text(n) == name))
    })
}

impl<'a> File<'a> {
    /// The signatures that accept `args` among the members `name` of what the receiver of the call
    /// is, whose operation ends `ancestors`: `this`, an object, or an instance of a class of the
    /// file. `None` when the file does not say which member is called.
    pub(super) fn member_signatures(&self, name: &str, args: &Args, ancestors: &[&'a SyntaxNode]) -> Option<Vec<Signature>> {
        let head = outer_receiver(ancestors, ancestors.len().checked_sub(1)?);
        head.and_then(|head| self.members_called(head, name, args, ancestors)).or_else(|| {
            let class = self.instance_of(ancestors)?;
            match self.instance_reaches(class, &Lookup { name, args }) {
                Some(Callee::Declared(found)) => Some(found),
                _ => None,
            }
        })
    }

    /// The constructors that accept `args` of the class of the file that `name` names, for a call
    /// that a supertype or an implicit receiver the file does not read only might take: the
    /// declaration stands unless the file declares a function of that name, or the facts show one
    /// that an enclosing class inherits.
    pub(super) fn unshadowed_constructors(&self, name: &str, args: &Args, ancestors: &[&'a SyntaxNode]) -> Option<Vec<Signature>> {
        let class = self.class_named(name, ancestors).filter(|class| class.kind == "classDeclaration")?;
        let inherited = ancestors
            .iter()
            .filter(|node| CLASS_LIKE.contains(&node.kind.as_str()))
            .filter_map(|node| self.types.members_of(&node.span))
            .any(|members| members.inherited_methods.iter().any(|method| method.name == name));
        let mut found = constructors(class);
        found.retain(|signature| signature.accepts(args));
        (!inherited && !self.functions.contains(name) && !found.is_empty()).then_some(found)
    }

    /// The class of the file that the receiver is an instance of.
    pub(super) fn instance_of(&self, ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
        match written(ancestors) {
            Written::Head(head, above) => self.named_instance(operand(head), above),
            Written::Call(postfix, above) => {
                let [head, operation, ..] = postfix.children.as_slice() else { return None };
                self.constructed(head, operation, above)
            }
            Written::Other => None,
        }
    }

    /// The class of the value that the name `value` stands for.
    fn named_instance(&self, value: &SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
        if value.kind != "simpleIdentifier" {
            return None;
        }
        let (found, depth) = variable(value, ancestors);
        let declared_in = &ancestors[..depth];
        match found {
            Variable::Typed(ty) => self.class_named(&simple_type(ty)?, declared_in),
            Variable::SetFrom(expression) => {
                let [head, operation] = operand(expression).children.as_slice() else { return None };
                self.constructed(head, operation, declared_in)
            }
            Variable::Absent | Variable::Unread => None,
        }
    }

    /// The class that the call of `head` with `operation`, written inside `ancestors`, constructs:
    /// no function, value or import takes its name there.
    fn constructed(&self, head: &SyntaxNode, operation: &SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
        let head = operand(head);
        let suffix = child(operation, "callSuffix").filter(|_| head.kind == "simpleIdentifier")?;
        let name = text(head);
        let class = self.class_named(&name, ancestors).filter(|class| class.kind == "classDeclaration")?;
        let called = !self.functions.contains(&name)
            && matches!(self.resolve(&name, &Args::of(suffix), ancestors), Callee::Declared(_));
        called.then_some(class)
    }

    /// The only class or object of the file that the simple name can mean inside `ancestors`.
    pub(super) fn class_named(&self, name: &str, ancestors: &[&SyntaxNode]) -> Option<&'a SyntaxNode> {
        let &[class] = self.classes.get(name)?.as_slice() else { return None };
        let taken = self.aliases.contains(name)
            || self.imports.iter().any(|(simple, _)| simple == name)
            || ancestors.iter().any(|node| has_type_parameter(node, name));
        let seen = self
            .holders
            .get(&class.span.start_offset())
            .is_none_or(|holder| ancestors.iter().any(|node| std::ptr::eq(*node, *holder)));
        (!taken && seen).then_some(class)
    }
}
