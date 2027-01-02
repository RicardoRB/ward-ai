//! Parameters and variables.

use super::builder::{B, absent, ch, is_annotation};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

// Formal parameters.
impl B<'_, '_> {
    pub(super) fn formal_parameters(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        let items = &k[1..k.len() - 1];
        if let Some((&head, tail)) = items.split_first() {
            c.push(self.formal_parameter(head));
            if let Some((&comma, rest)) = tail.split_first() {
                c.push(self.t(comma));
                c.push(self.formal_parameter_list(rest));
            }
        }
        c.push(self.t(k[k.len() - 1]));
        r(self.src, "formalParameters", c)
    }

    pub(super) fn formal_parameter_list(&self, items: &[Node]) -> J {
        r(self.src,
            "formalParameterList",
            items
            .iter()
            .map(|&p| {
                if p.kind() == "," {
                    self.t(p)
                } else {
                    self.formal_parameter(p)
                }
            })
            .collect(),
        )
    }

    pub(super) fn formal_parameter(&self, p: Node) -> J {
        if p.kind() == "receiver_parameter" {
            return self.receiver_parameter(p);
        }
        let mut c: Vec<J> = self.mods(p).into_iter().map(|m| self.varmod(m)).collect();
        let mut id = Vec::new();
        let mut dots: Option<usize> = None;
        for y in ch(p) {
            match y.kind() {
                "modifiers" => {}
                "..." => {
                    dots = Some(c.len());
                    c.push(self.t(y));
                }
                // The grammar writes the annotations of a varargs before its ellipsis.
                _ if is_annotation(y) => self.varargs_annotation(y, &mut c, &mut dots),
                "identifier" | "underscore_pattern" if self.names_parameter(p, y, !c.is_empty(), id.is_empty()) => id.push(self.ident(y)),
                "dimensions" => self.dims(y, &mut id),
                "variable_declarator" => self.declarator_names(y, &mut id),
                _ => c.push(self.type_type(y)),
            }
        }
        c.push(r(self.src, "variableDeclaratorId", id));
        r(self.src, "formalParameter", c)
    }

    fn receiver_parameter(&self, p: Node) -> J {
        let mut c = Vec::new();
        let mut annos = Vec::new();
        let mut seen_type = false;
        for y in ch(p) {
            match y.kind() {
                _ if is_annotation(y) && !seen_type => annos.push(self.annotation(y)),
                "identifier" if seen_type => c.push(self.ident(y)),
                "." | "this" => c.push(self.t(y)),
                _ => {
                    seen_type = true;
                    let mut t = std::mem::take(&mut annos);
                    self.type_into(y, &mut t);
                    c.push(r(self.src, "typeType", t));
                }
            }
        }
        r(self.src, "receiverParameter", c)
    }

    fn varargs_annotation(&self, y: Node, c: &mut Vec<J>, dots: &mut Option<usize>) {
        let annotation = self.annotation(y);
        match *dots {
            Some(at) => {
                c.insert(at, annotation);
                *dots = Some(at + 1);
            }
            None => c.push(annotation),
        }
    }

    /// Whether the identifier `y` names the parameter `p`: after a modifier or type, or the first name after its type.
    fn names_parameter(&self, p: Node, y: Node, after_parts: bool, unnamed: bool) -> bool {
        after_parts || p.kind() == "formal_parameter" && unnamed && self.has_type_before(p, y)
    }
}

// Variable declarators and initializers.
impl B<'_, '_> {
    fn declarator_names(&self, y: Node, id: &mut Vec<J>) {
        for v in ch(y) {
            if v.kind() == "dimensions" {
                self.dims(v, id);
            } else {
                id.push(self.ident(v));
            }
        }
    }

    pub(super) fn has_type_before(&self, p: Node, y: Node) -> bool {
        p.child_by_field_name("type")
            .is_some_and(|t| t.end_byte() <= y.start_byte())
    }

    pub(super) fn declarators(&self, k: &[Node]) -> J {
        let mut c = Vec::new();
        let mut started = false;
        for &x in k {
            match x.kind() {
                "variable_declarator" => {
                    started = true;
                    c.push(self.declarator(x));
                }
                "," if started => c.push(self.t(x)),
                _ => {}
            }
        }
        r(self.src, "variableDeclarators", c)
    }

    pub(super) fn declarator(&self, d: Node) -> J {
        let mut id = Vec::new();
        let mut c = Vec::new();
        for v in ch(d) {
            match v.kind() {
                "dimensions" => self.dims(v, &mut id),
                "=" => c.push(self.t(v)),
                _ if c.is_empty() => id.push(self.ident(v)),
                _ => c.push(self.var_init(v)),
            }
        }
        c.insert(0, r(self.src, "variableDeclaratorId", id));
        r(self.src, "variableDeclarator", c)
    }

    pub(super) fn var_init(&self, v: Node) -> J {
        if v.kind() == "array_initializer" {
            r(self.src, "variableInitializer", vec![self.array_initializer(v)])
        } else {
            r(self.src, "variableInitializer", vec![self.ex(v)])
        }
    }

    pub(super) fn array_initializer(&self, n: Node) -> J {
        r(self.src,
            "arrayInitializer",
            ch(n)
            .into_iter()
            .map(|k| {
                if matches!(k.kind(), "{" | "}" | ",") {
                    self.t(k)
                } else {
                    self.var_init(k)
                }
            })
            .collect(),
        )
    }

    /// `localVariableDeclaration` and the `;` after it.
    pub(super) fn local_var(&self, n: Node) -> (J, J) {
        let k = ch(n);
        let mut c: Vec<J> = self.mods(n).into_iter().map(|m| self.varmod(m)).collect();
        let Some(ty) = n.child_by_field_name("type") else {
            return (absent(self.src), absent(self.src));
        };
        let decls: Vec<Node> = k
            .iter()
            .copied()
            .filter(|x| x.kind() == "variable_declarator")
            .collect();
        if self.src.text(ty) == "var" && decls.len() == 1 {
            c.push(self.t(ty));
            for v in ch(decls[0]) {
                match v.kind() {
                    "=" => c.push(self.t(v)),
                    "identifier" | "underscore_pattern" if c.len() == 1 + self.mods(n).len() => {
                        c.push(self.ident(v))
                    }
                    _ => c.push(self.ex(v)),
                }
            }
        } else {
            c.push(self.type_type(ty));
            c.push(self.declarators(&k));
        }
        (r(self.src, "localVariableDeclaration", c), self.t(k[k.len() - 1]))
    }
}
