//! Modifiers, annotations and identifiers.

use super::parser::{C, M, P};
use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;

/// The modifier rules and the tokens each one reads.
const MODIFIERS: &[(&str, &[T])] = &[
    (
        "classModifier",
        &[
            T::Enum,
            T::Sealed,
            T::Value,
            T::Annotation,
            T::Data,
            T::Inner,
        ],
    ),
    ("memberModifier", &[T::Override, T::Lateinit]),
    (
        "visibilityModifier",
        &[T::Public, T::Private, T::Internal, T::Protected],
    ),
    ("varianceAnnotation", &[T::In, T::Out]),
    (
        "functionModifier",
        &[
            T::Tailrec,
            T::Operator,
            T::Infix,
            T::Inline,
            T::External,
            T::Suspend,
        ],
    ),
    ("propertyModifier", &[T::Const]),
    ("inheritanceModifier", &[T::Abstract, T::Final, T::Open]),
    (
        "parameterModifier",
        &[T::Vararg, T::Noinline, T::Crossinline],
    ),
    ("typeParameterModifier", &[T::Reified]),
    ("platformModifier", &[T::Expect, T::Actual]),
];

/// The tokens `simpleIdentifier` reads: identifiers and soft keywords.
const SIMPLE: &[T] = &[
    T::Identifier,
    T::Abstract,
    T::Annotation,
    T::By,
    T::Catch,
    T::Context,
    T::Value,
    T::Expect,
    T::Actual,
    T::Companion,
    T::Constructor,
    T::Crossinline,
    T::Data,
    T::Dynamic,
    T::Enum,
    T::External,
    T::Field,
    T::Final,
    T::Finally,
    T::Getter,
    T::Import,
    T::Infix,
    T::Init,
    T::Inline,
    T::Inner,
    T::Internal,
    T::Lateinit,
    T::Noinline,
    T::Open,
    T::Operator,
    T::Out,
    T::Override,
    T::Private,
    T::Protected,
    T::Public,
    T::Reified,
    T::Sealed,
    T::Tailrec,
    T::Setter,
    T::Vararg,
    T::Where,
    T::Const,
    T::Suspend,
];

const USE_SITES: &[T] = &[
    T::FieldSite,
    T::FileSite,
    T::PropertySite,
    T::GetSite,
    T::SetSite,
    T::ReceiverSite,
    T::ParamSite,
    T::SetparamSite,
    T::DelegateSite,
];

/// Whether `t` can be a `simpleIdentifier`.
pub(super) fn is_simple(t: T) -> bool {
    SIMPLE.contains(&t)
}

// Modifiers.
impl P {
    /// An optional modifier list of rule `kind` before `rest`. The list is read greedily and given
    /// back one modifier at a time while `rest` does not match, as ANTLR's prediction stops a loop
    /// whose next iteration cannot lead to a parse.
    pub(super) fn with_modifiers(
        &mut self,
        c: &mut C,
        kind: &'static str,
        mut rest: impl FnMut(&mut Self, &mut C) -> M,
    ) -> M {
        let start = self.pos;
        let mut items: Vec<(Vec<J>, usize, bool)> = Vec::new();
        while let Some((item, removable)) = self.modifier_item(kind) {
            items.push((item, self.pos, removable));
        }
        loop {
            let n = items.len();
            self.pos = if n == 0 { start } else { items[n - 1].1 };
            let mark = c.len();
            if n > 0 {
                let list: Vec<J> = items
                    .iter()
                    .flat_map(|(j, _, _)| j.iter().cloned())
                    .collect();
                c.push(J::R(kind, list));
            }
            if rest(self, c).is_some() {
                return Some(());
            }
            c.truncate(mark);
            if !matches!(items.pop(), Some((_, _, true))) {
                self.pos = start;
                return None;
            }
        }
    }

    /// One element of a modifier list; the flag says whether giving it back can help.
    fn modifier_item(&mut self, kind: &'static str) -> Option<(Vec<J>, bool)> {
        if let Some(annotations) = self.annotations() {
            return Some((vec![annotations], false));
        }
        if kind == "typeModifierList" {
            let mut c = Vec::new();
            self.need(&mut c, T::Suspend)?;
            self.nls(&mut c);
            return Some((c, true));
        }
        if kind == "functionModifierList"
            && let Some(context) = self.context_modifier()
        {
            return Some((vec![context], true));
        }
        self.modifier().map(|m| (vec![m], true))
    }

    /// `modifier`.
    pub(super) fn modifier(&mut self) -> Option<J> {
        let t = self.la(0);
        let (category, _) = MODIFIERS.iter().find(|(_, ts)| ts.contains(&t))?;
        self.rule("modifier", |p, c| {
            let inner = p.rule(category, |p, c| p.one_of(c, &[t]));
            p.sub(c, inner)?;
            p.nls(c);
            Some(())
        })
    }

    /// `contextModifier`.
    pub(super) fn context_modifier(&mut self) -> Option<J> {
        self.rule("contextModifier", |p, c| {
            p.need(c, T::Context)?;
            let parameters = p.rule("contextParameters", |p, c| {
                p.need(c, T::Lparen)?;
                p.nls(c);
                p.opt(c, |p, c| {
                    p.parameter_or_type(c)?;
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
                    Some(())
                });
                p.nls(c);
                p.need(c, T::Rparen)
            });
            p.sub(c, parameters)?;
            p.nls(c);
            Some(())
        })
    }

    /// `parameter | type`.
    pub(super) fn parameter_or_type(&mut self, c: &mut C) -> M {
        let node = self.first(&[Self::parameter, Self::type_]);
        self.sub(c, node)
    }
}

// Annotations.
impl P {
    /// `annotations`.
    pub(super) fn annotations(&mut self) -> Option<J> {
        if !matches!(self.la(0), T::LabelReference | T::At) && !USE_SITES.contains(&self.la(0)) {
            return None;
        }
        self.rule("annotations", |p, c| {
            let node = p.first(&[Self::annotation, Self::annotation_list]);
            p.sub(c, node)?;
            p.nls(c);
            Some(())
        })
    }

    fn annotation(&mut self) -> Option<J> {
        self.rule("annotation", |p, c| {
            if USE_SITES.contains(&p.la(0)) {
                let site = p.rule("annotationUseSiteTarget", |p, c| p.one_of(c, USE_SITES));
                p.sub(c, site)?;
                p.nls(c);
                p.need(c, T::Colon)?;
                p.nls(c);
                let annotation = p.unescaped_annotation();
                return p.sub(c, annotation);
            }
            p.need(c, T::LabelReference)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Dot)?;
                p.nls(c);
                let name = p.simple_identifier();
                p.sub(c, name)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                let arguments = p.type_arguments();
                p.sub(c, arguments)
            });
            p.opt(c, |p, c| {
                p.nls(c);
                let arguments = p.value_arguments();
                p.sub(c, arguments)?;
                // `@A () -> Unit`: the parentheses open an annotated function type, the parse
                // ANTLR's prediction picks because no arguments can be followed by an arrow.
                (!p.before_arrow()).then_some(())
            });
            Some(())
        })
    }

    /// Whether the next token after any new lines is `->`.
    pub(super) fn before_arrow(&self) -> bool {
        (0..).map(|k| self.la(k)).find(|t| *t != T::Nl) == Some(T::Arrow)
    }

    fn annotation_list(&mut self) -> Option<J> {
        self.rule("annotationList", |p, c| {
            if p.at(T::At) {
                p.need(c, T::At)?;
            } else {
                let site = p.rule("annotationUseSiteTarget", |p, c| p.one_of(c, USE_SITES));
                p.sub(c, site)?;
                p.need(c, T::Colon)?;
            }
            p.need(c, T::Lsquare)?;
            p.plus(c, |p, c| {
                let annotation = p.unescaped_annotation();
                p.sub(c, annotation)
            })?;
            p.need(c, T::Rsquare)
        })
    }

    /// `unescapedAnnotation`.
    pub(super) fn unescaped_annotation(&mut self) -> Option<J> {
        self.rule("unescapedAnnotation", |p, c| {
            let name = p.identifier();
            p.sub(c, name)?;
            p.opt(c, |p, c| {
                let arguments = p.type_arguments();
                p.sub(c, arguments)
            });
            p.opt(c, |p, c| {
                let arguments = p.value_arguments();
                p.sub(c, arguments)
            });
            Some(())
        })
    }
}

// Labels and identifiers.
impl P {
    /// `labelDefinition`.
    pub(super) fn label_definition(&mut self) -> Option<J> {
        self.rule("labelDefinition", |p, c| {
            p.need(c, T::LabelDefinition)?;
            p.nls(c);
            Some(())
        })
    }

    /// `identifier`: dotted simple identifiers.
    pub(super) fn identifier(&mut self) -> Option<J> {
        self.rule("identifier", |p, c| {
            let first = p.simple_identifier();
            p.sub(c, first)?;
            p.star(c, |p, c| {
                p.nls(c);
                p.need(c, T::Dot)?;
                let next = p.simple_identifier();
                p.sub(c, next)
            });
            Some(())
        })
    }

    /// `simpleIdentifier`.
    pub(super) fn simple_identifier(&mut self) -> Option<J> {
        if !is_simple(self.la(0)) {
            return None;
        }
        self.rule("simpleIdentifier", |p, c| p.one_of(c, SIMPLE))
    }
}
