//! The declarations of a block, a class or the file by their names, read once for a run of a rule:
//! every call of a scope asks for one name among them.
use super::callee::{Signature, constructors, declarations, function_signature, name_of};
use super::scopes::{declarations_of_file, declared_names, members};
use super::visibility::{Callee, File, Lookup};
use std::rc::Rc;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;

#[derive(Default)]
pub(super) struct Table<'a> {
    /// The declarations of each name, in their order.
    named: HashMap<String, Vec<&'a SyntaxNode>>,
    /// The names of the properties and objects, which a call of the name invokes.
    values: HashSet<String>,
    /// The property declarations that declare each name as a variable, in their order.
    properties: HashMap<String, Vec<&'a SyntaxNode>>,
    /// The companion objects.
    pub(super) companions: Vec<&'a SyntaxNode>,
}

impl<'a> Table<'a> {
    pub(super) fn of(declarations: impl Iterator<Item = &'a SyntaxNode>) -> Self {
        let mut table = Self::default();
        for declaration in declarations {
            let name = name_of(declaration);
            match declaration.kind.as_str() {
                "propertyDeclaration" => {
                    declared_names(declaration, &mut table.values);
                    table.add_property(declaration);
                }
                "objectDeclaration" => {
                    table.values.insert(name.clone());
                }
                "companionObject" => table.companions.push(declaration),
                _ => {}
            }
            table.named.entry(name).or_default().push(declaration);
        }
        table
    }

    fn add_property(&mut self, declaration: &'a SyntaxNode) {
        let mut variables = HashSet::new();
        declaration
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "variableDeclaration" | "multiVariableDeclaration"))
            .for_each(|c| declared_names(c, &mut variables));
        for name in variables {
            self.properties.entry(name).or_default().push(declaration);
        }
    }

    pub(super) fn properties(&self, name: &str) -> &[&'a SyntaxNode] {
        self.properties.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn named(&self, name: &str) -> &[&'a SyntaxNode] {
        self.named.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn holds_value(&self, name: &str) -> bool {
        self.values.contains(name)
    }
}

impl<'a> File<'a> {
    fn table(&self, scope: &'a SyntaxNode, read: fn(&'a SyntaxNode) -> Table<'a>) -> Rc<Table<'a>> {
        let key = std::ptr::from_ref(scope) as usize;
        let known = self.tables.borrow().get(&key).cloned();
        known.unwrap_or_else(|| {
            let table = Rc::new(read(scope));
            self.tables.borrow_mut().insert(key, Rc::clone(&table));
            table
        })
    }

    /// The members of a class body and of its companion object.
    pub(super) fn member_table(&self, class: &'a SyntaxNode) -> Rc<Table<'a>> {
        self.table(class, |class| Table::of(members(class)))
    }

    /// The declarations of a block.
    pub(super) fn block_table(&self, block: &'a SyntaxNode) -> Rc<Table<'a>> {
        self.table(block, |block| Table::of(declarations(block)))
    }

    /// The top-level declarations of the file.
    pub(super) fn file_table(&self) -> Rc<Table<'a>> {
        self.table(self.root, |root| Table::of(declarations_of_file(root)))
    }

    /// The signatures that accept the arguments of `call` among `declarations`, which have its
    /// name; the constructors of a class count too.
    fn matching<'n>(declarations: impl Iterator<Item = &'n SyntaxNode>, call: &Lookup<'_>) -> Vec<Signature> {
        let mut found = Vec::new();
        for declaration in declarations {
            match declaration.kind.as_str() {
                "functionDeclaration" => found.push(function_signature(declaration)),
                _ => found.extend(constructors(declaration)),
            }
        }
        found.retain(|signature| signature.accepts(call.args));
        found
    }

    /// What the declarations of `table` say the call reaches, if they say.
    pub(super) fn among(table: &Table<'a>, call: &Lookup<'_>) -> Option<Callee> {
        let found = Self::matching(table.named(call.name).iter().copied(), call);
        if !found.is_empty() {
            return Some(Callee::Declared(found));
        }
        table.holds_value(call.name).then_some(Callee::Value)
    }

    pub(super) fn matching_members(&self, classes: impl Iterator<Item = &'a SyntaxNode>, call: &Lookup<'_>) -> Vec<Signature> {
        classes.flat_map(|class| Self::matching(self.member_table(class).named(call.name).iter().copied(), call)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::visibility::File;
    use super::Table;
    use std::rc::Rc;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};
    use ward_analysis_api::domain::types::UnitTypeFacts;

    fn node(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        node.children = children.into();
        node
    }

    fn name(text: &str) -> SyntaxNode {
        let mut token = node("Identifier", Vec::new());
        token.fields.insert("text", text.to_owned());
        node("simpleIdentifier", vec![token])
    }

    fn property(variable: &str) -> SyntaxNode {
        node("propertyDeclaration", vec![node("variableDeclaration", vec![name(variable)])])
    }

    fn function(named: &str) -> SyntaxNode {
        node("functionDeclaration", vec![name(named)])
    }

    #[test]
    fn a_table_keeps_the_declarations_of_a_name_in_their_order() {
        let declarations = [property("a"), function("f"), property("a"), function("a")];
        let table = Table::of(declarations.iter());
        let properties: Vec<*const SyntaxNode> = table.properties("a").iter().map(|d| std::ptr::from_ref(*d)).collect();
        assert_eq!(properties, [std::ptr::from_ref(&declarations[0]), std::ptr::from_ref(&declarations[2])]);
        assert_eq!(table.named("f").len(), 1);
        assert!(table.holds_value("a"));
        assert!(!table.holds_value("f"));
        assert!(table.named("b").is_empty() && table.properties("f").is_empty());
    }

    #[test]
    fn the_declarations_of_a_scope_are_read_once_for_a_file() {
        let block = node("statements", vec![property("a")]);
        let root = node("kotlinFile", vec![block]);
        let types = UnitTypeFacts::default();
        let file = File::new(&root, &types);
        let block = &root.children[0];
        assert!(Rc::ptr_eq(&file.block_table(block), &file.block_table(block)));
        assert!(Rc::ptr_eq(&file.file_table(), &file.file_table()));
        assert!(!Rc::ptr_eq(&file.block_table(block), &file.file_table()));
    }
}
