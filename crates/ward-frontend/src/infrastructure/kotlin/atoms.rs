//! Atomic expressions: literals, strings, lambdas, object and collection literals, `this`,
//! `super` and callable references; and blocks with their statements.

use super::parser::{C, M, P};
use super::token::T;
use crate::infrastructure::java::node::J;

const LITERALS: &[T] = &[
    T::BooleanLiteral,
    T::IntegerLiteral,
    T::HexLiteral,
    T::BinLiteral,
    T::CharacterLiteral,
    T::RealLiteral,
    T::NullLiteral,
    T::LongLiteral,
    T::UnsignedLiteral,
];

// Literals and parenthesized expressions.
impl P {
    /// `atomicExpression`.
    pub(super) fn atomic_expression(&mut self) -> Option<J> {
        self.rule("atomicExpression", |p, c| {
            let node = match p.la(0) {
                T::Lparen => p.parenthesized_expression(),
                T::QuoteOpen | T::TripleQuoteOpen => p.literal_constant(),
                t if LITERALS.contains(&t) => p.literal_constant(),
                T::Lcurl | T::LabelReference | T::At => p.function_literal(),
                T::Fun => p.anonymous_function(),
                T::This => p.this_expression(),
                T::Super => p.super_expression(),
                T::If | T::When => p.conditional_expression(),
                T::Try => p.try_expression(),
                T::Object => p.object_literal(),
                T::Throw
                | T::Return
                | T::ReturnAt
                | T::Continue
                | T::ContinueAt
                | T::Break
                | T::BreakAt => p.jump_expression(),
                T::For | T::While | T::Do => p.loop_expression(),
                T::Lsquare => p.collection_literal(),
                T::Val => {
                    p.need(c, T::Val)?;
                    return p.then(c, Self::identifier);
                }
                _ => p.simple_identifier(),
            };
            p.sub(c, node)
        })
    }

    fn parenthesized_expression(&mut self) -> Option<J> {
        self.rule("parenthesizedExpression", |p, c| {
            p.need(c, T::Lparen)?;
            p.then(c, Self::expression)?;
            p.need(c, T::Rparen)
        })
    }

    fn literal_constant(&mut self) -> Option<J> {
        self.rule("literalConstant", |p, c| {
            if p.one_of(c, LITERALS).is_some() {
                return Some(());
            }
            let string = p.rule("stringLiteral", |p, c| {
                let node = p.first(&[Self::line_string_literal, Self::multi_line_string_literal]);
                p.sub(c, node)
            });
            p.sub(c, string)
        })
    }

    fn line_string_literal(&mut self) -> Option<J> {
        self.rule("lineStringLiteral", |p, c| {
            p.need(c, T::QuoteOpen)?;
            p.star(c, |p, c| {
                if p.at(T::LineStrExprStart) {
                    let node = p.rule("lineStringExpression", |p, c| {
                        p.need(c, T::LineStrExprStart)?;
                        p.template_body(c)
                    });
                    return p.sub(c, node);
                }
                let node = p.rule("lineStringContent", |p, c| {
                    p.one_of(c, &[T::LineStrText, T::LineStrEscapedChar, T::LineStrRef])
                });
                p.sub(c, node)
            });
            p.need(c, T::QuoteClose)
        })
    }

    /// `NL* expression NL* RCURL` of a string template.
    fn template_body(&mut self, c: &mut C) -> M {
        self.nls(c);
        self.then(c, Self::expression)?;
        self.nls(c);
        self.need(c, T::Rcurl)
    }

    fn multi_line_string_literal(&mut self) -> Option<J> {
        self.rule("multiLineStringLiteral", |p, c| {
            p.need(c, T::TripleQuoteOpen)?;
            p.star(c, |p, c| match p.la(0) {
                T::MultiLineStrExprStart => {
                    let node = p.rule("multiLineStringExpression", |p, c| {
                        p.need(c, T::MultiLineStrExprStart)?;
                        p.template_body(c)
                    });
                    p.sub(c, node)
                }
                T::QuoteOpen => p.then(c, Self::line_string_literal),
                T::MultiLineStringQuote => p.need(c, T::MultiLineStringQuote),
                _ => {
                    let node = p.rule("multiLineStringContent", |p, c| {
                        p.one_of(
                            c,
                            &[
                                T::MultiLineStrText,
                                T::MultiLineStrEscapedChar,
                                T::MultiLineStrRef,
                            ],
                        )
                    });
                    p.sub(c, node)
                }
            });
            p.need(c, T::TripleQuoteClose)
        })
    }
}

// Lambdas, objects and references.
impl P {
    /// `functionLiteral`: the alternative with parameters when an arrow follows them.
    pub(super) fn function_literal(&mut self) -> Option<J> {
        self.rule("functionLiteral", |p, c| {
            p.star(c, |p, c| p.then(c, Self::annotations));
            p.need(c, T::Lcurl)?;
            p.nls(c);
            p.opt(c, |p, c| {
                p.then(c, Self::lambda_parameters)?;
                p.nls(c);
                p.need(c, T::Arrow)?;
                p.nls(c);
                Some(())
            });
            p.then(c, Self::statements)?;
            p.nls(c);
            p.need(c, T::Rcurl)
        })
    }

    fn lambda_parameters(&mut self) -> Option<J> {
        self.rule("lambdaParameters", |p, c| {
            p.opt(c, |p, c| p.then(c, Self::lambda_parameter));
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.then(c, Self::lambda_parameter)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)
            });
            Some(())
        })
    }

    fn lambda_parameter(&mut self) -> Option<J> {
        self.rule("lambdaParameter", |p, c| {
            if p.at(T::Lparen) {
                p.then(c, Self::multi_variable_declaration)?;
                p.opt(c, |p, c| {
                    p.nls(c);
                    p.need(c, T::Colon)?;
                    p.nls(c);
                    p.then(c, Self::type_)
                });
                return Some(());
            }
            p.then(c, Self::variable_declaration)
        })
    }

    fn object_literal(&mut self) -> Option<J> {
        self.rule("objectLiteral", |p, c| {
            p.need(c, T::Object)?;
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Colon)?;
                p.nls(c);
                let outer = p.in_expression;
                p.in_expression = true;
                let supertypes = p.delegation_specifiers();
                p.in_expression = outer;
                p.sub(c, supertypes)
            });
            p.nl_opt(c, Self::class_body);
            Some(())
        })
    }

    fn collection_literal(&mut self) -> Option<J> {
        self.rule("collectionLiteral", |p, c| {
            p.need(c, T::Lsquare)?;
            p.opt(c, |p, c| {
                p.then(c, Self::expression)?;
                p.star(c, |p, c| {
                    p.need(c, T::Comma)?;
                    p.then(c, Self::expression)
                });
                p.eat(c, T::Comma);
                Some(())
            });
            p.need(c, T::Rsquare)
        })
    }

    fn this_expression(&mut self) -> Option<J> {
        self.rule("thisExpression", |p, c| {
            p.need(c, T::This)?;
            p.eat(c, T::LabelReference);
            Some(())
        })
    }

    fn super_expression(&mut self) -> Option<J> {
        self.rule("superExpression", |p, c| {
            p.need(c, T::Super)?;
            p.opt(c, |p, c| {
                p.need(c, T::Langle)?;
                p.nls(c);
                p.then(c, Self::type_)?;
                p.nls(c);
                p.need(c, T::Rangle)
            });
            p.eat(c, T::LabelReference);
            Some(())
        })
    }

    /// `callableReference`.
    pub(super) fn callable_reference(&mut self) -> Option<J> {
        self.rule("callableReference", |p, c| {
            if p.at(T::This) && p.after_this_is_reference() {
                p.need(c, T::This)?;
                p.nls(c);
                p.need(c, T::Coloncolon)?;
                p.nls(c);
                return p.identifier_or_class(c);
            }
            p.opt(c, |p, c| {
                p.then(c, Self::user_type)?;
                p.star(c, |p, c| {
                    p.need(c, T::Quest)?;
                    p.nls(c);
                    Some(())
                });
                Some(())
            });
            p.nls(c);
            p.one_of(c, &[T::Coloncolon, T::QColoncolon])?;
            p.nls(c);
            p.identifier_or_class(c)
        })
    }

    fn after_this_is_reference(&self) -> bool {
        let mut k = 1;
        while self.la(k) == T::Nl {
            k += 1;
        }
        self.la(k) == T::Coloncolon
    }
}

// Blocks and statements.
impl P {
    /// `block`.
    pub(super) fn block(&mut self) -> Option<J> {
        self.rule("block", |p, c| {
            p.need(c, T::Lcurl)?;
            p.then(c, Self::statements)?;
            p.need(c, T::Rcurl)
        })
    }

    /// `statements`.
    pub(super) fn statements(&mut self) -> Option<J> {
        self.rule("statements", |p, c| {
            p.star(c, |p, c| p.anysemi(c));
            p.opt(c, |p, c| {
                p.then(c, Self::statement)?;
                p.star(c, |p, c| {
                    p.plus(c, |p, c| p.anysemi(c))?;
                    p.opt(c, |p, c| p.then(c, Self::statement));
                    Some(())
                });
                Some(())
            });
            Some(())
        })
    }

    fn statement(&mut self) -> Option<J> {
        self.rule("statement", |p, c| {
            let node = p.first(&[Self::declaration, Self::block_level_expression]);
            p.sub(c, node)
        })
    }

    fn declaration(&mut self) -> Option<J> {
        self.rule("declaration", |p, c| {
            p.star(c, |p, c| p.then(c, Self::label_definition));
            let node = p.first(&[
                Self::class_declaration,
                Self::function_declaration,
                Self::property_declaration,
                Self::type_alias,
            ]);
            p.sub(c, node)
        })
    }

    fn block_level_expression(&mut self) -> Option<J> {
        self.rule("blockLevelExpression", |p, c| {
            p.star(c, |p, c| p.then(c, Self::annotations));
            p.nls(c);
            p.then(c, Self::expression)
        })
    }
}
