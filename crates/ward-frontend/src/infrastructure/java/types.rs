//! Names and types.

use super::builder::{B, Seg, ch, is_annotation};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

// Names and types.
impl B<'_, '_> {
    pub(super) fn segs<'t>(&self, n: Node<'t>, out: &mut Vec<Seg<'t>>) {
        match n.kind() {
            "scoped_identifier" | "scoped_type_identifier" | "field_access" => {
                let k = ch(n);
                self.segs(k[0], out);
                let mut annos = Vec::new();
                let mut dot = None;
                for &c in &k[1..k.len() - 1] {
                    if c.kind() == "ERROR" {
                        out.push(Seg {
                            dot: dot.take(),
                            annos: Vec::new(),
                            id: ch(c)[0],
                            targs: None,
                        });
                    } else if c.kind() == "." {
                        dot = Some(c);
                    } else if is_annotation(c) {
                        annos.push(c);
                    }
                }
                out.push(Seg {
                    dot,
                    annos,
                    id: k[k.len() - 1],
                    targs: None,
                });
            }
            "generic_type" => {
                let k = ch(n);
                self.segs(k[0], out);
                if let Some(last) = out.last_mut() {
                    last.targs = Some(k[1]);
                }
            }
            // tree-sitter-java 0.23.5 has no `import module`: `module java.base` is an ERROR inside.
            "ERROR" => self.segs(ch(n)[0], out),
            _ => out.push(Seg {
                dot: None,
                annos: Vec::new(),
                id: n,
                targs: None,
            }),
        }
    }

    pub(super) fn qualified_name(&self, n: Node) -> J {
        let mut segs = Vec::new();
        self.segs(n, &mut segs);
        let mut c = Vec::new();
        for s in segs {
            if let Some(d) = s.dot {
                c.push(self.t(d));
            }
            c.push(self.ident(s.id));
        }
        r(self.src, "qualifiedName", c)
    }

    // --- types -----------------------------------------------------------------------------

    pub(super) fn class_type(&self, n: Node) -> J {
        let mut segs = Vec::new();
        self.segs(n, &mut segs);
        let k = segs.len() - 1;
        let g = segs.iter().position(|s| s.targs.is_some()).unwrap_or(k);
        let a = segs
            .iter()
            .skip(1)
            .position(|s| !s.annos.is_empty())
            .map_or(k, |i| i + 1);
        let m = g.min(a).min(k);
        let mut c = Vec::new();
        if m > 0 {
            let mut pkg = Vec::new();
            for s in &segs[..m] {
                if let Some(d) = s.dot {
                    pkg.push(self.t(d));
                }
                pkg.push(self.ident(s.id));
            }
            c.push(r(self.src, "packageName", pkg));
        }
        for (i, s) in segs.iter().enumerate().skip(m) {
            if i > 0
                && let Some(d) = s.dot
            {
                c.push(self.t(d));
            }
            for &an in &s.annos {
                c.push(self.annotation(an));
            }
            c.push(r(self.src, "typeIdentifier", vec![self.t(s.id)]));
            if let Some(ta) = s.targs {
                c.push(self.type_arguments(ta));
            }
        }
        r(self.src, "classType", c)
    }

    pub(super) fn type_type(&self, n: Node) -> J {
        let mut c = Vec::new();
        self.type_into(n, &mut c);
        r(self.src, "typeType", c)
    }

    pub(super) fn type_into(&self, n: Node, c: &mut Vec<J>) {
        match n.kind() {
            "annotated_type" => {
                for k in ch(n) {
                    if is_annotation(k) {
                        c.push(self.annotation(k));
                    } else {
                        self.type_into(k, c);
                    }
                }
            }
            "array_type" => {
                if let Some(element) = n.child_by_field_name("element") {
                    self.type_into(element, c);
                }
                if let Some(dimensions) = n.child_by_field_name("dimensions") {
                    self.dims(dimensions, c);
                }
            }
            "integral_type" | "floating_point_type" | "boolean_type" => {
                c.push(r(self.src, "primitiveType", vec![self.t(n)]))
            }
            "void_type" => c.push(self.t(n)),
            _ => c.push(r(self.src, "classOrInterfaceType", vec![self.class_type(n)])),
        }
    }

    pub(super) fn dims(&self, n: Node, c: &mut Vec<J>) {
        for k in ch(n) {
            c.push(if is_annotation(k) {
                self.annotation(k)
            } else {
                self.t(k)
            });
        }
    }

    pub(super) fn type_or_void(&self, n: Node) -> J {
        if n.kind() == "void_type" {
            r(self.src, "typeTypeOrVoid", vec![self.t(n)])
        } else {
            r(self.src, "typeTypeOrVoid", vec![self.type_type(n)])
        }
    }
}

// Type arguments and type parameters.
impl B<'_, '_> {
    pub(super) fn type_arguments(&self, n: Node) -> J {
        let c = ch(n)
            .into_iter()
            .map(|k| match k.kind() {
                "<" | ">" | "," => self.t(k),
                "wildcard" => r(self.src, "typeArgument", self.wildcard(k)),
                _ => r(self.src, "typeArgument", vec![self.type_type(k)]),
            })
            .collect();
        r(self.src, "typeArguments", c)
    }

    pub(super) fn wildcard(&self, n: Node) -> Vec<J> {
        ch(n)
            .into_iter()
            .map(|k| match k.kind() {
                "?" | "extends" | "super" => self.t(k),
                _ if is_annotation(k) => self.annotation(k),
                _ => self.type_type(k),
            })
            .collect()
    }

    pub(super) fn type_list(&self, n: Node) -> J {
        r(self.src,
            "typeList",
            ch(n)
            .into_iter()
            .map(|k| {
                if k.kind() == "," {
                    self.t(k)
                } else {
                    self.type_type(k)
                }
            })
            .collect(),
        )
    }

    pub(super) fn non_wildcard(&self, ta: Node) -> J {
        let k = ch(ta);
        let inner: Vec<J> = k[1..k.len() - 1]
            .iter()
            .map(|&x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    self.type_type(x)
                }
            })
            .collect();
        r(self.src,
            "nonWildcardTypeArguments",
            vec![self.t(k[0]), r(self.src, "typeList", inner), self.t(k[k.len() - 1])],
        )
    }

    pub(super) fn type_parameters(&self, n: Node) -> J {
        let c = ch(n)
            .into_iter()
            .map(|k| {
                if k.kind() == "type_parameter" {
                    self.type_parameter(k)
                } else {
                    self.t(k)
                }
            })
            .collect();
        r(self.src, "typeParameters", c)
    }

    pub(super) fn type_parameter(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            if is_annotation(k) {
                c.push(self.annotation(k));
            } else if k.kind() == "type_bound" {
                let mut bound = Vec::new();
                for b in ch(k) {
                    match b.kind() {
                        "extends" => c.push(self.t(b)),
                        "&" => bound.push(self.t(b)),
                        "annotated_type" if bound.is_empty() => {
                            let parts = ch(b);
                            for &p in &parts[..parts.len() - 1] {
                                c.push(self.annotation(p));
                            }
                            bound.push(self.type_type(parts[parts.len() - 1]));
                        }
                        _ => bound.push(self.type_type(b)),
                    }
                }
                c.push(r(self.src, "typeBound", bound));
            } else {
                c.push(self.ident(k));
            }
        }
        r(self.src, "typeParameter", c)
    }
}
