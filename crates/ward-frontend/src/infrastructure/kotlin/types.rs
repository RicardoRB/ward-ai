//! Types: references, nullable, parenthesized and function types, and type arguments.

use super::parser::{C, M, P};
use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;

// Types and their cached forms.
impl P {
    /// `type`. A type followed by `?` is a `nullableType`, the alternative ANTLR picks when both it
    /// and a shorter one are viable.
    pub(super) fn type_(&mut self) -> Option<J> {
        self.memo("type", Self::type_uncached)
    }

    fn type_uncached(&mut self) -> Option<J> {
        let limit = self.limit;
        let node = self.rule("type", |p, c| {
            p.with_modifiers(c, "typeModifierList", |p, c| {
                let alternatives: [fn(&mut Self) -> Option<J>; 5] = [
                    Self::definitely_non_nullable_type,
                    Self::function_type,
                    Self::nullable_type,
                    Self::parenthesized_type,
                    Self::type_reference,
                ];
                for alternative in alternatives {
                    p.limit = limit;
                    if let Some(node) = alternative(p) {
                        c.push(node);
                        return Some(());
                    }
                }
                None
            })
        });
        self.limit = None;
        node
    }

    /// `definitelyNonNullableType`: `T & Any`. `type` reads the modifiers of the left side.
    fn definitely_non_nullable_type(&mut self) -> Option<J> {
        self.rule("definitelyNonNullableType", |p, c| {
            let side = |p: &mut Self| p.first(&[Self::user_type, Self::parenthesized_type]);
            let left = side(p);
            p.sub(c, left)?;
            p.nls(c);
            p.need(c, T::Amp)?;
            p.nls(c);
            p.with_modifiers(c, "typeModifierList", |p, c| {
                let right = side(p);
                p.sub(c, right)
            })
        })
    }

    /// `receiverType`.
    pub(super) fn receiver_type(&mut self) -> Option<J> {
        let limit = self.limit;
        self.rule("receiverType", |p, c| {
            p.with_modifiers(c, "typeModifierList", |p, c| {
                let alternatives: [fn(&mut Self) -> Option<J>; 3] = [
                    Self::nullable_type,
                    Self::parenthesized_type,
                    Self::type_reference,
                ];
                for alternative in alternatives {
                    p.limit = limit;
                    if let Some(node) = alternative(p) {
                        c.push(node);
                        return Some(());
                    }
                }
                None
            })
        })
    }

    fn parenthesized_type(&mut self) -> Option<J> {
        self.memo("parenthesizedType", Self::parenthesized_type_uncached)
    }

    fn parenthesized_type_uncached(&mut self) -> Option<J> {
        self.rule("parenthesizedType", |p, c| {
            p.need(c, T::Lparen)?;
            p.then(c, Self::type_)?;
            p.need(c, T::Rparen)
        })
    }

    fn nullable_type(&mut self) -> Option<J> {
        self.memo("nullableType", Self::nullable_type_uncached)
    }

    fn nullable_type_uncached(&mut self) -> Option<J> {
        let limit = self.limit;
        let bare = self.bare_args;
        for leave_quest in [false, true] {
            self.limit = limit;
            self.bare_args = leave_quest;
            let node = self.rule("nullableType", |p, c| {
                let inner = p.first(&[Self::type_reference, Self::parenthesized_type]);
                p.bare_args = bare;
                p.sub(c, inner)?;
                p.nls(c);
                p.plus(c, |p, c| p.need(c, T::Quest))
            });
            self.bare_args = bare;
            if node.is_some() {
                return node;
            }
        }
        None
    }

    fn type_reference(&mut self) -> Option<J> {
        self.memo("typeReference", Self::type_reference_uncached)
    }

    fn type_reference_uncached(&mut self) -> Option<J> {
        self.rule("typeReference", |p, c| {
            if p.at(T::Lparen) {
                p.need(c, T::Lparen)?;
                p.then(c, Self::type_reference)?;
                return p.need(c, T::Rparen);
            }
            if p.eat(c, T::Dynamic) {
                return Some(());
            }
            p.then(c, Self::user_type)
        })
    }
}

// Function types, user types and arguments.
impl P {
    pub(super) fn function_type(&mut self) -> Option<J> {
        self.memo("functionType", Self::function_type_uncached)
    }

    fn function_type_uncached(&mut self) -> Option<J> {
        self.rule("functionType", |p, c| {
            p.opt(c, |p, c| p.then(c, Self::context_modifier));
            p.opt(c, Self::function_type_receiver);
            p.then(c, Self::function_type_parameters)?;
            p.nls(c);
            p.need(c, T::Arrow)?;
            p.nls(c);
            p.then(c, Self::type_)
        })
    }

    /// `functionTypeReceiver NL* DOT NL*`, with the first alternative that a dot follows.
    fn function_type_receiver(&mut self, c: &mut C) -> M {
        let alternatives: [fn(&mut Self) -> Option<J>; 3] = [
            Self::parenthesized_type,
            Self::nullable_type,
            Self::type_reference,
        ];
        for alternative in alternatives {
            let matched = self.opt(c, |p, c| {
                let inner = p.rule("functionTypeReceiver", |p, c| p.then(c, alternative));
                p.sub(c, inner)?;
                p.nls(c);
                p.need(c, T::Dot)?;
                p.nls(c);
                Some(())
            });
            if matched {
                return Some(());
            }
        }
        None
    }

    pub(super) fn user_type(&mut self) -> Option<J> {
        self.memo("userType", Self::user_type_uncached)
    }

    /// `userType`, with at most `limit` segments when a receiver sets one.
    fn user_type_uncached(&mut self) -> Option<J> {
        let limit = self.limit.take().unwrap_or(usize::MAX);
        self.rule("userType", |p, c| {
            p.then(c, Self::simple_user_type)?;
            let mut segments = 1;
            p.star(c, |p, c| {
                if segments >= limit {
                    return None;
                }
                p.nls(c);
                p.need(c, T::Dot)?;
                p.nls(c);
                p.then(c, Self::simple_user_type)?;
                segments += 1;
                Some(())
            });
            Some(())
        })
    }

    fn simple_user_type(&mut self) -> Option<J> {
        self.rule("simpleUserType", |p, c| {
            p.then(c, Self::simple_identifier)?;
            p.nl_opt(c, Self::type_arguments);
            Some(())
        })
    }

    /// `typeArguments`.
    pub(super) fn type_arguments(&mut self) -> Option<J> {
        let bare = self.bare_args;
        self.bare_args = false;
        let node = self.rule("typeArguments", |p, c| {
            p.need(c, T::Langle)?;
            p.nls(c);
            p.then(c, Self::type_projection)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.then(c, Self::type_projection)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)
            });
            p.nls(c);
            p.need(c, T::Rangle)?;
            if !bare {
                p.eat(c, T::Quest);
            }
            Some(())
        });
        self.bare_args = bare;
        node
    }

    fn type_projection(&mut self) -> Option<J> {
        self.rule("typeProjection", |p, c| {
            if p.eat(c, T::Mult) {
                return Some(());
            }
            p.opt(c, |p, c| {
                let modifiers = p.rule("typeProjectionModifierList", |p, c| {
                    p.plus(c, |p, c| {
                        let variance =
                            p.rule("varianceAnnotation", |p, c| p.one_of(c, &[T::In, T::Out]));
                        p.sub(c, variance)
                    })
                });
                p.sub(c, modifiers)?;
                p.then(c, Self::type_)
            })
            .then_some(())
            .or_else(|| p.then(c, Self::type_))
        })
    }

    /// `functionTypeParameters`.
    fn function_type_parameters(&mut self) -> Option<J> {
        self.rule("functionTypeParameters", |p, c| {
            p.need(c, T::Lparen)?;
            p.nls(c);
            p.opt(c, P::parameter_or_type);
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.parameter_or_type(c)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)
            });
            p.nls(c);
            p.need(c, T::Rparen)
        })
    }
}
