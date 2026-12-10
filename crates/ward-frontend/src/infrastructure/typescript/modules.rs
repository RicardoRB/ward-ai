//! Imports, exports, and the declarations of classes, interfaces, enums, type aliases and
//! namespaces.

use super::builder::{B, ch, field};
use super::node::{J, r};
use tree_sitter::Node;

fn statement(inner: J) -> J {
    r("statement", vec![inner])
}

impl B<'_, '_> {
    pub(super) fn import_statement(&self, n: Node) -> J {
        let parts = ch(n);
        if let Some(req) = parts.iter().find(|c| c.kind() == "import_require_clause") {
            return self.import_equals(n, *req);
        }
        let mut block = Vec::new();
        let mut source = None;
        for c in &parts {
            match c.kind() {
                "type" | "typeof" => block.push(r("typeOnlyModifier", vec![self.lit(*c)])),
                "import_clause" => block.extend(self.import_clause(*c)),
                "from" => {
                    source = Some(*c);
                }
                "import_attribute" => {}
                _ => {}
            }
        }
        let src = field(n, "source");
        match source {
            Some(from) => {
                let mut f = vec![self.lit(from)];
                if let Some(s) = src {
                    f.push(self.t(s));
                }
                block.push(r("importFrom", f));
            }
            None => {
                if let Some(s) = src {
                    block.push(self.t(s));
                }
            }
        }
        if let Some(attrs) = parts.iter().find(|c| c.kind() == "import_attribute") {
            block.push(self.import_attributes(*attrs));
        }
        block.push(self.eos(n));
        let import = parts[0];
        r(
            "importStatement",
            vec![self.lit(import), r("importFromBlock", block)],
        )
    }

    fn import_equals(&self, n: Node, clause: Node) -> J {
        let mut children = vec![self.lit(ch(n)[0])];
        for c in ch(clause) {
            match c.kind() {
                "=" | "require" | "(" | ")" => children.push(self.lit(c)),
                "string" => children.push(self.t(c)),
                "identifier" if children.len() == 1 => children.push(self.identifier(c)),
                "nested_identifier" | "identifier" => children.push(self.namespace_name(c)),
                _ => {}
            }
        }
        children.push(self.eos(n));
        r("importEqualsDeclaration", children)
    }

    fn import_attributes(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "with" | "assert" => children.push(self.lit(c)),
                "object" => {
                    for p in ch(c) {
                        match p.kind() {
                            "{" | "}" | "," => children.push(self.lit(p)),
                            "pair" => {
                                let mut a = Vec::new();
                                for q in ch(p) {
                                    match q.kind() {
                                        ":" => a.push(self.lit(q)),
                                        "string" if field(p, "value") == Some(q) => {
                                            a.push(self.t(q))
                                        }
                                        _ if field(p, "key") == Some(q) => {
                                            a.push(self.module_export_name(q));
                                        }
                                        _ => {}
                                    }
                                }
                                children.push(r("importAttribute", a));
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        r("importAttributes", children)
    }

    fn import_clause(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut out = Vec::new();
        let default = parts.first().filter(|c| c.kind() == "identifier").copied();
        let comma = parts.iter().find(|c| c.kind() == ",").copied();
        match (default, comma) {
            (Some(d), Some(c)) => out.push(r(
                "importDefault",
                vec![r("aliasName", vec![self.identifier_name(d)]), self.lit(c)],
            )),
            (Some(d), None) => {
                out.push(r("importNamespace", vec![self.identifier_name(d)]));
            }
            _ => {}
        }
        for c in &parts {
            match c.kind() {
                "namespace_import" => {
                    let mut ns = Vec::new();
                    for p in ch(*c) {
                        match p.kind() {
                            "*" | "as" => ns.push(self.lit(p)),
                            _ => ns.push(self.identifier_name(p)),
                        }
                    }
                    out.push(r("importNamespace", ns));
                }
                "named_imports" => out.push(self.module_items(*c, "importModuleItems")),
                _ => {}
            }
        }
        out
    }

    /// `importModuleItems` or `exportModuleItems`.
    fn module_items(&self, n: Node, kind: &'static str) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "{" | "}" | "," => children.push(self.lit(c)),
                "import_specifier" => children.push(self.alias_name(c, "importAliasName", true)),
                "export_specifier" => children.push(self.alias_name(c, "exportAliasName", false)),
                _ => {}
            }
        }
        r(kind, children)
    }

    fn alias_name(&self, n: Node, kind: &'static str, import: bool) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "type" | "typeof" => children.push(r("typeOnlyModifier", vec![self.lit(c)])),
                "as" => children.push(self.lit(c)),
                _ if field(n, "name") == Some(c) => children.push(self.module_export_name(c)),
                _ if field(n, "alias") == Some(c) => {
                    if import {
                        children.push(r("importedBinding", vec![self.t(c)]));
                    } else {
                        children.push(self.module_export_name(c));
                    }
                }
                _ => {}
            }
        }
        r(kind, children)
    }

    fn module_export_name(&self, n: Node) -> J {
        if n.kind() == "string" {
            r("moduleExportName", vec![self.t(n)])
        } else {
            r("moduleExportName", vec![self.identifier_name(n)])
        }
    }

    /// An `export` statement inside a block or namespace, or one that `sourceElement` does not
    /// take apart.
    pub(super) fn export_statement(&self, n: Node) -> J {
        let parts = ch(n);
        let export = parts.iter().find(|c| c.kind() == "export").copied();
        let decorators: Vec<Node> = parts
            .iter()
            .filter(|c| c.kind() == "decorator")
            .copied()
            .collect();
        let declaration = field(n, "declaration");
        let default = parts.iter().find(|c| c.kind() == "default").copied();
        if let Some(decl) = declaration {
            return self.export_declaration(n, export, default, decl, &decorators);
        }
        let mut children = Vec::new();
        if !self.ts() && !decorators.is_empty() {
            children.push(r(
                "decoratorList",
                decorators.iter().map(|d| self.decorator(*d)).collect(),
            ));
        }
        if let Some(e) = export {
            children.push(self.lit(e));
        }
        if let Some(eq) = parts.iter().find(|c| c.kind() == "=") {
            // `export = x`.
            children.push(self.lit(*eq));
            if let Some(v) = parts.iter().rev().find(|c| c.is_named()) {
                children.push(self.expr(*v));
            }
            children.push(self.eos(n));
            return statement(r("exportStatement", children));
        }
        if let Some(d) = default {
            children.push(self.lit(d));
            if let Some(v) = field(n, "value") {
                children.push(self.expr(v));
            }
            children.push(self.eos(n));
            return statement(r("exportStatement", children));
        }
        // `export { a }`, `export * from "m"`, `export type { T }`.
        for c in &parts {
            if c.kind() == "type" {
                children.push(r("typeOnlyModifier", vec![self.lit(*c)]));
            }
        }
        if let Some(at) = self.masked_type_before_star(export, &parts) {
            children.push(r("typeOnlyModifier", vec![self.tk("'type'", at, at + 4)]));
        }
        let mut block = Vec::new();
        let mut from = None;
        for c in &parts {
            match c.kind() {
                "*" => {
                    let mut ns = vec![self.lit(*c)];
                    if let Some(sib) = c.next_sibling().filter(|s| s.kind() == "as") {
                        ns.push(self.lit(sib));
                        if let Some(name) = sib.next_sibling() {
                            ns.push(self.identifier_name(name));
                        }
                    }
                    block.push(r("importNamespace", ns));
                }
                "namespace_export" => {
                    let mut ns = Vec::new();
                    for p in ch(*c) {
                        match p.kind() {
                            "*" | "as" => ns.push(self.lit(p)),
                            _ => ns.push(self.identifier_name(p)),
                        }
                    }
                    block.push(r("importNamespace", ns));
                }
                "export_clause" => block.push(self.module_items(*c, "exportModuleItems")),
                "from" => from = Some(*c),
                _ => {}
            }
        }
        if let Some(f) = from {
            let mut imp = vec![self.lit(f)];
            if let Some(s) = field(n, "source") {
                imp.push(self.t(s));
            }
            block.push(r("importFrom", imp));
        }
        if let Some(attrs) = parts.iter().find(|c| c.kind() == "import_attribute") {
            block.push(self.import_attributes(*attrs));
        }
        block.push(self.eos(n));
        children.push(r("exportFromBlock", block));
        children.push(self.eos_at(n.end_byte()));
        statement(r("exportStatement", children))
    }

    /// The offset of the `type` of `export type *`, which the parser read as spaces (see
    /// `mask_export_type_star`).
    fn masked_type_before_star(&self, export: Option<Node>, parts: &[Node]) -> Option<usize> {
        let export = export?;
        let star = parts
            .iter()
            .find(|c| matches!(c.kind(), "*" | "namespace_export"))?;
        let gap = self.src.text.get(export.end_byte()..star.start_byte())?;
        (gap.trim() == "type").then(|| export.end_byte() + gap.find("type").unwrap_or(0))
    }

    fn export_declaration(
        &self,
        n: Node,
        export: Option<Node>,
        default: Option<Node>,
        decl: Node,
        decorators: &[Node],
    ) -> J {
        let mut children = Vec::new();
        if self.ts() {
            // Decorators before `export` belong to the class.
            if !decorators.is_empty()
                && matches!(
                    decl.kind(),
                    "class_declaration" | "abstract_class_declaration"
                )
            {
                let mut prefix: Vec<Node> = decorators.to_vec();
                let _ = &mut prefix;
                return statement(self.class_declaration_with(decl, decorators, export, default));
            }
            match decl.kind() {
                "interface_declaration" => {
                    if let Some(d) = default {
                        children.extend(export.map(|e| self.lit(e)));
                        children.push(self.lit(d));
                        children.push(self.interface_declaration(decl, None));
                        return statement(r("exportStatement", children));
                    }
                    return statement(self.interface_declaration(decl, export));
                }
                // `classDeclaration` takes `Export Default?` itself and comes before
                // `exportStatement` in `statement`, so ANTLR reads `export default class` as one.
                "class_declaration" | "abstract_class_declaration" if default.is_some() => {
                    return statement(self.class_declaration_with(decl, &[], export, default));
                }
                "type_alias_declaration" => return statement(self.type_alias(decl, export)),
                "enum_declaration" | "internal_module" | "module" | "ambient_declaration" => {
                    let mut v = Vec::new();
                    v.extend(export.map(|e| self.lit(e)));
                    v.push(self.statement(decl));
                    return r("statement", v);
                }
                _ => {}
            }
        } else if !decorators.is_empty() {
            children.push(r(
                "decoratorList",
                decorators.iter().map(|d| self.decorator(*d)).collect(),
            ));
        }
        children.extend(export.map(|e| self.lit(e)));
        if let Some(d) = default {
            children.push(self.lit(d));
        }
        let declaration = match decl.kind() {
            "lexical_declaration" | "variable_declaration" => self.variable_statement(decl, None),
            "class_declaration" | "abstract_class_declaration" => self.class_declaration(decl, &[]),
            _ => self.function_declaration(decl, false),
        };
        children.push(r("declaration", vec![declaration]));
        children.push(self.eos_at(n.end_byte()));
        statement(r("exportStatement", children))
    }

    /// `typeAliasDeclaration`: `Export? 'type' identifier typeParameters? '=' type_ eos`.
    pub(super) fn type_alias(&self, n: Node, export: Option<Node>) -> J {
        let mut children = Vec::new();
        children.extend(export.map(|e| self.lit(e)));
        for c in ch(n) {
            match c.kind() {
                "type" | "=" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                ";" => {}
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ if field(n, "value") == Some(c) => children.push(self.type_(c)),
                _ => {}
            }
        }
        children.push(self.eos(n));
        r("typeAliasDeclaration", children)
    }

    /// `interfaceDeclaration`.
    pub(super) fn interface_declaration(&self, n: Node, export: Option<Node>) -> J {
        let mut children = Vec::new();
        children.extend(export.map(|e| self.lit(e)));
        for c in ch(n) {
            match c.kind() {
                "declare" | "interface" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "extends_type_clause" => {
                    let mut ext = Vec::new();
                    let mut list = Vec::new();
                    for p in ch(c) {
                        match p.kind() {
                            "extends" => ext.push(self.lit(p)),
                            "," => list.push(self.lit(p)),
                            _ => list.push(self.type_reference(p)),
                        }
                    }
                    ext.push(r("classOrInterfaceTypeList", list));
                    children.push(r("interfaceExtendsClause", ext));
                }
                "interface_body" | "object_type" => children.push(self.object_type(c)),
                ";" => children.push(self.lit(c)),
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r("interfaceDeclaration", children)
    }

    /// `enumDeclaration`: `Declare? Const? Enum identifier '{' enumBody? '}'`.
    pub(super) fn enum_declaration(&self, n: Node, prefix: &[J]) -> J {
        let _ = prefix;
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "declare" | "const" | "enum" => children.push(self.lit(c)),
                "enum_body" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    let inner = &parts[1..parts.len() - 1];
                    if !inner.is_empty() {
                        let mut list = Vec::new();
                        let mut trailing = None;
                        for (i, p) in inner.iter().enumerate() {
                            if p.kind() == "," {
                                if i == inner.len() - 1 {
                                    trailing = Some(self.lit(*p));
                                } else {
                                    list.push(self.lit(*p));
                                }
                            } else {
                                list.push(self.enum_member(*p));
                            }
                        }
                        let mut body = vec![r("enumMemberList", list)];
                        body.extend(trailing);
                        children.push(r("enumBody", body));
                    }
                    children.push(self.lit(parts[parts.len() - 1]));
                }
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r("enumDeclaration", children)
    }

    fn enum_member(&self, n: Node) -> J {
        if n.kind() == "enum_assignment" {
            let mut children = Vec::new();
            for c in ch(n) {
                match c.kind() {
                    "=" => children.push(self.lit(c)),
                    _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                    _ if field(n, "value") == Some(c) => children.push(self.expr(c)),
                    _ => {}
                }
            }
            r("enumMember", children)
        } else {
            r("enumMember", vec![self.property_name(n)])
        }
    }

    /// `namespaceDeclaration`.
    pub(super) fn namespace(&self, n: Node, declare: Option<Node>) -> J {
        let mut children = Vec::new();
        children.extend(declare.map(|d| self.lit(d)));
        for c in ch(n) {
            match c.kind() {
                "namespace" | "module" | "global" => children.push(self.lit(c)),
                "string" => children.push(self.t(c)),
                "statement_block" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    let inner = &parts[1..parts.len() - 1];
                    if !inner.is_empty() {
                        children.push(self.statement_list(inner));
                    }
                    children.push(self.lit(parts[parts.len() - 1]));
                }
                _ if field(n, "name") == Some(c) => children.push(self.namespace_name(c)),
                _ => {}
            }
        }
        r("namespaceDeclaration", children)
    }

    /// `declare ...`.
    pub(super) fn ambient(&self, n: Node) -> J {
        let parts = ch(n);
        let declare = parts[0];
        let Some(inner) = parts.get(1).copied() else {
            return statement(self.lit(declare));
        };
        match inner.kind() {
            "lexical_declaration" | "variable_declaration" => {
                statement(self.variable_statement(inner, Some(declare)))
            }
            "function_signature" | "function_declaration" => {
                let mut f = self.function_declaration(inner, true);
                if let J::R(_, children) = &mut f {
                    children.insert(0, self.lit(declare));
                }
                statement(f)
            }
            "class_declaration" | "abstract_class_declaration" => {
                statement(self.class_declaration_declared(inner, declare))
            }
            "module" | "internal_module" => statement(self.namespace(inner, Some(declare))),
            "global" => statement(self.global_namespace(n)),
            "interface_declaration" => {
                let mut i = self.interface_declaration(inner, None);
                if let J::R(_, children) = &mut i {
                    children.insert(0, self.lit(declare));
                }
                statement(i)
            }
            "enum_declaration" => {
                let mut e = self.enum_declaration(inner, &[]);
                if let J::R(_, children) = &mut e {
                    children.insert(0, self.lit(declare));
                }
                statement(e)
            }
            "type_alias_declaration" => {
                let mut alias = self.type_alias(inner, None);
                if let J::R(_, children) = &mut alias {
                    children.insert(0, self.lit(declare));
                }
                statement(alias)
            }
            _ => statement(self.lit(declare)),
        }
    }

    fn global_namespace(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "declare" | "global" => children.push(self.lit(c)),
                "statement_block" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    let inner = &parts[1..parts.len() - 1];
                    if !inner.is_empty() {
                        children.push(self.statement_list(inner));
                    }
                    children.push(self.lit(parts[parts.len() - 1]));
                }
                _ => {}
            }
        }
        r("namespaceDeclaration", children)
    }

    /// `decorator`.
    pub(super) fn decorator(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        if let Some(e) = parts.get(1) {
            children.push(self.decorator_expression(*e));
        }
        r("decorator", children)
    }

    fn decorator_expression(&self, n: Node) -> J {
        if n.kind() == "call_expression" {
            let mut children = Vec::new();
            if let Some(f) = field(n, "function") {
                children.push(self.decorator_member(f));
            }
            if let Some(t) = field(n, "type_arguments") {
                children.push(self.type_arguments(t));
            }
            if let Some(a) = field(n, "arguments") {
                children.push(self.arguments(a, None));
            }
            return r("decoratorCallExpression", children);
        }
        self.decorator_member(n)
    }

    fn decorator_member(&self, n: Node) -> J {
        match n.kind() {
            "member_expression" => {
                let mut children = Vec::new();
                for c in ch(n) {
                    match c.kind() {
                        "." => children.push(self.lit(c)),
                        _ if field(n, "object") == Some(c) => {
                            children.push(self.decorator_member(c))
                        }
                        _ => children.push(self.identifier_name(c)),
                    }
                }
                r("decoratorMemberExpression", children)
            }
            "parenthesized_expression" => {
                let mut children = Vec::new();
                for c in ch(n) {
                    if c.is_named() {
                        children.push(self.expr(c));
                    } else {
                        children.push(self.lit(c));
                    }
                }
                r("decoratorMemberExpression", children)
            }
            _ => r("decoratorMemberExpression", vec![self.identifier(n)]),
        }
    }
}
