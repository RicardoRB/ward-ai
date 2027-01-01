//! What one Swift file contributes to the type index, read from its tree alone: its imports, the
//! types it declares, the supertypes it links, and the type names it asks the index about. It
//! depends on nothing but the text of the file, so it is kept in the cache of the run between runs
//! and a warm run parses only the files that changed.
use super::refs::constructed_name;
use super::syntax::{self, Visit, has_child, inherited_types, is_type_declaration, name_of, path_of};
use crate::domain::checks::trees::{child, text_of};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeKind;

/// A type the file declares outside functions and extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DeclaredType {
    /// The name with the names of the types around it.
    pub qualified: String,
    pub kind: TypeKind,
    pub is_final: bool,
    pub is_abstract: bool,
    pub is_generic: bool,
}

/// What a declaration or an extension inherits from, before the index can resolve it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Inherits {
    pub target: Target,
    pub scope: String,
    pub types: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// The type at this position of the file's declared types.
    Declared(usize),
    /// The type the dotted name of an extension names.
    Extended(Vec<String>),
}

/// What one file declares and asks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Declarations {
    pub imports: Vec<String>,
    /// The types declared inside a body, whose names mean nothing to the index.
    pub locals: Vec<String>,
    pub types: Vec<DeclaredType>,
    pub inherits: Vec<Inherits>,
    /// Each dotted name that a fact of the file may resolve, with the scope it is written in.
    pub asked: BTreeSet<(String, Vec<String>)>,
}

impl Declarations {
    /// The declarations of the file whose tree is `tree`.
    pub(super) fn read(tree: &SyntaxNode) -> Self {
        let mut found = Self::default();
        for visit in &syntax::visits(tree) {
            found.declare(visit);
            found.import(visit);
            found.ask(visit);
        }
        found
    }

    fn declare(&mut self, visit: &Visit<'_>) {
        let node = visit.node;
        let types = || inherited_types(node).into_iter().map(path_of).collect();
        if is_type_declaration(&node.kind)
            && let Some(name) = name_of(node)
        {
            if visit.local {
                self.locals.push(name);
            } else if !visit.in_extension {
                self.types.push(declared(&visit.scope, node, &name));
                self.link(Target::Declared(self.types.len() - 1), visit, types());
            }
        }
        if node.kind == "extension_declaration" && !visit.local
            && let Some(extended) = child(node, syntax::TYPE_IDENTIFIER)
        {
            self.link(Target::Extended(path_of(extended)), visit, types());
        }
    }

    fn link(&mut self, target: Target, visit: &Visit<'_>, types: Vec<Vec<String>>) {
        if !types.is_empty() {
            self.inherits.push(Inherits { target, scope: visit.scope.clone(), types });
        }
    }

    fn import(&mut self, visit: &Visit<'_>) {
        if visit.node.kind == "import_declaration" {
            let identifier = child(visit.node, "import_path").and_then(|path| child(path, "import_path_identifier"));
            self.imports.extend(identifier.map(text_of));
        }
    }

    /// Records the names that `SwiftTypeFacts` resolves at `visit`: a type name wherever it is
    /// written, and the callee of a call that may be an initializer. The facts give nothing inside
    /// an extension.
    fn ask(&mut self, visit: &Visit<'_>) {
        if visit.in_extension {
            return;
        }
        let path = match visit.node.kind.as_str() {
            syntax::TYPE_IDENTIFIER => path_of(visit.node),
            "postfix_expression" => constructed_name(visit.node).into_iter().collect(),
            _ => return,
        };
        if !path.is_empty() {
            self.asked.insert((visit.scope.clone(), path));
        }
    }
}

fn declared(scope: &str, node: &SyntaxNode, name: &str) -> DeclaredType {
    let generic = has_child(node, "generic_parameter_clause");
    let (kind, is_final, is_abstract, is_generic) = match node.kind.as_str() {
        "struct_declaration" => (TypeKind::Class, true, false, generic),
        "enum_declaration" => (TypeKind::Enum, true, false, generic),
        "protocol_declaration" => (TypeKind::Interface, false, true, false),
        _ => (TypeKind::Class, has_child(node, "'final'"), false, generic),
    };
    DeclaredType { qualified: syntax::qualify(scope, name), kind, is_final, is_abstract, is_generic }
}

/// Keeping the declarations as text.
impl Declarations {
    /// The text [`Self::decode`] reads.
    pub(super) fn encode(&self) -> String {
        let types: Vec<Value> = self.types.iter().map(|ty| json!([ty.qualified, kind_name(ty.kind), ty.is_final, ty.is_abstract, ty.is_generic])).collect();
        let inherits: Vec<Value> = self
            .inherits
            .iter()
            .map(|link| match &link.target {
                Target::Declared(position) => json!([position, link.scope, link.types]),
                Target::Extended(path) => json!([path, link.scope, link.types]),
            })
            .collect();
        json!({ "imports": self.imports, "locals": self.locals, "types": types, "inherits": inherits, "asked": self.asked }).to_string()
    }

    /// The declarations that `text` holds, or none when it is not what [`Self::encode`] writes.
    pub(super) fn decode(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let list = |key: &str| value.get(key)?.as_array();
        let types = list("types")?.iter().map(decode_type).collect::<Option<Vec<_>>>()?;
        let inherits = list("inherits")?.iter().map(|item| decode_inherits(item, types.len())).collect::<Option<Vec<_>>>()?;
        let asked = list("asked")?.iter().map(decode_asked).collect::<Option<BTreeSet<_>>>()?;
        Some(Self { imports: words(value.get("imports")?)?, locals: words(value.get("locals")?)?, types, inherits, asked })
    }
}

const fn kind_name(kind: TypeKind) -> &'static str {
    match kind {
        TypeKind::Enum => "enum",
        TypeKind::Interface => "protocol",
        _ => "class",
    }
}

fn kind_of(name: &str) -> Option<TypeKind> {
    [TypeKind::Class, TypeKind::Enum, TypeKind::Interface].into_iter().find(|kind| kind_name(*kind) == name)
}

fn words(value: &Value) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|word| word.as_str().map(str::to_owned)).collect()
}

fn decode_type(item: &Value) -> Option<DeclaredType> {
    let [qualified, kind, is_final, is_abstract, is_generic] = item.as_array()?.as_slice() else { return None };
    Some(DeclaredType {
        qualified: qualified.as_str()?.to_owned(),
        kind: kind_of(kind.as_str()?)?,
        is_final: is_final.as_bool()?,
        is_abstract: is_abstract.as_bool()?,
        is_generic: is_generic.as_bool()?,
    })
}

/// A link of the file, whose declared target must be one of its `types` types.
fn decode_inherits(item: &Value, types: usize) -> Option<Inherits> {
    let [target, scope, inherited] = item.as_array()?.as_slice() else { return None };
    let target = match target.as_u64() {
        Some(position) => Target::Declared(usize::try_from(position).ok().filter(|position| *position < types)?),
        None => Target::Extended(words(target)?),
    };
    Some(Inherits { target, scope: scope.as_str()?.to_owned(), types: inherited.as_array()?.iter().map(words).collect::<Option<Vec<_>>>()? })
}

/// A name the file asks about, with its scope.
fn decode_asked(item: &Value) -> Option<(String, Vec<String>)> {
    let [scope, path] = item.as_array()?.as_slice() else { return None };
    Some((scope.as_str()?.to_owned(), words(path)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &str) -> Vec<String> {
        names.split('.').map(str::to_owned).collect()
    }

    fn declarations() -> Declarations {
        let ty = |qualified: &str, kind, is_final| DeclaredType { qualified: qualified.to_owned(), kind, is_final, is_abstract: !is_final, is_generic: is_final };
        Declarations {
            imports: vec!["Core".to_owned()],
            locals: vec!["Local".to_owned()],
            types: vec![ty("Shelf", TypeKind::Class, true), ty("Shelf.Mode", TypeKind::Enum, true), ty("Store", TypeKind::Interface, false)],
            inherits: vec![
                Inherits { target: Target::Declared(0), scope: String::new(), types: vec![path("Store"), path("Core.Kept")] },
                Inherits { target: Target::Extended(path("Shelf.Mode")), scope: "Shelf".to_owned(), types: vec![path("Store")] },
            ],
            asked: BTreeSet::from([(String::new(), path("Store")), ("Shelf".to_owned(), path("Core.Deep"))]),
        }
    }

    #[test]
    fn the_declarations_are_read_back_as_they_were_written() {
        let found = declarations();
        assert_eq!(Declarations::decode(&found.encode()), Some(found));
        assert_eq!(Declarations::decode(&Declarations::default().encode()), Some(Declarations::default()));
    }

    #[test]
    fn a_text_that_is_not_an_entry_gives_nothing() {
        assert_eq!(Declarations::decode("{"), None);
        assert_eq!(Declarations::decode("{}"), None);
        let broken = declarations().encode().replace("[[0,", "[[9,");
        assert_eq!(Declarations::decode(&broken), None, "a link to a type the file does not declare");
    }
}
