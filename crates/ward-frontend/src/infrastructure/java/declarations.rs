//! Class, method and constructor declarations.

use super::builder::{B, absent, ch, is_annotation};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn class_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "class" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "type_parameters" => c.push(self.type_parameters(k)),
                "superclass" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_type(s[1]));
                }
                "super_interfaces" | "permits" | "extends_interfaces" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => c.push(self.class_body(k)),
            }
        }
        r(self.src, "classDeclaration", c)
    }

    pub(super) fn class_body(&self, n: Node) -> J {
        let c = ch(n)
            .into_iter()
            .map(|k| {
                if matches!(k.kind(), "{" | "}") {
                    self.t(k)
                } else {
                    self.class_body_decl(k)
                }
            })
            .collect();
        r(self.src, "classBody", c)
    }

    pub(super) fn class_body_decl(&self, m: Node) -> J {
        match m.kind() {
            ";" => r(self.src, "classBodyDeclaration", vec![self.t(m)]),
            "block" => r(self.src, "classBodyDeclaration", vec![self.block(m)]),
            "static_initializer" => {
                let k = ch(m);
                r(self.src, "classBodyDeclaration", vec![self.t(k[0]), self.block(k[1])])
            }
            _ => {
                let mut c: Vec<J> = self.mods(m).into_iter().map(|x| self.modifier(x)).collect();
                c.push(r(self.src, "memberDeclaration", vec![self.member(m)]));
                r(self.src, "classBodyDeclaration", c)
            }
        }
    }

    pub(super) fn member(&self, m: Node) -> J {
        match m.kind() {
            "field_declaration" => {
                let k = ch(m);
                let Some(ty) = m.child_by_field_name("type") else {
                    return absent(self.src);
                };
                r(self.src,
                    "fieldDeclaration",
                    vec![
                        self.type_type(ty),
                        self.declarators(&k),
                        self.t(k[k.len() - 1]),
                    ],
                )
            }
            "method_declaration" => self.method(m),
            "constructor_declaration" => self.constructor(m),
            _ => self.decl(m),
        }
    }

    pub(super) fn method(&self, m: Node) -> J {
        let (tparams, rest) = self.method_header(m, false);
        let inner = r(self.src, "methodDeclaration", rest);
        match tparams {
            Some(tp) => r(self.src, "genericMethodDeclaration", vec![tp, inner]),
            None => inner,
        }
    }

    /// The type parameters and the rest of a method header and body. Annotations after the type
    /// parameters go into the type, or before it when `own_annotations` (interface methods).
    pub(super) fn method_header(&self, m: Node, own_annotations: bool) -> (Option<J>, Vec<J>) {
        let mut tparams = None;
        let mut c = Vec::new();
        let mut pending = Vec::new();
        let Some(ty) = m.child_by_field_name("type") else {
            return (None, Vec::new());
        };
        for k in ch(m) {
            match k.kind() {
                "modifiers" => {}
                "type_parameters" => tparams = Some(self.type_parameters(k)),
                _ if is_annotation(k) => pending.push(k),
                _ if k.id() == ty.id() => {
                    if own_annotations || pending.is_empty() {
                        c.extend(pending.drain(..).map(|a| self.annotation(a)));
                        c.push(self.type_or_void(k));
                    } else {
                        let mut t: Vec<J> = pending.drain(..).map(|a| self.annotation(a)).collect();
                        self.type_into(k, &mut t);
                        c.push(r(self.src, "typeTypeOrVoid", vec![r(self.src, "typeType", t)]));
                    }
                }
                "identifier" => c.push(self.ident(k)),
                "formal_parameters" => c.push(self.formal_parameters(k)),
                "dimensions" => self.dims(k, &mut c),
                "throws" => self.throws(k, &mut c),
                "block" => c.push(r(self.src, "methodBody", vec![self.block(k)])),
                ";" => c.push(r(self.src, "methodBody", vec![self.t(k)])),
                _ => c.push(self.t(k)),
            }
        }
        (tparams, c)
    }

    pub(super) fn throws(&self, n: Node, c: &mut Vec<J>) {
        let k = ch(n);
        c.push(self.t(k[0]));
        let list = k[1..]
            .iter()
            .map(|&x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    self.qualified_name(x)
                }
            })
            .collect();
        c.push(r(self.src, "qualifiedNameList", list));
    }

    pub(super) fn constructor(&self, m: Node) -> J {
        let mut tparams = None;
        let mut c = Vec::new();
        for k in ch(m) {
            match k.kind() {
                "modifiers" => {}
                "type_parameters" => tparams = Some(self.type_parameters(k)),
                "identifier" => c.push(self.ident(k)),
                "formal_parameters" => c.push(self.formal_parameters(k)),
                "throws" => self.throws(k, &mut c),
                _ => c.push(self.block(k)),
            }
        }
        let inner = r(self.src, "constructorDeclaration", c);
        match tparams {
            Some(tp) => r(self.src, "genericConstructorDeclaration", vec![tp, inner]),
            None => inner,
        }
    }
}
