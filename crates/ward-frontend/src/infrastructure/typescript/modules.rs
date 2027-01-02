//! Imports, exports, and the declarations of classes, interfaces, enums, type aliases and
//! namespaces.

use ward_frontend_core::infrastructure::source::Src;
use super::builder::{B, ch, field};
use super::node::{J, r};
use tree_sitter::{Node, Parser};

fn statement(src: &Src, inner: J) -> J {
    r(src, "statement", vec![inner])
}

// Imports.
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
                "type" | "typeof" => block.push(r(self.src, "typeOnlyModifier", vec![self.lit(*c)])),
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
                block.push(r(self.src, "importFrom", f));
            }
            None => {
                if let Some(s) = src {
                    block.push(self.t(s));
                }
            }
        }
        let import = parts[0];
        let clause = parts.iter().find(|c| matches!(c.kind(), "import_clause" | "string"));
        if let Some(phase) = clause.and_then(|c| self.hidden_word(import.end_byte(), c.start_byte(), &["defer", "source"])) {
            block.insert(0, self.tk(&format!("'{}'", &self.src.text[phase.0..phase.1]), phase.0, phase.1));
        }
        let end = self.push_attributes(n, &parts, &mut block);
        block.push(self.statement_eos(n, end));
        r(self.src,
            "importStatement",
            vec![self.lit(import), r(self.src, "importFromBlock", block)],
        )
    }

    /// `importEqualsDeclaration`: `import a = require("m")` or `import a = b.c`.
    pub(super) fn import_equals(&self, n: Node, clause: Node) -> J {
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
        r(self.src, "importEqualsDeclaration", children)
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
                            "pair" => children.push(self.import_attribute(p)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        r(self.src, "importAttributes", children)
    }

    /// Pushes the `importAttributes` of the statement `n`, and returns where the statement ends.
    fn push_attributes(&self, n: Node, parts: &[Node], block: &mut Vec<J>) -> usize {
        if let Some(attrs) = parts.iter().find(|c| c.kind() == "import_attribute") {
            block.push(self.import_attributes(*attrs));
        } else if let Some((attrs, end)) = field(n, "source").and_then(|source| self.hidden_attributes(source.end_byte())) {
            block.push(attrs);
            return end.max(n.end_byte());
        }
        n.end_byte()
    }

    /// The `eos` of `n`, whose hidden attributes may end after its node.
    fn statement_eos(&self, n: Node, end: usize) -> J {
        if end > n.end_byte() { self.eos_at(end) } else { self.eos(n) }
    }

    /// The attribute clause after the module string that ends at `from`, which the parse text hid
    /// (see `mask_module_syntax`), and where it ends. It is read as the clause of an `import` put
    /// right before it, at the same offsets.
    fn hidden_attributes(&self, from: usize) -> Option<(J, usize)> {
        const IMPORT: &str = "import''";
        let text = self.src.text;
        let first = self.leaves.partition_point(|&(s, _)| s < from);
        let &(start, _) = self.leaves.get(first)?;
        let asserted = text[start..].starts_with("assert") && !text[from..start].contains('\n');
        if !asserted && !text[start..].starts_with("with") {
            return None;
        }
        let &(_, end) = self.leaves[first..].iter().find(|&&(s, e)| text[s..e].ends_with('}'))?;
        let blank: String = text[..start.checked_sub(IMPORT.len())?].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect();
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()).ok()?;
        let tree = parser.parse(format!("{blank}{IMPORT}{}", &text[start..end]), None)?;
        let statement = tree.root_node().named_child(0)?;
        let attributes = ch(statement).into_iter().find(|c| c.kind() == "import_attribute")?;
        Some((self.import_attributes(attributes), end))
    }

    fn import_attribute(&self, p: Node) -> J {
        let mut a = Vec::new();
        for q in ch(p) {
            match q.kind() {
                ":" => a.push(self.lit(q)),
                "string" if field(p, "value") == Some(q) => a.push(self.t(q)),
                _ if field(p, "key") == Some(q) => a.push(self.module_export_name(q)),
                _ => {}
            }
        }
        r(self.src, "importAttribute", a)
    }

    /// `* as name` of an import or an export.
    fn namespace_alias(&self, c: Node) -> J {
        let ns = ch(c)
            .into_iter()
            .map(|p| match p.kind() {
                "*" | "as" => self.lit(p),
                _ => self.identifier_name(p),
            })
            .collect();
        r(self.src, "importNamespace", ns)
    }

    fn import_clause(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut out = Vec::new();
        let default = parts.first().filter(|c| c.kind() == "identifier").copied();
        let comma = parts.iter().find(|c| c.kind() == ",").copied();
        match (default, comma) {
            (Some(d), Some(c)) => out.push(r(self.src,
                "importDefault",
                vec![r(self.src, "aliasName", vec![self.identifier_name(d)]), self.lit(c)],
            )),
            (Some(d), None) => {
                out.push(r(self.src, "importNamespace", vec![self.identifier_name(d)]));
            }
            _ => {}
        }
        for c in &parts {
            match c.kind() {
                "namespace_import" => out.push(self.namespace_alias(*c)),
                "named_imports" => out.push(self.module_items(*c, "importModuleItems")),
                _ => {}
            }
        }
        out
    }
}

// Exports.
impl B<'_, '_> {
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
        r(self.src, kind, children)
    }

    fn alias_name(&self, n: Node, kind: &'static str, import: bool) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "type" | "typeof" => children.push(r(self.src, "typeOnlyModifier", vec![self.lit(c)])),
                "as" => children.push(self.lit(c)),
                _ if field(n, "name") == Some(c) => children.push(self.module_export_name(c)),
                _ if field(n, "alias") == Some(c) => {
                    if import {
                        children.push(r(self.src, "importedBinding", vec![self.t(c)]));
                    } else {
                        children.push(self.module_export_name(c));
                    }
                }
                _ => {}
            }
        }
        r(self.src, kind, children)
    }

    fn module_export_name(&self, n: Node) -> J {
        if n.kind() == "string" {
            r(self.src, "moduleExportName", vec![self.t(n)])
        } else {
            r(self.src, "moduleExportName", vec![self.identifier_name(n)])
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
            children.push(r(self.src,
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
            return statement(self.src, r(self.src, "exportStatement", children));
        }
        if let Some(d) = default {
            children.push(self.lit(d));
            if let Some(v) = field(n, "value") {
                children.push(self.expr(v));
            }
            children.push(self.eos(n));
            return statement(self.src, r(self.src, "exportStatement", children));
        }
        // `export { a }`, `export * from "m"`, `export type { T }`.
        for c in &parts {
            if c.kind() == "type" {
                children.push(r(self.src, "typeOnlyModifier", vec![self.lit(*c)]));
            }
        }
        if let Some(at) = self.masked_type_before_star(export, &parts) {
            children.push(r(self.src, "typeOnlyModifier", vec![self.tk("'type'", at, at + 4)]));
        }
        let (block, end) = self.export_from_block(n, &parts);
        children.push(r(self.src, "exportFromBlock", block));
        children.push(self.eos_at(end));
        statement(self.src, r(self.src, "exportStatement", children))
    }

    /// The `exportFromBlock` of `n` and where the statement ends.
    fn export_from_block(&self, n: Node, parts: &[Node]) -> (Vec<J>, usize) {
        let mut block = Vec::new();
        let mut from = None;
        for c in parts {
            match c.kind() {
                "*" => block.push(self.export_star(*c)),
                "namespace_export" => block.push(self.namespace_alias(*c)),
                "export_clause" => block.push(self.module_items(*c, "exportModuleItems")),
                "from" => from = Some(*c),
                _ => {}
            }
        }
        if let Some(f) = from {
            let mut imp = vec![self.lit(f)];
            imp.extend(field(n, "source").map(|s| self.t(s)));
            block.push(r(self.src, "importFrom", imp));
        }
        let end = self.push_attributes(n, parts, &mut block);
        block.push(self.statement_eos(n, end));
        (block, end)
    }

    /// `*` of `export * from "m"`, with the `as name` that follows it.
    fn export_star(&self, c: Node) -> J {
        let mut ns = vec![self.lit(c)];
        if let Some(sib) = c.next_sibling().filter(|s| s.kind() == "as") {
            ns.push(self.lit(sib));
            ns.extend(sib.next_sibling().map(|name| self.identifier_name(name)));
        }
        r(self.src, "importNamespace", ns)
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
                return statement(self.src, self.class_declaration_with(decl, decorators, export, default));
            }
            match decl.kind() {
                "interface_declaration" => {
                    if let Some(d) = default {
                        children.extend(export.map(|e| self.lit(e)));
                        children.push(self.lit(d));
                        children.push(self.interface_declaration(decl, None));
                        return statement(self.src, r(self.src, "exportStatement", children));
                    }
                    return statement(self.src, self.interface_declaration(decl, export));
                }
                // `classDeclaration` takes `Export Default?` itself and comes before
                // `exportStatement` in `statement`, so ANTLR reads `export default class` as one.
                "class_declaration" | "abstract_class_declaration" if default.is_some() => {
                    return statement(self.src, self.class_declaration_with(decl, &[], export, default));
                }
                "type_alias_declaration" => return statement(self.src, self.type_alias(decl, export)),
                "enum_declaration" | "internal_module" | "module" | "ambient_declaration" => {
                    let mut v = Vec::new();
                    v.extend(export.map(|e| self.lit(e)));
                    v.push(self.statement(decl));
                    return r(self.src, "statement", v);
                }
                _ => {}
            }
        } else if !decorators.is_empty() {
            children.push(r(self.src,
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
        children.push(r(self.src, "declaration", vec![declaration]));
        children.push(self.eos_at(n.end_byte()));
        statement(self.src, r(self.src, "exportStatement", children))
    }
}

// Type, enum and namespace declarations.
impl B<'_, '_> {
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
        r(self.src, "typeAliasDeclaration", children)
    }

    /// `interfaceDeclaration`.
    pub(super) fn interface_declaration(&self, n: Node, export: Option<Node>) -> J {
        let mut children = Vec::new();
        children.extend(export.map(|e| self.lit(e)));
        for c in ch(n) {
            match c.kind() {
                "declare" | "interface" | ";" => children.push(self.lit(c)),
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
                    ext.push(r(self.src, "classOrInterfaceTypeList", list));
                    children.push(r(self.src, "interfaceExtendsClause", ext));
                }
                "interface_body" | "object_type" => children.push(self.object_type(c)),
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r(self.src, "interfaceDeclaration", children)
    }

    /// `enumDeclaration`: `Declare? Const? Enum identifier '{' enumBody? '}'`.
    pub(super) fn enum_declaration(&self, n: Node, prefix: &[J]) -> J {
        let _ = prefix;
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "declare" | "const" | "enum" => children.push(self.lit(c)),
                "enum_body" => children.extend(self.enum_body(c)),
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r(self.src, "enumDeclaration", children)
    }

    fn enum_body(&self, c: Node) -> Vec<J> {
        let parts = ch(c);
        let mut out = vec![self.lit(parts[0])];
        let inner = &parts[1..parts.len() - 1];
        if !inner.is_empty() {
            let mut list = Vec::new();
            let mut trailing = None;
            for (i, p) in inner.iter().enumerate() {
                if p.kind() != "," {
                    list.push(self.enum_member(*p));
                } else if i == inner.len() - 1 {
                    trailing = Some(self.lit(*p));
                } else {
                    list.push(self.lit(*p));
                }
            }
            let mut body = vec![r(self.src, "enumMemberList", list)];
            body.extend(trailing);
            out.push(r(self.src, "enumBody", body));
        }
        out.push(self.lit(parts[parts.len() - 1]));
        out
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
            r(self.src, "enumMember", children)
        } else {
            r(self.src, "enumMember", vec![self.property_name(n)])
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
        r(self.src, "namespaceDeclaration", children)
    }

    /// The `;` that ends the shorthand ambient module `declare module "m";` (a module with no body):
    /// tree-sitter leaves it as an empty statement after the declaration, but it belongs to it.
    fn shorthand_semicolon<'t>(&self, ambient: Node<'t>, module: Node<'t>) -> Option<Node<'t>> {
        let bodiless = !ch(module).iter().any(|c| c.kind() == "statement_block");
        let next = ambient.next_sibling().filter(|next| next.kind() == "empty_statement");
        next.filter(|_| bodiless && module.child_by_field_name("body").is_none())
    }

    /// `declare ...`.
    pub(super) fn ambient(&self, n: Node) -> J {
        let parts = ch(n);
        let declare = parts[0];
        let Some(inner) = parts.get(1).copied() else {
            return statement(self.src, self.lit(declare));
        };
        match inner.kind() {
            "lexical_declaration" | "variable_declaration" => {
                statement(self.src, self.variable_statement(inner, Some(declare)))
            }
            "function_signature" | "function_declaration" => {
                let mut f = self.function_declaration(inner, true);
                if let J::R(_, children) = &mut f {
                    children.insert(0, self.lit(declare));
                }
                statement(self.src, f)
            }
            "class_declaration" | "abstract_class_declaration" => {
                statement(self.src, self.class_declaration_declared(inner, declare))
            }
            "module" | "internal_module" => {
                let mut namespace = self.namespace(inner, Some(declare));
                if let (J::R(_, children), Some(semi)) = (&mut namespace, self.shorthand_semicolon(n, inner)) {
                    self.consumed.borrow_mut().insert(semi.start_byte());
                    children.push(r(self.src, "eos", vec![self.lit(semi)]));
                }
                statement(self.src, namespace)
            }
            "global" => statement(self.src, self.global_namespace(n)),
            "interface_declaration" => {
                let mut i = self.interface_declaration(inner, None);
                if let J::R(_, children) = &mut i {
                    children.insert(0, self.lit(declare));
                }
                statement(self.src, i)
            }
            "enum_declaration" => {
                let mut e = self.enum_declaration(inner, &[]);
                if let J::R(_, children) = &mut e {
                    children.insert(0, self.lit(declare));
                }
                statement(self.src, e)
            }
            "type_alias_declaration" => {
                let mut alias = self.type_alias(inner, None);
                if let J::R(_, children) = &mut alias {
                    children.insert(0, self.lit(declare));
                }
                statement(self.src, alias)
            }
            _ => statement(self.src, self.lit(declare)),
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
        r(self.src, "namespaceDeclaration", children)
    }
}

// Decorators.
impl B<'_, '_> {
    /// `decorator`.
    pub(super) fn decorator(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        if let Some(e) = parts.get(1) {
            children.push(self.decorator_expression(*e));
        }
        r(self.src, "decorator", children)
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
            return r(self.src, "decoratorCallExpression", children);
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
                r(self.src, "decoratorMemberExpression", children)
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
                r(self.src, "decoratorMemberExpression", children)
            }
            _ => r(self.src, "decoratorMemberExpression", vec![self.identifier(n)]),
        }
    }
}
