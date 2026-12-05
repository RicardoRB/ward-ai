//! Annotations and modifiers.

use super::builder::{B, MODIFIER_ONLY, ch, is_annotation};
use crate::infrastructure::antlr_tree::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn annotation(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0]), self.qualified_name(k[1])];
        if let Some(&args) = k.get(2) {
            let inner = ch(args)
                .into_iter()
                .map(|a| match a.kind() {
                    "(" | ")" | "," => self.t(a),
                    "element_value_pair" => {
                        let p = ch(a);
                        r(
                            "annotationFieldValue",
                            vec![self.ident(p[0]), self.t(p[1]), self.annotation_value(p[2])],
                        )
                    }
                    _ => r("annotationFieldValue", vec![self.annotation_value(a)]),
                })
                .collect();
            c.push(r("annotationFieldValues", inner));
        }
        r("annotation", c)
    }

    pub(super) fn annotation_value(&self, n: Node) -> J {
        match n.kind() {
            "element_value_array_initializer" => r(
                "annotationValue",
                ch(n)
                    .into_iter()
                    .map(|k| {
                        if matches!(k.kind(), "{" | "}" | ",") {
                            self.t(k)
                        } else {
                            self.annotation_value(k)
                        }
                    })
                    .collect(),
            ),
            _ if is_annotation(n) => r("annotationValue", vec![self.annotation(n)]),
            _ => r("annotationValue", vec![self.ex(n)]),
        }
    }

    pub(super) fn element_value(&self, n: Node) -> J {
        match n.kind() {
            "element_value_array_initializer" => r(
                "elementValue",
                vec![r(
                    "elementValueArrayInitializer",
                    ch(n)
                        .into_iter()
                        .map(|k| {
                            if matches!(k.kind(), "{" | "}" | ",") {
                                self.t(k)
                            } else {
                                self.element_value(k)
                            }
                        })
                        .collect(),
                )],
            ),
            _ if is_annotation(n) => r("elementValue", vec![self.annotation(n)]),
            _ => r("elementValue", vec![self.ex(n)]),
        }
    }

    pub(super) fn mods<'t>(&self, n: Node<'t>) -> Vec<Node<'t>> {
        ch(n)
            .into_iter()
            .find(|k| k.kind() == "modifiers")
            .map(ch)
            .unwrap_or_default()
    }

    pub(super) fn coim(&self, m: Node) -> J {
        r(
            "classOrInterfaceModifier",
            vec![if is_annotation(m) {
                self.annotation(m)
            } else {
                self.t(m)
            }],
        )
    }

    pub(super) fn modifier(&self, m: Node) -> J {
        if MODIFIER_ONLY.contains(&self.src.text(m)) {
            r("modifier", vec![self.t(m)])
        } else {
            r("modifier", vec![self.coim(m)])
        }
    }

    pub(super) fn varmod(&self, m: Node) -> J {
        r(
            "variableModifier",
            vec![if is_annotation(m) {
                self.annotation(m)
            } else {
                self.t(m)
            }],
        )
    }

    pub(super) fn annos(&self, n: Node) -> Vec<J> {
        self.mods(n)
            .into_iter()
            .map(|m| {
                if is_annotation(m) {
                    self.annotation(m)
                } else {
                    self.t(m)
                }
            })
            .collect()
    }
}
