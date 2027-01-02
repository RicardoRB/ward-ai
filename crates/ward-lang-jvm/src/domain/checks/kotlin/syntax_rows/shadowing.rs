//! A declaration of the file for a call that something the file does not read might take instead:
//! an unread supertype or implicit receiver. It stands unless the facts show such a function.
use super::callee::{Args, Signature};
use super::fact_members::takes;
use super::scopes::{CLASS_LIKE, Extension, Given, extension_receiver, lambda_receiver};
use super::visibility::{Callee, File, Lookup};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::visits;

impl<'a> File<'a> {
    /// The declarations of the file that accept `args`, for a call that a supertype or an implicit
    /// receiver the file does not read only might take: they stand unless the facts show another
    /// function of that name that could take the call.
    pub(super) fn unshadowed(&self, name: &str, args: &Args, ancestors: &[&'a SyntaxNode]) -> Option<Vec<Signature>> {
        let call = Lookup::new(name, args);
        let declared = ancestors.iter().enumerate().rev().find_map(|(at, node)| {
            self.level(node, &ancestors[..at], &call).filter(|found| !matches!(found, Callee::Hidden))
        });
        let Some(Callee::Declared(found)) = declared else { return None };
        (!self.shown_elsewhere(&call, ancestors)).then_some(found)
    }

    /// Whether the facts show a function that takes the call among those an enclosing class
    /// inherits or those of the receiver of an enclosing extension or lambda.
    fn shown_elsewhere(&self, call: &Lookup<'_>, ancestors: &[&'a SyntaxNode]) -> bool {
        ancestors.iter().enumerate().any(|(at, node)| match node.kind.as_str() {
            "functionDeclaration" | "propertyDeclaration" => match extension_receiver(node) {
                Extension::Of(receiver) => self.receiver_shows(receiver, call),
                Extension::Not | Extension::Unread => false,
            },
            "functionLiteral" => match lambda_receiver(node, &ancestors[..at]) {
                Some(Given::Expression(expression)) => self.members_take(&expression.span, call),
                Some(Given::Unknown) | None => false,
            },
            kind if CLASS_LIKE.contains(&kind) => self.types.members_of(&node.span).is_some_and(|members| {
                members.inherited_methods.iter().any(|method| method.name == call.name && takes(method, call.args))
            }),
            _ => false,
        })
    }

    fn receiver_shows(&self, receiver: &SyntaxNode, call: &Lookup<'_>) -> bool {
        let user = visits(receiver, &|kind| kind == "userType");
        user.first().is_some_and(|visit| self.members_take(&visit.node.span, call))
    }

    fn members_take(&self, span: &Span, call: &Lookup<'_>) -> bool {
        self.types.members_of(span).is_some_and(|members| {
            let mut methods = members.methods.iter().chain(members.inherited_methods.iter());
            methods.any(|method| method.name == call.name && takes(method, call.args))
        })
    }
}
