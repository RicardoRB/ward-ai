//! The expression levels of `KotlinParser.g4`, from `expression` down to `postfixUnaryExpression`,
//! and call suffixes.

use super::modifiers::is_simple;
use super::parser::{C, M, P};
use super::token::T;
use crate::infrastructure::java::node::J;

/// One operator of a level and the newlines around it.
type Operator = fn(&mut P, &mut C) -> M;

const ASSIGNMENTS: &[T] = &[
    T::Assignment,
    T::AddAssignment,
    T::SubAssignment,
    T::MultAssignment,
    T::DivAssignment,
    T::ModAssignment,
];

// Expression levels and comparisons.
impl P {
    /// `operand (operator operand)*`, or `?` instead of `*` when `once`.
    fn level(
        &mut self,
        kind: &'static str,
        operand: fn(&mut Self) -> Option<J>,
        operator: Operator,
        once: bool,
    ) -> Option<J> {
        self.rule(kind, |p, c| {
            p.then(c, operand)?;
            let step = |p: &mut Self, c: &mut C| {
                operator(p, c)?;
                p.then(c, operand)
            };
            if once {
                p.opt(c, step);
            } else {
                p.star(c, step);
            }
            Some(())
        })
    }

    /// An operator rule over `tokens`, then `NL*`.
    fn operator_rule(&mut self, c: &mut C, kind: &'static str, tokens: &[T]) -> M {
        let node = self.rule(kind, |p, c| p.one_of(c, tokens));
        self.sub(c, node)?;
        self.nls(c);
        Some(())
    }

    /// `NL* token NL*`.
    fn spaced(&mut self, c: &mut C, t: T) -> M {
        self.nls(c);
        self.need(c, t)?;
        self.nls(c);
        Some(())
    }

    /// `expression`.
    pub(super) fn expression(&mut self) -> Option<J> {
        self.level(
            "expression",
            Self::disjunction,
            |p, c| p.operator_rule(c, "assignmentOperator", ASSIGNMENTS),
            false,
        )
    }

    fn disjunction(&mut self) -> Option<J> {
        self.level(
            "disjunction",
            Self::conjunction,
            |p, c| p.spaced(c, T::Disj),
            false,
        )
    }

    fn conjunction(&mut self) -> Option<J> {
        self.level(
            "conjunction",
            Self::equality_comparison,
            |p, c| p.spaced(c, T::Conj),
            false,
        )
    }

    fn equality_comparison(&mut self) -> Option<J> {
        self.level(
            "equalityComparison",
            Self::comparison,
            |p, c| {
                p.operator_rule(
                    c,
                    "equalityOperation",
                    &[T::ExclEq, T::ExclEqeq, T::Eqeq, T::Eqeqeq],
                )
            },
            false,
        )
    }

    fn comparison(&mut self) -> Option<J> {
        self.level(
            "comparison",
            Self::named_infix,
            |p, c| {
                p.operator_rule(
                    c,
                    "comparisonOperator",
                    &[T::Langle, T::Rangle, T::Le, T::Ge],
                )
            },
            true,
        )
    }

    fn named_infix(&mut self) -> Option<J> {
        self.rule("namedInfix", |p, c| {
            p.then(c, Self::elvis_expression)?;
            if p.opt(c, |p, c| {
                p.plus(c, |p, c| {
                    p.operator_rule(c, "inOperator", &[T::In, T::NotIn])?;
                    p.then(c, Self::elvis_expression)
                })
            }) {
                return Some(());
            }
            p.opt(c, |p, c| {
                p.operator_rule(c, "isOperator", &[T::Is, T::NotIs])?;
                p.then(c, Self::type_)
            });
            Some(())
        })
    }
}

// Binary operators.
impl P {
    fn elvis_expression(&mut self) -> Option<J> {
        self.level(
            "elvisExpression",
            Self::infix_function_call,
            |p, c| p.spaced(c, T::Elvis),
            false,
        )
    }

    fn infix_function_call(&mut self) -> Option<J> {
        self.level(
            "infixFunctionCall",
            Self::range_expression,
            |p, c| {
                if !is_simple(p.la(0)) {
                    return None;
                }
                p.then(c, Self::simple_identifier)?;
                p.nls(c);
                Some(())
            },
            false,
        )
    }

    fn range_expression(&mut self) -> Option<J> {
        self.level(
            "rangeExpression",
            Self::additive_expression,
            |p, c| {
                p.one_of(c, &[T::Range, T::RangeUntil])?;
                p.nls(c);
                Some(())
            },
            false,
        )
    }

    fn additive_expression(&mut self) -> Option<J> {
        self.level(
            "additiveExpression",
            Self::multiplicative_expression,
            |p, c| p.operator_rule(c, "additiveOperator", &[T::Add, T::Sub]),
            false,
        )
    }

    fn multiplicative_expression(&mut self) -> Option<J> {
        self.level(
            "multiplicativeExpression",
            Self::type_rhs,
            |p, c| p.operator_rule(c, "multiplicativeOperation", &[T::Mult, T::Div, T::Mod]),
            false,
        )
    }

    fn type_rhs(&mut self) -> Option<J> {
        self.rule("typeRHS", |p, c| {
            p.then(c, Self::prefix_unary_expression)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.operator_rule(c, "typeOperation", &[T::As, T::AsSafe, T::Colon])?;
                p.then(c, Self::type_)
            });
            Some(())
        })
    }
}

// Unary operators, calls and arguments.
impl P {
    fn prefix_unary_expression(&mut self) -> Option<J> {
        self.rule("prefixUnaryExpression", |p, c| {
            p.star(c, |p, c| {
                let operation = p.rule("prefixUnaryOperation", |p, c| {
                    if p.one_of(c, &[T::Incr, T::Decr, T::Add, T::Sub, T::Excl])
                        .is_some()
                    {
                        return Some(());
                    }
                    let node = p.annotations().or_else(|| p.label_definition());
                    p.sub(c, node)
                });
                p.sub(c, operation)
            });
            p.then(c, Self::postfix_unary_expression)
        })
    }

    /// `postfixUnaryExpression`.
    pub(super) fn postfix_unary_expression(&mut self) -> Option<J> {
        self.rule("postfixUnaryExpression", |p, c| {
            let reference = p.opt(c, |p, c| {
                p.then(c, Self::callable_reference)?;
                p.star(c, |p, c| {
                    p.nls(c);
                    p.one_of(c, &[T::Coloncolon, T::QColoncolon])?;
                    p.nls(c);
                    p.identifier_or_class(c)
                });
                Some(())
            });
            if !reference {
                p.then(c, Self::atomic_expression)?;
            }
            p.star(c, |p, c| p.then(c, Self::postfix_unary_operation));
            Some(())
        })
    }

    /// `identifier | CLASS`.
    pub(super) fn identifier_or_class(&mut self, c: &mut C) -> M {
        if self.eat(c, T::Class) {
            return Some(());
        }
        self.then(c, Self::identifier)
    }

    fn postfix_unary_operation(&mut self) -> Option<J> {
        self.rule("postfixUnaryOperation", |p, c| match p.la(0) {
            T::Incr | T::Decr => p.one_of(c, &[T::Incr, T::Decr]),
            T::Excl => {
                p.need(c, T::Excl)?;
                p.need(c, T::Excl)
            }
            T::Lsquare => p.then(c, Self::array_access),
            T::Coloncolon | T::QColoncolon => {
                p.one_of(c, &[T::Coloncolon, T::QColoncolon])?;
                p.nls(c);
                p.identifier_or_class(c)
            }
            _ => {
                if p.opt(c, |p, c| p.then(c, Self::call_suffix)) {
                    return Some(());
                }
                p.nls(c);
                let access = p.rule("memberAccessOperator", |p, c| {
                    if p.eat(c, T::Quest) {
                        return p.need(c, T::Dot);
                    }
                    p.need(c, T::Dot)
                });
                p.sub(c, access)?;
                p.then(c, Self::postfix_unary_expression)
            }
        })
    }

    fn call_suffix(&mut self) -> Option<J> {
        self.rule("callSuffix", |p, c| {
            if p.at(T::Langle) {
                p.then(c, Self::type_arguments)?;
                p.opt(c, |p, c| p.then(c, Self::value_arguments));
                p.star(c, |p, c| p.then(c, Self::annotated_lambda));
                return Some(());
            }
            if p.at(T::Lparen) {
                p.then(c, Self::value_arguments)?;
                p.star(c, |p, c| p.then(c, Self::annotated_lambda));
                return Some(());
            }
            p.plus(c, |p, c| p.then(c, Self::annotated_lambda))
        })
    }

    /// Whether an `annotatedLambda` starts here.
    pub(super) fn lambda_follows(&mut self) -> bool {
        let save = self.pos;
        let found = self.annotated_lambda().is_some();
        self.pos = save;
        found
    }

    fn annotated_lambda(&mut self) -> Option<J> {
        self.rule("annotatedLambda", |p, c| {
            p.star(c, |p, c| p.then(c, Self::unescaped_annotation));
            p.eat(c, T::LabelDefinition);
            p.nls(c);
            p.then(c, Self::function_literal)
        })
    }

    fn array_access(&mut self) -> Option<J> {
        self.rule("arrayAccess", |p, c| {
            p.need(c, T::Lsquare)?;
            p.opt(c, |p, c| {
                p.then(c, Self::expression)?;
                p.star(c, |p, c| {
                    p.need(c, T::Comma)?;
                    p.then(c, Self::expression)
                });
                Some(())
            });
            p.need(c, T::Rsquare)
        })
    }

    /// `valueArguments`.
    pub(super) fn value_arguments(&mut self) -> Option<J> {
        self.rule("valueArguments", |p, c| {
            p.need(c, T::Lparen)?;
            p.opt(c, |p, c| {
                p.then(c, Self::value_argument)?;
                p.star(c, |p, c| {
                    p.need(c, T::Comma)?;
                    p.then(c, Self::value_argument)
                });
                p.opt(c, |p, c| {
                    p.nls(c);
                    p.need(c, T::Comma)
                });
                Some(())
            });
            p.need(c, T::Rparen)
        })
    }

    fn value_argument(&mut self) -> Option<J> {
        self.rule("valueArgument", |p, c| {
            p.opt(c, |p, c| {
                p.then(c, Self::simple_identifier)?;
                p.nls(c);
                p.need(c, T::Assignment)?;
                p.nls(c);
                Some(())
            });
            p.eat(c, T::Mult);
            p.nls(c);
            p.then(c, Self::expression)
        })
    }
}
