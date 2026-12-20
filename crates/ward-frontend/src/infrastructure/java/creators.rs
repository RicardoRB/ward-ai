//! Field access, calls, creators and lambdas.

use super::builder::{B, absent, ch, is_annotation};
use super::node::{J, r};
use tree_sitter::Node;

/// The parts of `object . super . field`.
const QUALIFIED_SUPER_PARTS: usize = 5;

impl B<'_, '_> {
    pub(super) fn left(&self, obj: Node) -> J {
        if obj.kind() == "super" {
            self.prim(vec![self.t(obj)])
        } else {
            self.ex(obj)
        }
    }

    pub(super) fn field_access(&self, n: Node) -> J {
        let k = ch(n);
        let Some(obj) = n.child_by_field_name("object") else {
            return absent(self.src);
        };
        let Some(field) = n.child_by_field_name("field") else {
            return absent(self.src);
        };
        let mut c = vec![self.left(obj)];
        if k.len() == QUALIFIED_SUPER_PARTS {
            // object . super . field
            c.push(self.t(k[1]));
            c.push(self.t(k[2]));
            c.push(r(self.src, "superSuffix", vec![self.t(k[3]), self.ident(field)]));
        } else {
            c.push(self.t(k[1]));
            c.push(if matches!(field.kind(), "this" | "super") {
                self.t(field)
            } else {
                self.ident(field)
            });
        }
        r(self.src, "expression", c)
    }

    pub(super) fn method_invocation(&self, n: Node) -> J {
        let k = ch(n);
        let Some(name) = n.child_by_field_name("name") else {
            return absent(self.src);
        };
        let Some(args) = n.child_by_field_name("arguments") else {
            return absent(self.src);
        };
        let args = self.arguments(args);
        let Some(obj) = n.child_by_field_name("object") else {
            return r(self.src,
                "expression",
                vec![r(self.src, "methodCall", vec![self.ident(name), args])],
            );
        };
        let targs = n.child_by_field_name("type_arguments");
        let mut c = vec![self.left(obj), self.t(k[1])];
        let dot_super = k.iter().skip(2).position(|x| x.kind() == "super");
        if let Some(i) = dot_super {
            let i = i + 2;
            c.push(self.t(k[i]));
            let mut s = vec![self.t(k[i + 1])];
            if let Some(ta) = targs {
                s.push(self.type_arguments(ta));
            }
            s.push(self.ident(name));
            s.push(args);
            c.push(r(self.src, "superSuffix", s));
        } else if let Some(ta) = targs {
            c.push(r(self.src,
                "explicitGenericInvocation",
                vec![
                    self.non_wildcard(ta),
                    r(self.src,
                        "explicitGenericInvocationSuffix",
                        vec![self.ident(name), args],
                    ),
                ],
            ));
        } else {
            c.push(r(self.src, "methodCall", vec![self.ident(name), args]));
        }
        r(self.src, "expression", c)
    }

    pub(super) fn method_reference(&self, n: Node) -> J {
        let k = ch(n);
        let target = k[0];
        let is_new = k[k.len() - 1].kind() == "new";
        let mut c = Vec::new();
        let type_form = is_new
            || matches!(
                target.kind(),
                "generic_type"
                    | "array_type"
                    | "integral_type"
                    | "floating_point_type"
                    | "boolean_type"
                    | "annotated_type"
            );
        if type_form {
            c.push(self.type_type(target));
        } else {
            c.push(self.left(target));
        }
        for &x in &k[1..] {
            c.push(match x.kind() {
                "type_arguments" => self.type_arguments(x),
                "identifier" => self.ident(x),
                _ => self.t(x),
            });
        }
        r(self.src, "expression", c)
    }

    pub(super) fn object_creation(&self, n: Node) -> J {
        let k = ch(n);
        let Some(new_at) = k.iter().position(|x| x.kind() == "new") else {
            return absent(self.src);
        };
        let Some(ty) = n.child_by_field_name("type") else {
            return absent(self.src);
        };
        let Some(args) = n.child_by_field_name("arguments") else {
            return absent(self.src);
        };
        let args = self.arguments(args);
        let body = k
            .iter()
            .find(|x| x.kind() == "class_body")
            .map(|&b| self.class_body(b));
        let mut rest = vec![args];
        rest.extend(body);
        let class_rest = r(self.src, "classCreatorRest", rest);
        let mut pre = Vec::new();
        for &x in &k[new_at + 1..] {
            if x.id() == ty.id() {
                break;
            }
            pre.push(if x.kind() == "type_arguments" {
                self.non_wildcard(x)
            } else {
                self.annotation(x)
            });
        }
        if new_at == 0 {
            let mut c = pre;
            c.push(self.created_name(ty));
            c.push(class_rest);
            return r(self.src, "expression", vec![self.t(k[0]), r(self.src, "creator", c)]);
        }
        let mut c = vec![self.ex(k[0]), self.t(k[1]), self.t(k[new_at])];
        c.extend(pre);
        let mut inner = Vec::new();
        let tk = ch(ty);
        if ty.kind() == "generic_type" {
            inner.push(self.ident(tk[0]));
            let ta = ch(tk[1]);
            inner.push(if ta.len() == 2 {
                r(self.src,
                    "nonWildcardTypeArgumentsOrDiamond",
                    vec![self.t(ta[0]), self.t(ta[1])],
                )
            } else {
                r(self.src,
                    "nonWildcardTypeArgumentsOrDiamond",
                    vec![self.non_wildcard(tk[1])],
                )
            });
        } else {
            inner.push(self.ident(ty));
        }
        inner.push(class_rest);
        c.push(r(self.src, "innerCreator", inner));
        r(self.src, "expression", c)
    }

    pub(super) fn created_name(&self, ty: Node) -> J {
        if matches!(
            ty.kind(),
            "integral_type" | "floating_point_type" | "boolean_type"
        ) {
            return r(self.src, "createdName", vec![r(self.src, "primitiveType", vec![self.t(ty)])]);
        }
        let mut segs = Vec::new();
        self.segs(ty, &mut segs);
        let mut c = Vec::new();
        for s in segs {
            if let Some(d) = s.dot {
                c.push(self.t(d));
            }
            c.push(self.ident(s.id));
            if let Some(ta) = s.targs {
                let tk = ch(ta);
                c.push(if tk.len() == 2 {
                    r(self.src, "typeArgumentsOrDiamond", vec![self.t(tk[0]), self.t(tk[1])])
                } else {
                    r(self.src, "typeArgumentsOrDiamond", vec![self.type_arguments(ta)])
                });
            }
        }
        r(self.src, "createdName", c)
    }

    pub(super) fn array_creation(&self, n: Node) -> J {
        let k = ch(n);
        let Some(ty) = n.child_by_field_name("type") else {
            return absent(self.src);
        };
        let mut creator = Vec::new();
        let mut rest = Vec::new();
        let mut seen = false;
        for &x in &k[1..] {
            if x.id() == ty.id() {
                creator.push(self.created_name(x));
                seen = true;
                continue;
            }
            match x.kind() {
                _ if !seen => creator.push(self.annotation(x)),
                "dimensions_expr" => {
                    for d in ch(x) {
                        rest.push(match d.kind() {
                            "[" | "]" => self.t(d),
                            _ if is_annotation(d) => self.annotation(d),
                            _ => self.ex(d),
                        });
                    }
                }
                "dimensions" => self.dims(x, &mut rest),
                _ => rest.push(self.array_initializer(x)),
            }
        }
        creator.push(r(self.src, "arrayCreatorRest", rest));
        r(self.src, "expression", vec![self.t(k[0]), r(self.src, "creator", creator)])
    }

    pub(super) fn lambda(&self, n: Node) -> J {
        let k = ch(n);
        let p = k[0];
        let params = match p.kind() {
            "inferred_parameters" => ch(p)
                .into_iter()
                .map(|x| {
                    if x.is_named() {
                        self.ident(x)
                    } else {
                        self.t(x)
                    }
                })
                .collect(),
            "formal_parameters" => {
                let pk = ch(p);
                let items = &pk[1..pk.len() - 1];
                let mut c = vec![self.t(pk[0])];
                if !items.is_empty() {
                    let all_var = items.iter().filter(|x| x.kind() != ",").all(|x| {
                        x.child_by_field_name("type")
                            .is_some_and(|t| self.src.text(t) == "var")
                    });
                    if all_var {
                        let list = items
                            .iter()
                            .map(|&x| {
                                if x.kind() == "," {
                                    return self.t(x);
                                }
                                let mut lc: Vec<J> =
                                    self.mods(x).into_iter().map(|m| self.varmod(m)).collect();
                                for y in ch(x) {
                                    match y.kind() {
                                        "modifiers" => {}
                                        "type_identifier" => lc.push(self.t(y)),
                                        _ => lc.push(self.ident(y)),
                                    }
                                }
                                r(self.src, "lambdaLVTIParameter", lc)
                            })
                            .collect();
                        c.push(r(self.src, "lambdaLVTIList", list));
                    } else {
                        c.push(self.formal_parameter_list(items));
                    }
                }
                c.push(self.t(pk[pk.len() - 1]));
                c
            }
            _ => vec![self.ident(p)],
        };
        let body = k[2];
        let body = if body.kind() == "block" {
            self.block(body)
        } else {
            self.ex(body)
        };
        r(self.src,
            "lambdaExpression",
            vec![
                r(self.src, "lambdaParameters", params),
                self.t(k[1]),
                r(self.src, "lambdaBody", vec![body]),
            ],
        )
    }

    /// A node the pass does not know: its leaves under a node of its tree-sitter kind.
    pub(super) fn raw(&self, n: Node) -> J {
        if n.child_count() == 0 || n.kind() == "string_literal" {
            return self.t(n);
        }
        r(self.src, "unknown", ch(n).into_iter().map(|c| self.raw(c)).collect())
    }
}
