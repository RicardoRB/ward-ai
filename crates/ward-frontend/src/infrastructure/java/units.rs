//! The compilation unit: package, imports, modules and type declarations.

use super::builder::{B, ch, is_annotation, is_decl};
use super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn program(&self, root: Node) -> J {
        let k = ch(root);
        let eof = J::T(self.eof());
        if k.iter().any(|n| n.kind() == "module_declaration") {
            let mut c: Vec<J> = Vec::new();
            for n in &k {
                c.push(if n.kind() == "import_declaration" {
                    self.import(*n)
                } else {
                    self.module(*n)
                });
            }
            return r("compilationunit", vec![r("modularCompulationUnit", c), eof]);
        }
        let compact = k.iter().any(|n| {
            !(is_decl(*n) || matches!(n.kind(), "package_declaration" | "import_declaration" | ";"))
        });
        let mut c = Vec::new();
        for n in k {
            c.push(match n.kind() {
                "package_declaration" => {
                    let mut p = Vec::new();
                    for x in ch(n) {
                        p.push(match x.kind() {
                            "package" | ";" => self.t(x),
                            _ if is_annotation(x) => self.annotation(x),
                            _ => self.qualified_name(x),
                        });
                    }
                    r("packageDeclaration", p)
                }
                "import_declaration" => self.import(n),
                ";" => self.t(n),
                _ if is_decl(n) => self.type_declaration(n),
                "local_variable_declaration" => {
                    let k = ch(n);
                    let mut c: Vec<J> =
                        self.mods(n).into_iter().map(|m| self.modifier(m)).collect();
                    let ty = n.child_by_field_name("type").unwrap();
                    let field = r(
                        "fieldDeclaration",
                        vec![
                            self.type_type(ty),
                            self.declarators(&k),
                            self.t(k[k.len() - 1]),
                        ],
                    );
                    c.push(r("memberDeclaration", vec![field]));
                    r("classBodyDeclaration", c)
                }
                _ => self.class_body_decl(n),
            });
        }
        c.push(eof);
        r(
            if compact {
                "compactCompilationUnit"
            } else {
                "compilationunit"
            },
            c,
        )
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
                c.push(r("qualifiedName", q));
                c.extend(k[2..].iter().map(|&x| self.t(x)));
                return r("importDeclaration", c);
            }
        }
        let c = k
            .into_iter()
            .map(|x| match x.kind() {
                "identifier" | "scoped_identifier" => self.qualified_name(x),
                _ => self.t(x),
            })
            .collect();
        r("importDeclaration", c)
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
                                    "requires_modifier" => r("requiresModifier", vec![self.t(y)]),
                                    _ => self.t(y),
                                })
                                .collect();
                            c.push(r("moduleDirective", dc));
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
        r("moduleDeclaration", c)
    }

    pub(super) fn type_declaration(&self, n: Node) -> J {
        let mut c: Vec<J> = self.mods(n).into_iter().map(|m| self.coim(m)).collect();
        c.push(self.decl(n));
        r("typeDeclaration", c)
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
