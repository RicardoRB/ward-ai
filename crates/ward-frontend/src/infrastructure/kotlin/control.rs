//! Control structures: `if`, `when`, `try`, loops and jumps.

use super::parser::{C, M, P};
use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;

/// The tokens after which the `;` of an `if` still leaves a parse: ANTLR takes it only then.
const AFTER_IF_SEMICOLON: &[T] = &[
    T::Nl,
    T::Semicolon,
    T::Rcurl,
    T::Rparen,
    T::Rsquare,
    T::Comma,
    T::Else,
    T::Eof,
];

// Conditionals.
impl P {
    pub(super) fn conditional_expression(&mut self) -> Option<J> {
        self.rule("conditionalExpression", |p, c| {
            let node = if p.at(T::If) {
                p.if_expression()
            } else {
                p.when_expression()
            };
            p.sub(c, node)
        })
    }

    fn if_expression(&mut self) -> Option<J> {
        self.rule("ifExpression", |p, c| {
            p.need(c, T::If)?;
            p.nls(c);
            p.parenthesized_condition(c)?;
            p.nls(c);
            p.opt(c, |p, c| p.then(c, Self::control_structure_body));
            if p.at(T::Semicolon) && AFTER_IF_SEMICOLON.contains(&p.la(1)) {
                p.eat(c, T::Semicolon);
            }
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Else)?;
                // `else ->` is the next `when` entry, not this `if`'s else branch.
                if p.before_arrow() {
                    return None;
                }
                p.nls(c);
                p.opt(c, |p, c| p.then(c, Self::control_structure_body));
                Some(())
            });
            Some(())
        })
    }

    /// `LPAREN expression RPAREN`.
    fn parenthesized_condition(&mut self, c: &mut C) -> M {
        self.need(c, T::Lparen)?;
        self.then(c, Self::expression)?;
        self.need(c, T::Rparen)
    }

    fn control_structure_body(&mut self) -> Option<J> {
        self.rule("controlStructureBody", |p, c| {
            let node = p.first(&[Self::block, Self::expression]);
            p.sub(c, node)
        })
    }
}

// when expressions.
impl P {
    fn when_expression(&mut self) -> Option<J> {
        self.rule("whenExpression", |p, c| {
            p.need(c, T::When)?;
            p.nls(c);
            p.opt(c, Self::parenthesized_condition);
            p.nls(c);
            p.need(c, T::Lcurl)?;
            p.nls(c);
            p.star(c, |p, c| {
                p.then(c, Self::when_entry)?;
                p.nls(c);
                Some(())
            });
            p.nls(c);
            p.need(c, T::Rcurl)
        })
    }

    fn when_entry(&mut self) -> Option<J> {
        self.rule("whenEntry", |p, c| {
            if p.eat(c, T::Else) {
                p.nls(c);
                p.opt(c, |p, c| {
                    p.then(c, Self::when_guard)?;
                    p.nls(c);
                    Some(())
                });
                p.need(c, T::Arrow)?;
                p.nls(c);
                p.then(c, Self::control_structure_body)?;
                if p.at(T::Semicolon) {
                    p.then(c, Self::semi)?;
                }
                return Some(());
            }
            p.then(c, Self::when_condition)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.then(c, Self::when_condition)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)
            });
            p.nl_opt(c, Self::when_guard);
            p.nls(c);
            p.need(c, T::Arrow)?;
            p.nls(c);
            p.then(c, Self::control_structure_body)?;
            p.opt(c, |p, c| p.then(c, Self::semi));
            Some(())
        })
    }

    fn when_condition(&mut self) -> Option<J> {
        self.rule("whenCondition", |p, c| {
            let node = p.first(&[Self::expression, Self::range_test, Self::type_test]);
            p.sub(c, node)
        })
    }

    fn when_guard(&mut self) -> Option<J> {
        self.rule("whenGuard", |p, c| {
            p.need(c, T::If)?;
            p.nls(c);
            p.then(c, Self::expression)
        })
    }

    fn range_test(&mut self) -> Option<J> {
        self.rule("rangeTest", |p, c| {
            let operator = p.rule("inOperator", |p, c| p.one_of(c, &[T::In, T::NotIn]));
            p.sub(c, operator)?;
            p.nls(c);
            p.then(c, Self::expression)
        })
    }

    fn type_test(&mut self) -> Option<J> {
        self.rule("typeTest", |p, c| {
            let operator = p.rule("isOperator", |p, c| p.one_of(c, &[T::Is, T::NotIs]));
            p.sub(c, operator)?;
            p.nls(c);
            p.then(c, Self::type_)
        })
    }
}

// try, loops and jumps.
impl P {
    pub(super) fn try_expression(&mut self) -> Option<J> {
        self.rule("tryExpression", |p, c| {
            p.need(c, T::Try)?;
            p.nls(c);
            p.then(c, Self::block)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.then(c, Self::catch_block)
            });
            p.nl_opt(c, Self::finally_block);
            Some(())
        })
    }

    fn catch_block(&mut self) -> Option<J> {
        self.rule("catchBlock", |p, c| {
            p.need(c, T::Catch)?;
            p.nls(c);
            p.need(c, T::Lparen)?;
            p.star(c, |p, c| p.then(c, Self::annotations));
            p.then(c, Self::simple_identifier)?;
            p.need(c, T::Colon)?;
            p.then(c, Self::user_type)?;
            p.need(c, T::Rparen)?;
            p.nls(c);
            p.then(c, Self::block)
        })
    }

    fn finally_block(&mut self) -> Option<J> {
        self.rule("finallyBlock", |p, c| {
            p.need(c, T::Finally)?;
            p.nls(c);
            p.then(c, Self::block)
        })
    }

    pub(super) fn loop_expression(&mut self) -> Option<J> {
        self.rule("loopExpression", |p, c| {
            let node = match p.la(0) {
                T::For => p.for_expression(),
                T::While => p.while_expression(),
                _ => p.do_while_expression(),
            };
            p.sub(c, node)
        })
    }

    fn for_expression(&mut self) -> Option<J> {
        self.rule("forExpression", |p, c| {
            p.need(c, T::For)?;
            p.nls(c);
            p.need(c, T::Lparen)?;
            p.star(c, |p, c| p.then(c, Self::annotations));
            let variable = p.first(&[Self::variable_declaration, Self::multi_variable_declaration]);
            p.sub(c, variable)?;
            p.need(c, T::In)?;
            p.then(c, Self::expression)?;
            p.need(c, T::Rparen)?;
            p.nl_opt(c, Self::control_structure_body);
            Some(())
        })
    }

    fn while_expression(&mut self) -> Option<J> {
        self.rule("whileExpression", |p, c| {
            p.need(c, T::While)?;
            p.nls(c);
            p.parenthesized_condition(c)?;
            p.nl_opt(c, Self::control_structure_body);
            Some(())
        })
    }

    fn do_while_expression(&mut self) -> Option<J> {
        self.rule("doWhileExpression", |p, c| {
            p.need(c, T::Do)?;
            p.nls(c);
            p.opt(c, |p, c| p.then(c, Self::control_structure_body));
            p.nls(c);
            p.need(c, T::While)?;
            p.nls(c);
            p.parenthesized_condition(c)
        })
    }

    pub(super) fn jump_expression(&mut self) -> Option<J> {
        self.rule("jumpExpression", |p, c| match p.la(0) {
            T::Throw => {
                p.need(c, T::Throw)?;
                p.nls(c);
                p.then(c, Self::expression)
            }
            T::Return | T::ReturnAt => {
                p.one_of(c, &[T::Return, T::ReturnAt])?;
                p.opt(c, |p, c| p.then(c, Self::expression));
                Some(())
            }
            _ => p.one_of(c, &[T::Continue, T::ContinueAt, T::Break, T::BreakAt]),
        })
    }
}
