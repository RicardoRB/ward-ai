//! Reports a rejection callback whose reason has no written type: the single untyped parameter of
//! the callback of `catch`, or of the second callback of `then`. It applies only when the receiver
//! is a promise, by the type facts or else by what the file writes; a schema builder or a class with
//! a `catch` of its own, and a receiver of unknown type, are not reported.

use crate::domain::checks::TYPED_NODES;
use crate::domain::checks::scoped::support::sort_by_start;
use crate::domain::checks::written::Written;
use crate::domain::checks::written::types::{members, text_of};
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, Shape, UnitViews, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const EXPRESSION: &str = "singleExpression";

/// A function or arrow with one parameter that writes no type.
macro_rules! untyped_callback {
    () => {
        "(| (anonymousFunction 'function' '(' (formalParameterList (formalParameterArg (assignable _))) ')' ..) \
         (anonymousFunction (arrowFunctionParameters '(' (formalParameterList (formalParameterArg (assignable _))) ')') ..) \
         (anonymousFunction (arrowFunctionDeclaration (arrowFunctionParameters '(' (formalParameterList (formalParameterArg (assignable _))) ')') ..)) \
         (anonymousFunction (arrowFunctionParameters _) ..) \
         (anonymousFunction (arrowFunctionDeclaration (arrowFunctionParameters _) ..)))"
    };
}

/// `receiver.catch(callback)`.
const CATCH: &str = concat!(
    "(singleExpression (singleExpression _ '.'|'?.' (| #catch 'catch')) (arguments '(' (argument ",
    untyped_callback!(),
    ") ')'))"
);
/// `receiver.then(first, callback)`, as TypeScript and JavaScript wrap the arguments.
const THEN: [&str; 2] = [
    concat!(
        "(singleExpression (singleExpression _ '.'|'?.' #then) (arguments '(' (argument _) ',' (argument ",
        untyped_callback!(),
        ") ')'))"
    ),
    concat!(
        "(singleExpression (singleExpression _ '.'|'?.' #then) (arguments '(' (argumentList (argument _) ',' (argument ",
        untyped_callback!(),
        ")) ')'))"
    ),
];

/// The check with the message of each finding.
#[derive(Debug, Clone)]
pub struct UnknownCatchVariableCheck {
    message: String,
    catch: Shape,
    then: [Shape; 2],
}

/// What the check reads a unit with. What the file writes is read only for a matching callback.
struct Reader<'u> {
    root: &'u SyntaxNode,
    view: Option<&'u ScopeView>,
    types: &'u UnitTypeFacts,
    written: OnceCell<Written<'u>>,
}

impl UnknownCatchVariableCheck {
    /// The check.
    ///
    /// # Errors
    /// When a shape of the check does not parse.
    pub fn new(message: String) -> Result<Self, String> {
        let [first, second] = THEN;
        Ok(Self { message, catch: Shape::parse(CATCH)?, then: [Shape::parse(first)?, Shape::parse(second)?] })
    }

    fn untyped_reasons(&self, root: &SyntaxNode, views: &UnitViews, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let reader = Reader { root, view: views.scopes.as_ref(), types, written: OnceCell::new() };
        let mut found: Vec<RuleMatch> = visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let node = visit.node;
                let then = self.then.iter().any(|shape| shape.matches(node));
                (then || self.catch.matches(node))
                    && receiver(node).is_some_and(|receiver| reader.is_promise(receiver, &visit.ancestors, then))
            })
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect();
        sort_by_start(&mut found);
        found
    }
}

impl RuleCheck for UnknownCatchVariableCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&TYPED_NODES, &[FactKind::Type])
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        self.untyped_reasons(root, views, &UnitTypeFacts::default())
    }

    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.untyped_reasons(root, views, types)
    }
}

impl<'u> Reader<'u> {
    fn written(&self) -> &Written<'u> {
        self.written.get_or_init(|| Written::new(self.root, self.view))
    }

    /// Whether the receiver is a promise, `null` and `undefined` aside. `then` also takes a
    /// `PromiseLike`. A class or an import of the file named `Promise` is not the standard one.
    fn is_promise(&self, receiver: &SyntaxNode, ancestors: &[&SyntaxNode], then: bool) -> bool {
        let fact = self.types.type_of(&receiver.span).filter(|ty| !matches!(ty.name.as_str(), "any" | "unknown"));
        let ty = match fact {
            Some(ty) => text_of(ty),
            None => match self.written().type_of(receiver, ancestors) {
                Some(ty) => ty,
                None => return false,
            },
        };
        let standard = |member: &str| {
            let name = member.split('<').next().unwrap_or(member);
            (name == "Promise" || (then && name == "PromiseLike")) && !self.written().declares_name(name)
        };
        let mut promised = members(&ty).into_iter().filter(|member| !matches!(*member, "null" | "undefined")).peekable();
        promised.peek().is_some() && promised.all(standard)
    }
}

/// The receiver of `receiver.member(...)`.
fn receiver(call: &SyntaxNode) -> Option<&SyntaxNode> {
    call.children.first()?.children.first()
}
