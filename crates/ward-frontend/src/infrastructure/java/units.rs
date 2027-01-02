//! The compilation unit: package, imports, modules and type declarations.

use super::builder::{B, absent, ch, is_annotation, is_decl};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn program(&self, root: Node) -> J {
        let k = ch(root);
        let eof = J::T(self.src.eof());
        if k.iter().any(|n| n.kind() == "module_declaration") {
            return r(self.src, "compilationunit", vec![r(self.src, "modularCompulationUnit", self.modular_items(&k)), eof]);
        }
        let compact = k.iter().any(|n| {
            !(is_decl(*n) || matches!(n.kind(), "package_declaration" | "import_declaration" | ";"))
        });
        let mut c: Vec<J> = k.into_iter().map(|n| self.unit_item(n)).collect();
        c.push(eof);
        r(self.src,
            if compact {
                "compactCompilationUnit"
            } else {
                "compilationunit"
            },
            c,
        )
    }

    fn modular_items(&self, k: &[Node]) -> Vec<J> {
        k.iter()
            .map(|n| {
                if n.kind() == "import_declaration" {
                    self.import(*n)
                } else {
                    self.module(*n)
                }
            })
            .collect()
    }

    fn unit_item(&self, n: Node) -> J {
        match n.kind() {
            "package_declaration" => self.package_declaration(n),
            "import_declaration" => self.import(n),
            ";" => self.t(n),
            _ if is_decl(n) => self.type_declaration(n),
            "local_variable_declaration" => self.top_level_field(n),
            _ => self.class_body_decl(n),
        }
    }

    fn package_declaration(&self, n: Node) -> J {
        let p = ch(n)
            .into_iter()
            .map(|x| match x.kind() {
                "package" | ";" => self.t(x),
                _ if is_annotation(x) => self.annotation(x),
                _ => self.qualified_name(x),
            })
            .collect();
        r(self.src, "packageDeclaration", p)
    }

    /// A field written at the top of a compact unit.
    fn top_level_field(&self, n: Node) -> J {
        let k = ch(n);
        let mut c: Vec<J> = self.mods(n).into_iter().map(|m| self.modifier(m)).collect();
        let Some(ty) = n.child_by_field_name("type") else {
            return absent(self.src);
        };
        let field = r(self.src,
            "fieldDeclaration",
            vec![
                self.type_type(ty),
                self.declarators(&k),
                self.t(k[k.len() - 1]),
            ],
        );
        c.push(r(self.src, "memberDeclaration", vec![field]));
        r(self.src, "classBodyDeclaration", c)
    }

    pub(super) fn import(&self, n: Node) -> J {
        let k = ch(n);
        if let Some(&name) = k.iter().find(|x| x.kind() == "scoped_identifier") {
            let mut segs = Vec::new();
            self.segs(name, &mut segs);
            if segs.len() > 1 && segs[1].dot.is_none() && self.src.text(segs[0].id) == "module" {
                let mut c = vec![
                    self.t(k[0]),
                    self.tk("'module'", segs[0].id.start_byte(), segs[0].id.end_byte()),
                ];
                let mut q = Vec::new();
                for s in &segs[1..] {
                    if let Some(d) = s.dot {
                        q.push(self.t(d));
                    }
                    q.push(self.ident(s.id));
                }
                c.push(r(self.src, "qualifiedName", q));
                c.extend(k[2..].iter().map(|&x| self.t(x)));
                return r(self.src, "importDeclaration", c);
            }
        }
        let c = k
            .into_iter()
            .map(|x| match x.kind() {
                "identifier" | "scoped_identifier" => self.qualified_name(x),
                _ => self.t(x),
            })
            .collect();
        r(self.src, "importDeclaration", c)
    }

    pub(super) fn module(&self, n: Node) -> J {
        let mut c = Vec::new();
        for x in ch(n) {
            match x.kind() {
                "module_body" => {
                    for d in ch(x) {
                        // tree-sitter-java puts the concrete directive in the body; `module_directive`
                        // is only its supertype.
                        if d.kind().ends_with("module_directive") {
                            let inner = if d.kind() == "module_directive" { ch(d)[0] } else { d };
                            let dc = ch(inner)
                                .into_iter()
                                .map(|y| match y.kind() {
                                    "identifier" | "scoped_identifier" => self.qualified_name(y),
                                    "requires_modifier" => r(self.src, "requiresModifier", vec![self.t(y)]),
                                    _ => self.t(y),
                                })
                                .collect();
                            c.push(r(self.src, "moduleDirective", dc));
                        } else {
                            c.push(self.t(d));
                        }
                    }
                }
                "identifier" | "scoped_identifier" => c.push(self.qualified_name(x)),
                _ if is_annotation(x) => c.push(self.annotation(x)),
                _ => c.push(self.t(x)),
            }
        }
        r(self.src, "moduleDeclaration", c)
    }

    pub(super) fn type_declaration(&self, n: Node) -> J {
        let mut c: Vec<J> = self.mods(n).into_iter().map(|m| self.coim(m)).collect();
        c.push(self.decl(n));
        r(self.src, "typeDeclaration", c)
    }

    /// The declaration rule of a type declaration, without its modifiers.
    pub(super) fn decl(&self, n: Node) -> J {
        match n.kind() {
            "class_declaration" => self.class_decl(n),
            "interface_declaration" => self.interface_decl(n),
            "enum_declaration" => self.enum_decl(n),
            "record_declaration" => self.record_decl(n),
            _ => self.annotation_type_decl(n),
        }
    }
}
