//! Interface, enum, record and annotation type declarations.

use super::builder::{B, CLASS_MODIFIERS, ch, is_annotation};
use super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn interface_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "interface" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "type_parameters" => c.push(self.type_parameters(k)),
                "extends_interfaces" | "permits" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => {
                    let body = ch(k)
                        .into_iter()
                        .map(|x| match x.kind() {
                            "{" | "}" => self.t(x),
                            ";" => r("interfaceBodyDeclaration", vec![self.t(x)]),
                            _ => self.interface_member(x),
                        })
                        .collect();
                    c.push(r("interfaceBody", body));
                }
            }
        }
        r("interfaceDeclaration", c)
    }

    pub(super) fn interface_member(&self, x: Node) -> J {
        let mods = self.mods(x);
        let mut c = Vec::new();
        let inner = match x.kind() {
            "method_declaration" => {
                let split = mods
                    .iter()
                    .position(|&m| {
                        !(is_annotation(m) || CLASS_MODIFIERS.contains(&self.src.text(m)))
                    })
                    .unwrap_or(mods.len());
                c.extend(mods[..split].iter().map(|&m| self.modifier(m)));
                let mut own: Vec<J> = mods[split..]
                    .iter()
                    .map(|&m| {
                        r(
                            "interfaceMethodModifier",
                            vec![if is_annotation(m) {
                                self.annotation(m)
                            } else {
                                self.t(m)
                            }],
                        )
                    })
                    .collect();
                let (tparams, rest) = self.method_header(x, true);
                let common = r("interfaceCommonBodyDeclaration", rest);
                match tparams {
                    Some(tp) => {
                        own.push(tp);
                        own.push(common);
                        r("genericInterfaceMethodDeclaration", own)
                    }
                    None => {
                        own.push(common);
                        r("interfaceMethodDeclaration", own)
                    }
                }
            }
            "constant_declaration" => {
                c.extend(mods.iter().map(|&m| self.modifier(m)));
                let mut d = Vec::new();
                for k in ch(x) {
                    match k.kind() {
                        "modifiers" => {}
                        "variable_declarator" => {
                            let mut cd = Vec::new();
                            for v in ch(k) {
                                match v.kind() {
                                    "dimensions" => self.dims(v, &mut cd),
                                    "=" => cd.push(self.t(v)),
                                    "identifier" | "underscore_pattern" if cd.is_empty() => {
                                        cd.push(self.ident(v))
                                    }
                                    _ => cd.push(self.var_init(v)),
                                }
                            }
                            d.push(r("constantDeclarator", cd));
                        }
                        "," | ";" => d.push(self.t(k)),
                        _ => d.push(self.type_type(k)),
                    }
                }
                r("constDeclaration", d)
            }
            _ => {
                c.extend(mods.iter().map(|&m| self.modifier(m)));
                self.decl(x)
            }
        };
        c.push(r("interfaceMemberDeclaration", vec![inner]));
        r("interfaceBodyDeclaration", c)
    }

    pub(super) fn enum_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "enum" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "super_interfaces" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => {
                    let body = ch(k);
                    let last_const = body.iter().rposition(|b| b.kind() == "enum_constant");
                    let mut consts = Vec::new();
                    for (i, &b) in body.iter().enumerate() {
                        match b.kind() {
                            "enum_constant" => consts.push(self.enum_constant(b)),
                            "," if last_const.is_some_and(|l| i < l) => consts.push(self.t(b)),
                            "enum_body_declarations" | "," | "}" => {
                                if !consts.is_empty() {
                                    c.push(r("enumConstants", std::mem::take(&mut consts)));
                                }
                                if b.kind() == "enum_body_declarations" {
                                    let d = ch(b)
                                        .into_iter()
                                        .map(|x| {
                                            if x.kind() == ";"
                                                && x.parent() == Some(b)
                                                && x.start_byte() == b.start_byte()
                                            {
                                                self.t(x)
                                            } else {
                                                self.class_body_decl(x)
                                            }
                                        })
                                        .collect();
                                    c.push(r("enumBodyDeclarations", d));
                                } else {
                                    c.push(self.t(b));
                                }
                            }
                            _ => c.push(self.t(b)),
                        }
                    }
                }
            }
        }
        r("enumDeclaration", c)
    }

    pub(super) fn enum_constant(&self, n: Node) -> J {
        let mut c = self.annos(n);
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "identifier" => c.push(self.ident(k)),
                "argument_list" => c.push(self.arguments(k)),
                _ => c.push(self.class_body(k)),
            }
        }
        r("enumConstant", c)
    }

    pub(super) fn record_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "record" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "type_parameters" => c.push(self.type_parameters(k)),
                "formal_parameters" => c.push(self.record_header(k)),
                "super_interfaces" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => {
                    let body = ch(k)
                        .into_iter()
                        .map(|x| match x.kind() {
                            "{" | "}" => self.t(x),
                            "compact_constructor_declaration" => {
                                let mut cc: Vec<J> =
                                    self.mods(x).into_iter().map(|m| self.modifier(m)).collect();
                                for y in ch(x) {
                                    match y.kind() {
                                        "modifiers" => {}
                                        "identifier" => cc.push(self.ident(y)),
                                        _ => cc.push(self.block(y)),
                                    }
                                }
                                r("compactConstructorDeclaration", cc)
                            }
                            _ => self.class_body_decl(x),
                        })
                        .collect();
                    c.push(r("recordBody", body));
                }
            }
        }
        r("recordDeclaration", c)
    }

    pub(super) fn record_header(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        if k.len() > 2 {
            let comps = k[1..k.len() - 1]
                .iter()
                .map(|&p| {
                    if p.kind() == "," {
                        return self.t(p);
                    }
                    let mut rc = self.annos(p);
                    let mut dots: Option<usize> = None;
                    for y in ch(p) {
                        match y.kind() {
                            "modifiers" => {}
                            "..." => {
                                dots = Some(rc.len());
                                rc.push(self.t(y));
                            }
                            "identifier" | "underscore_pattern" => rc.push(self.ident(y)),
                            "variable_declarator" => rc.push(self.ident(ch(y)[0])),
                            // The grammar writes the annotations of a varargs before its ellipsis.
                            _ if is_annotation(y) => {
                                let annotation = self.annotation(y);
                                match dots {
                                    Some(at) => {
                                        rc.insert(at, annotation);
                                        dots = Some(at + 1);
                                    }
                                    None => rc.push(annotation),
                                }
                            }
                            _ => rc.push(self.type_type(y)),
                        }
                    }
                    r("recordComponent", rc)
                })
                .collect();
            c.push(r("recordComponentList", comps));
        }
        c.push(self.t(k[k.len() - 1]));
        r("recordHeader", c)
    }

    pub(super) fn annotation_type_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "@interface" => c.extend(self.op(k)),
                "identifier" => c.push(self.ident(k)),
                _ => {
                    let body = ch(k)
                        .into_iter()
                        .map(|x| match x.kind() {
                            "{" | "}" => self.t(x),
                            ";" => r("annotationTypeElementDeclaration", vec![self.t(x)]),
                            _ => self.annotation_element(x),
                        })
                        .collect();
                    c.push(r("annotationTypeBody", body));
                }
            }
        }
        r("annotationTypeDeclaration", c)
    }

    pub(super) fn annotation_element(&self, x: Node) -> J {
        let mut c: Vec<J> = self.mods(x).into_iter().map(|m| self.modifier(m)).collect();
        let k = ch(x);
        let rest = match x.kind() {
            "annotation_type_element_declaration" => {
                let mut ty = None;
                let mut m = Vec::new();
                let mut semi = None;
                let mut i = 0;
                while i < k.len() {
                    let y = k[i];
                    match y.kind() {
                        "modifiers" => {}
                        "(" | ")" => m.push(self.t(y)),
                        ";" => semi = Some(self.t(y)),
                        "dimensions" => self.dims(y, &mut m),
                        "default" => {
                            m.push(r(
                                "defaultValue",
                                vec![self.t(y), self.element_value(k[i + 1])],
                            ));
                            i += 1;
                        }
                        _ if ty.is_none() => ty = Some(self.type_type(y)),
                        _ => m.push(self.ident(y)),
                    }
                    i += 1;
                }
                let mut rest = vec![ty.unwrap()];
                rest.push(r(
                    "annotationMethodOrConstantRest",
                    vec![r("annotationMethodRest", m)],
                ));
                rest.extend(semi);
                rest
            }
            "constant_declaration" => {
                let ty = x.child_by_field_name("type").unwrap();
                vec![
                    self.type_type(ty),
                    r(
                        "annotationMethodOrConstantRest",
                        vec![r("annotationConstantRest", vec![self.declarators(&k)])],
                    ),
                    self.t(k[k.len() - 1]),
                ]
            }
            _ => vec![self.decl(x)],
        };
        c.push(r("annotationTypeElementRest", rest));
        r("annotationTypeElementDeclaration", c)
    }
}
