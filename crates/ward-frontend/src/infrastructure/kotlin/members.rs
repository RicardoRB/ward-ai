//! Functions, properties, accessors and parameters.

use super::parser::{C, M, P};
use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;

/// The most segments a receiver type is tried with before the parse gives up on a receiver.
const RECEIVER_SEGMENTS: [usize; 6] = [6, 5, 4, 3, 2, 1];

/// What may follow an accessor that has no parameters or body.
const ACCESSOR_END: &[T] = &[T::Nl, T::Semicolon, T::Rcurl, T::Eof];

// Functions and their parameters.
impl P {
    /// `(NL* receiver NL* DOT)? rest`: the receiver is read with fewer and fewer type segments
    /// until the rest parses, since `fun a.b.c()` keeps the longest receiver that still leaves a
    /// name.
    pub(super) fn with_receiver(
        &mut self,
        c: &mut C,
        receiver: fn(&mut Self) -> Option<J>,
        mut rest: impl FnMut(&mut Self, &mut C) -> M,
    ) -> M {
        let limits = std::iter::once(None).chain(RECEIVER_SEGMENTS.iter().map(|&n| Some(n)));
        for limit in limits {
            let save = (self.pos, c.len());
            self.nls(c);
            self.limit = limit;
            let node = receiver(self);
            self.limit = None;
            if let Some(node) = node {
                c.push(node);
                self.nls(c);
                if self.eat(c, T::Dot) && rest(self, c).is_some() {
                    return Some(());
                }
            }
            self.pos = save.0;
            c.truncate(save.1);
        }
        rest(self, c)
    }

    /// `functionDeclaration`.
    pub(super) fn function_declaration(&mut self) -> Option<J> {
        self.rule("functionDeclaration", |p, c| {
            p.with_modifiers(c, "functionModifierList", |p, c| {
                p.need(c, T::Fun)?;
                p.with_receiver(c, Self::type_, |p, c| {
                    p.nl_opt(c, Self::type_parameters);
                    p.with_receiver(c, Self::receiver_type, |p, c| {
                        p.nl_opt(c, Self::identifier);
                        p.nls(c);
                        p.then(c, Self::function_value_parameters)?;
                        p.function_tail(c);
                        Some(())
                    })
                })
            })
        })
    }

    /// `(NL* COLON NL* type)? (NL* typeConstraints)? (NL* functionBody)?`.
    fn function_tail(&mut self, c: &mut C) {
        self.opt(c, |p, c| {
            p.nls(c);
            p.need(c, T::Colon)?;
            p.nls(c);
            p.then(c, Self::type_)
        });
        self.nl_opt(c, Self::type_constraints);
        self.nl_opt(c, Self::function_body);
    }

    /// `anonymousFunction`.
    pub(super) fn anonymous_function(&mut self) -> Option<J> {
        self.rule("anonymousFunction", |p, c| {
            p.need(c, T::Fun)?;
            p.with_receiver(c, Self::receiver_type, |p, c| {
                p.nls(c);
                p.then(c, Self::function_value_parameters)?;
                p.function_tail(c);
                Some(())
            })
        })
    }

    /// `functionValueParameters`.
    pub(super) fn function_value_parameters(&mut self) -> Option<J> {
        self.rule("functionValueParameters", |p, c| {
            p.need(c, T::Lparen)?;
            p.opt(c, |p, c| {
                p.then(c, Self::function_value_parameter)?;
                p.star(c, |p, c| {
                    p.need(c, T::Comma)?;
                    p.then(c, Self::function_value_parameter)
                });
                p.eat(c, T::Comma);
                Some(())
            });
            p.need(c, T::Rparen)
        })
    }

    fn function_value_parameter(&mut self) -> Option<J> {
        self.rule("functionValueParameter", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.then(c, Self::parameter)?;
                p.opt(c, |p, c| {
                    p.need(c, T::Assignment)?;
                    p.then(c, Self::expression)
                });
                Some(())
            })
        })
    }

    /// `parameter`.
    pub(super) fn parameter(&mut self) -> Option<J> {
        self.rule("parameter", |p, c| {
            p.then(c, Self::simple_identifier)?;
            p.need(c, T::Colon)?;
            p.then(c, Self::type_)
        })
    }

    /// `functionBody`.
    pub(super) fn function_body(&mut self) -> Option<J> {
        self.rule("functionBody", |p, c| {
            if p.at(T::Lcurl) {
                return p.then(c, Self::block);
            }
            p.need(c, T::Assignment)?;
            p.nls(c);
            p.then(c, Self::expression)
        })
    }
}

// Properties, accessors and variables.
impl P {
    /// `propertyDeclaration`.
    pub(super) fn property_declaration(&mut self) -> Option<J> {
        self.rule("propertyDeclaration", |p, c| {
            let save = (p.pos, c.len());
            if p.opt(c, |p, c| {
                p.with_modifiers(c, "modifierList", |p, c| {
                    p.then(c, Self::context_modifier)?;
                    p.with_modifiers(c, "modifierList", Self::property_rest)
                })
            }) {
                return Some(());
            }
            p.pos = save.0;
            c.truncate(save.1);
            if p.at(T::Context) {
                p.then(c, Self::context_modifier)?;
            }
            p.with_modifiers(c, "modifierList", Self::property_rest)
        })
    }

    fn property_rest(&mut self, c: &mut C) -> M {
        self.one_of(c, &[T::Val, T::Var])?;
        self.nl_opt(c, Self::type_parameters);
        self.with_receiver(c, Self::type_, |p, c| {
            p.nls(c);
            let declaration =
                p.first(&[Self::multi_variable_declaration, Self::variable_declaration]);
            p.sub(c, declaration)?;
            p.nl_opt(c, Self::type_constraints);
            p.opt(c, |p, c| {
                p.nls(c);
                p.one_of(c, &[T::By, T::Assignment])?;
                p.nls(c);
                p.then(c, Self::expression)
            });
            p.accessors(c);
            Some(())
        })
    }

    fn accessors(&mut self, c: &mut C) {
        let getter_first = self.opt(c, |p, c| {
            p.nls(c);
            p.then(c, Self::getter)?;
            p.opt(c, |p, c| {
                p.then(c, Self::semi)?;
                p.then(c, Self::setter)
            });
            Some(())
        });
        if getter_first {
            return;
        }
        let setter_first = self.opt(c, |p, c| {
            p.nls(c);
            p.then(c, Self::setter)?;
            p.opt(c, |p, c| {
                p.then(c, Self::semi)?;
                p.then(c, Self::getter)
            });
            Some(())
        });
        if !setter_first {
            self.nl_opt(c, Self::explicit_backing_field);
        }
    }

    fn explicit_backing_field(&mut self) -> Option<J> {
        self.rule("explicitBackingField", |p, c| {
            p.need(c, T::Field)?;
            p.opt(c, |p, c| {
                p.need(c, T::Colon)?;
                p.then(c, Self::type_)
            });
            p.need(c, T::Assignment)?;
            p.nls(c);
            p.then(c, Self::expression)
        })
    }

    fn getter(&mut self) -> Option<J> {
        self.rule("getter", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.need(c, T::Getter)?;
                let bare = ACCESSOR_END.contains(&p.la(0));
                if p.opt(c, Self::getter_body) {
                    return Some(());
                }
                bare.then_some(())
            })
        })
    }

    fn getter_body(&mut self, c: &mut C) -> M {
        self.nls(c);
        self.need(c, T::Lparen)?;
        self.need(c, T::Rparen)?;
        self.opt(c, |p, c| {
            p.nls(c);
            p.need(c, T::Colon)?;
            p.nls(c);
            p.then(c, Self::type_)
        });
        self.nls(c);
        if self.at(T::Lcurl) {
            return self.then(c, Self::block);
        }
        self.need(c, T::Assignment)?;
        self.nls(c);
        self.then(c, Self::expression)
    }

    fn setter(&mut self) -> Option<J> {
        self.rule("setter", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.need(c, T::Setter)?;
                let bare = ACCESSOR_END.contains(&p.la(0));
                if p.opt(c, Self::setter_body) {
                    return Some(());
                }
                bare.then_some(())
            })
        })
    }

    fn setter_body(&mut self, c: &mut C) -> M {
        self.nls(c);
        self.need(c, T::Lparen)?;
        self.star(c, |p, c| {
            let node = p.annotations().or_else(|| {
                p.rule("parameterModifier", |p, c| {
                    p.one_of(c, &[T::Vararg, T::Noinline, T::Crossinline])
                })
            });
            p.sub(c, node)
        });
        let name = self.first(&[Self::parameter, Self::simple_identifier]);
        self.sub(c, name)?;
        self.need(c, T::Rparen)?;
        self.nls(c);
        self.then(c, Self::function_body)
    }

    /// `multiVariableDeclaration`.
    pub(super) fn multi_variable_declaration(&mut self) -> Option<J> {
        self.rule("multiVariableDeclaration", |p, c| {
            p.need(c, T::Lparen)?;
            p.then(c, Self::variable_declaration)?;
            p.star(c, |p, c| {
                p.need(c, T::Comma)?;
                p.then(c, Self::variable_declaration)
            });
            p.need(c, T::Rparen)
        })
    }

    /// `variableDeclaration`.
    pub(super) fn variable_declaration(&mut self) -> Option<J> {
        self.rule("variableDeclaration", |p, c| {
            p.then(c, Self::simple_identifier)?;
            p.opt(c, |p, c| {
                p.need(c, T::Colon)?;
                p.then(c, Self::type_)
            });
            Some(())
        })
    }
}
