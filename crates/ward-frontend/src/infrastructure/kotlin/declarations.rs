//! Classes, objects, enums, type aliases and the parts they share.

use super::parser::{C, M, P};
use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;

// Classes and primary constructors.
impl P {
    /// `classDeclaration`.
    pub(super) fn class_declaration(&mut self) -> Option<J> {
        self.rule("classDeclaration", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                if p.at(T::Fun) {
                    p.need(c, T::Fun)?;
                    p.nls(c);
                    p.need(c, T::Interface)?;
                } else {
                    p.one_of(c, &[T::Class, T::Interface])?;
                }
                p.nls(c);
                p.then(c, Self::simple_identifier)?;
                p.nl_opt(c, Self::type_parameters);
                p.nl_opt(c, Self::primary_constructor);
                p.opt(c, Self::supertypes);
                p.nl_opt(c, Self::type_constraints);
                if !p.nl_opt(c, Self::class_body) {
                    p.nl_opt(c, Self::enum_class_body);
                }
                Some(())
            })
        })
    }

    /// `NL* COLON NL* delegationSpecifiers`.
    fn supertypes(&mut self, c: &mut C) -> M {
        self.nls(c);
        self.need(c, T::Colon)?;
        self.nls(c);
        self.then(c, Self::delegation_specifiers)
    }

    fn primary_constructor(&mut self) -> Option<J> {
        self.rule("primaryConstructor", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                if p.eat(c, T::Constructor) {
                    p.nls(c);
                }
                p.then(c, Self::class_parameters)
            })
        })
    }

    fn class_parameters(&mut self) -> Option<J> {
        self.rule("classParameters", |p, c| {
            p.need(c, T::Lparen)?;
            p.opt(c, |p, c| {
                p.then(c, Self::class_parameter)?;
                p.star(c, |p, c| {
                    p.need(c, T::Comma)?;
                    p.then(c, Self::class_parameter)
                });
                p.eat(c, T::Comma);
                Some(())
            });
            p.need(c, T::Rparen)
        })
    }

    fn class_parameter(&mut self) -> Option<J> {
        self.rule("classParameter", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.one_of(c, &[T::Val, T::Var]).or(Some(()))?;
                p.then(c, Self::simple_identifier)?;
                p.need(c, T::Colon)?;
                p.then(c, Self::type_)?;
                p.opt(c, |p, c| {
                    p.need(c, T::Assignment)?;
                    p.then(c, Self::expression)
                });
                Some(())
            })
        })
    }
}

// Supertypes and delegation.
impl P {
    /// `delegationSpecifiers`.
    pub(super) fn delegation_specifiers(&mut self) -> Option<J> {
        self.rule("delegationSpecifiers", |p, c| {
            p.star(c, |p, c| p.then(c, Self::annotations));
            p.then(c, Self::delegation_specifier)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.star(c, |p, c| p.then(c, Self::annotations));
                p.then(c, Self::delegation_specifier)
            });
            Some(())
        })
    }

    /// `delegationSpecifier`: the first alternative that what follows it allows. A bare
    /// `userType` before `.(` is the receiver of a function type; before `by` it starts an explicit
    /// delegation.
    fn delegation_specifier(&mut self) -> Option<J> {
        self.rule("delegationSpecifier", |p, c| {
            let save = p.pos;
            if let Some(node) = p.constructor_invocation() {
                if !p.at(T::Arrow) {
                    return p.sub(c, Some(node));
                }
                p.pos = save;
            }
            if let Some(node) = p.user_type() {
                if p.user_type_ends_specifier() {
                    return p.sub(c, Some(node));
                }
                p.pos = save;
            }
            if let Some(node) = p.explicit_delegation() {
                return p.sub(c, Some(node));
            }
            p.with_modifiers(c, "typeModifierList", |p, c| p.then(c, Self::function_type))
        })
    }

    fn user_type_ends_specifier(&mut self) -> bool {
        match self.la(0) {
            T::Dot | T::Quest => !matches!(self.la(1), T::Lparen | T::Dot),
            T::Arrow | T::Lparen | T::By => false,
            _ => true,
        }
    }

    fn constructor_invocation(&mut self) -> Option<J> {
        self.rule("constructorInvocation", |p, c| {
            p.then(c, Self::user_type)?;
            p.then(c, Self::value_arguments)
        })
    }

    fn explicit_delegation(&mut self) -> Option<J> {
        self.rule("explicitDelegation", |p, c| {
            p.then(c, Self::user_type)?;
            p.nls(c);
            p.need(c, T::By)?;
            p.nls(c);
            let outer = p.delegation_start.replace(p.pos);
            let delegate = p.expression();
            p.delegation_start = outer;
            p.sub(c, delegate)
        })
    }
}

// Class bodies and secondary constructors.
impl P {
    /// `classBody`.
    pub(super) fn class_body(&mut self) -> Option<J> {
        self.rule("classBody", |p, c| {
            p.need(c, T::Lcurl)?;
            p.nls(c);
            p.star(c, |p, c| p.then(c, Self::class_member_declaration));
            p.nls(c);
            p.need(c, T::Rcurl)
        })
    }

    fn class_member_declaration(&mut self) -> Option<J> {
        self.rule("classMemberDeclaration", |p, c| {
            let node = p.first(&[
                Self::class_declaration,
                Self::function_declaration,
                Self::object_declaration,
                Self::companion_object,
                Self::property_declaration,
                Self::anonymous_initializer,
                Self::secondary_constructor,
                Self::type_alias,
            ]);
            p.sub(c, node)?;
            p.star(c, |p, c| p.anysemi(c));
            Some(())
        })
    }

    fn anonymous_initializer(&mut self) -> Option<J> {
        self.rule("anonymousInitializer", |p, c| {
            p.need(c, T::Init)?;
            p.nls(c);
            p.then(c, Self::block)
        })
    }

    fn secondary_constructor(&mut self) -> Option<J> {
        self.rule("secondaryConstructor", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.need(c, T::Constructor)?;
                p.nls(c);
                p.then(c, Self::function_value_parameters)?;
                p.opt(c, |p, c| {
                    p.nls(c);
                    p.need(c, T::Colon)?;
                    p.nls(c);
                    p.then(c, Self::constructor_delegation_call)
                });
                p.nl_opt(c, Self::block);
                Some(())
            })
        })
    }

    fn constructor_delegation_call(&mut self) -> Option<J> {
        self.rule("constructorDelegationCall", |p, c| {
            p.one_of(c, &[T::This, T::Super])?;
            p.nls(c);
            p.then(c, Self::value_arguments)
        })
    }
}

// Enums, objects and type aliases.
impl P {
    fn enum_class_body(&mut self) -> Option<J> {
        let save = self.pos;
        for take_semicolon in [true, false] {
            self.pos = save;
            let body = self.rule("enumClassBody", |p, c| {
                p.need(c, T::Lcurl)?;
                p.nls(c);
                p.opt(c, |p, c| {
                    let entries = p.enum_entries(take_semicolon);
                    p.sub(c, entries)
                });
                p.opt(c, |p, c| {
                    p.nls(c);
                    p.need(c, T::Semicolon)?;
                    p.nls(c);
                    p.star(c, |p, c| p.then(c, Self::class_member_declaration));
                    Some(())
                });
                p.nls(c);
                p.need(c, T::Rcurl)
            });
            if body.is_some() {
                return body;
            }
        }
        None
    }

    fn enum_entries(&mut self, take_semicolon: bool) -> Option<J> {
        self.rule("enumEntries", |p, c| {
            p.plus(c, |p, c| {
                p.then(c, Self::enum_entry)?;
                p.nls(c);
                Some(())
            })?;
            if take_semicolon {
                p.eat(c, T::Semicolon);
            }
            Some(())
        })
    }

    fn enum_entry(&mut self) -> Option<J> {
        self.rule("enumEntry", |p, c| {
            p.star(c, |p, c| p.then(c, Self::annotations));
            p.then(c, Self::simple_identifier)?;
            p.nl_opt(c, Self::value_arguments);
            p.nl_opt(c, Self::class_body);
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)
            });
            Some(())
        })
    }

    /// `objectDeclaration`.
    pub(super) fn object_declaration(&mut self) -> Option<J> {
        self.rule("objectDeclaration", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.need(c, T::Object)?;
                p.nls(c);
                p.then(c, Self::simple_identifier)?;
                p.nl_opt(c, Self::primary_constructor);
                p.opt(c, Self::supertypes);
                p.nl_opt(c, Self::class_body);
                Some(())
            })
        })
    }

    fn companion_object(&mut self) -> Option<J> {
        self.rule("companionObject", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.need(c, T::Companion)?;
                p.nls(c);
                p.with_modifiers(c, "modifierList", |p, c| {
                    p.need(c, T::Object)?;
                    p.nl_opt(c, Self::simple_identifier);
                    p.opt(c, Self::supertypes);
                    p.nl_opt(c, Self::class_body);
                    Some(())
                })
            })
        })
    }

    /// `typeAlias`.
    pub(super) fn type_alias(&mut self) -> Option<J> {
        self.rule("typeAlias", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.need(c, T::TypeAlias)?;
                p.nls(c);
                p.then(c, Self::simple_identifier)?;
                p.nl_opt(c, Self::type_parameters);
                p.nls(c);
                p.need(c, T::Assignment)?;
                p.nls(c);
                p.then(c, Self::type_)
            })
        })
    }
}

// Type parameters and constraints.
impl P {
    /// `typeParameters`.
    pub(super) fn type_parameters(&mut self) -> Option<J> {
        self.rule("typeParameters", |p, c| {
            p.need(c, T::Langle)?;
            p.nls(c);
            p.then(c, Self::type_parameter)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.then(c, Self::type_parameter)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)
            });
            p.nls(c);
            p.need(c, T::Rangle)
        })
    }

    fn type_parameter(&mut self) -> Option<J> {
        self.rule("typeParameter", |p, c| {
            p.with_modifiers(c, "modifierList", |p, c| {
                p.nls(c);
                if !p.eat(c, T::Mult) {
                    p.then(c, Self::simple_identifier)?;
                }
                p.opt(c, |p, c| {
                    p.nls(c);
                    p.need(c, T::Colon)?;
                    p.nls(c);
                    p.then(c, Self::type_)
                });
                Some(())
            })
        })
    }

    /// `typeConstraints`.
    pub(super) fn type_constraints(&mut self) -> Option<J> {
        self.rule("typeConstraints", |p, c| {
            p.need(c, T::Where)?;
            p.nls(c);
            p.then(c, Self::type_constraint)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Comma)?;
                p.nls(c);
                p.then(c, Self::type_constraint)
            });
            Some(())
        })
    }

    fn type_constraint(&mut self) -> Option<J> {
        self.rule("typeConstraint", |p, c| {
            p.star(c, |p, c| p.then(c, Self::annotations));
            p.then(c, Self::simple_identifier)?;
            p.nls(c);
            p.need(c, T::Colon)?;
            p.nls(c);
            p.then(c, Self::type_)
        })
    }
}
