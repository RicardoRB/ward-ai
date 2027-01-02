//! `unsafe-dataset-in-deserialized-graph`: a type whose object graph holds a `DataSet` or a
//! `DataTable` is read back by a deserializer. Three shapes are found: a cast of the result of
//! `Deserialize` on a `BinaryFormatter`, a `NetDataContractSerializer` or a `SoapFormatter`; the creation of a
//! `DataContractSerializer`, `DataContractJsonSerializer` or `XmlSerializer` for `typeof(T)`, and
//! `JsonConvert.DeserializeObject<T>`; and a parameter of a method marked `WebMethod` or
//! `OperationContract`. The graph is followed through the fields, the automatic properties and the base
//! classes of the types this file declares, except what `NonSerialized`, `XmlIgnore`, `JsonIgnore` or
//! `IgnoreDataMember` leaves out; a type declared elsewhere is not followed.
//! shortcut: the graph ends at the file, since the facts of one unit hold only its own declarations;
//! widen it when the type facts of the project can be asked for the fields of any type.

use super::library::{as_call, is_type, type_of};
use super::serialized::has_attribute;
use super::tree::type_declarations;
use crate::domain::syntax::{child, children, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("unsafe-dataset-in-deserialized-graph", (KINDS, &[FactKind::Type, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "type_", "class_declaration", "struct_declaration"];
const DATA_TYPES: [&str; 2] = ["System.Data.DataSet", "System.Data.DataTable"];
const FORMATTERS: [&str; 3] = [
    "System.Runtime.Serialization.Formatters.Binary.BinaryFormatter",
    "System.Runtime.Serialization.NetDataContractSerializer",
    "System.Runtime.Serialization.Formatters.Soap.SoapFormatter",
];
const SERIALIZERS: [&str; 3] = ["DataContractSerializer", "DataContractJsonSerializer", "XmlSerializer"];
const SKIPPED: [&str; 4] = ["NonSerialized", "XmlIgnore", "JsonIgnore", "IgnoreDataMember"];

/// What a type of this file refers to, by simple name: the names of the types its serialized members and its bases name.
type Graph = BTreeMap<String, Vec<String>>;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let graph = graph_of(root, types);
    let mut found = Vec::new();
    visit(root, types, &graph, &mut found);
    found
}

fn graph_of(root: &SyntaxNode, types: &UnitTypeFacts) -> Graph {
    let mut graph = Graph::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration")) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let mut refs: Vec<String> = members.ancestors.iter().map(|a| a.name.clone()).collect();
        for field in members.fields.iter().filter(|f| !f.is_static && !SKIPPED.iter().any(|skip| has_attribute(&f.annotations, skip))) {
            if let Some(ty) = &field.ty {
                named(ty, &mut refs);
            }
        }
        graph.entry(simple(&decl.name)).or_default().extend(refs);
    }
    graph
}

/// The names of `ty` and of its type arguments.
fn named(ty: &TypeRef, names: &mut Vec<String>) {
    names.push(ty.name.clone());
    ty.arguments.iter().for_each(|a| named(a, names));
}

fn simple(name: &str) -> String {
    let plain = name.split('<').next().unwrap_or(name);
    plain.rsplit(['.', '+']).next().unwrap_or(plain).to_owned()
}

fn is_data(name: &str) -> bool {
    DATA_TYPES.contains(&name)
}

/// The name the facts give the type written by the `type_` node `written`; none when the type is unknown.
fn resolved(types: &UnitTypeFacts, written: &SyntaxNode) -> Option<String> {
    types.type_of(&written.span).map(|ty| ty.name.clone())
}

/// Whether the type called `name` is a data set, or reaches one through the graph of this file.
fn reaches_data(name: &str, graph: &Graph, seen: &mut BTreeSet<String>) -> bool {
    if is_data(name) {
        return true;
    }
    let key = simple(name);
    if !seen.insert(key.clone()) {
        return false;
    }
    graph.get(&key).is_some_and(|refs| refs.iter().any(|r| reaches_data(r, graph, seen)))
}

fn unsafe_type(name: &str, graph: &Graph) -> bool {
    reaches_data(name, graph, &mut BTreeSet::new())
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, graph: &Graph, found: &mut Vec<Span>) {
    if let Some(span) = deserialized(node, types, graph).or_else(|| web_parameter(node, types, graph)) {
        found.push(span);
    }
    node.children.iter().for_each(|c| visit(c, types, graph, found));
}

fn deserialized(node: &SyntaxNode, types: &UnitTypeFacts, graph: &Graph) -> Option<Span> {
    let target = cast_of_formatter(node, types).or_else(|| serializer_for(node, types)).or_else(|| json_convert(node, types))?;
    unsafe_type(&target, graph).then_some(node.span)
}

/// The type of `(T) formatter.Deserialize(...)`.
fn cast_of_formatter(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    if node.kind != "cast_expression" {
        return None;
    }
    let target = resolved(types, child(node, "type_")?)?;
    let call = node.children.iter().rev().find_map(descendant_call)?;
    let receiver_type = type_of(types, call.receiver)?;
    (call.name == "Deserialize" && FORMATTERS.iter().any(|f| is_type(Some(receiver_type), f))).then_some(target)
}

fn descendant_call(node: &SyntaxNode) -> Option<super::library::MemberCall<'_>> {
    as_call(node).or_else(|| match node.children.as_slice() {
        [only] => descendant_call(only),
        _ => None,
    })
}

/// The type of `new XmlSerializer(typeof(T))` and its siblings.
fn serializer_for(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    if node.kind != "object_creation_expression" {
        return None;
    }
    let created = types.type_of(&child(node, "type_")?.span)?;
    if !SERIALIZERS.contains(&simple(&created.name).as_str()) {
        return None;
    }
    let first = children(child(node, "argument_list")?, "argument").next()?;
    resolved(types, descendant(first, "typeof_expression").and_then(|typeof_| child(typeof_, "type_"))?)
}

/// The first node of `kind` in the tree under `node`.
fn descendant<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|c| descendant(c, kind))
}

/// The type argument of `JsonConvert.DeserializeObject<T>(...)`.
fn json_convert(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let callee = (node.kind == "primary_expression" && node.children.get(1).is_some_and(|open| text(open) == "(")).then(|| &node.children[0])?;
    let (head, _) = text(callee).split_once('<').map(|(head, rest)| (head.to_owned(), rest.to_owned()))?;
    matches!(head.as_str(), "JsonConvert.DeserializeObject" | "Newtonsoft.Json.JsonConvert.DeserializeObject").then_some(())?;
    resolved(types, descendant(descendant(callee, "type_argument_list")?, "type_")?)
}

/// A parameter whose type holds a data set, when `node` is a method marked as a web service operation.
fn web_parameter(node: &SyntaxNode, types: &UnitTypeFacts, graph: &Graph) -> Option<Span> {
    if node.kind != "member_declaration" {
        return None;
    }
    let marked = node.children.iter().filter(|c| c.kind.contains("attribute")).map(text).any(|a| a.contains("WebMethod") || a.contains("OperationContract"));
    let method = child(child(node, "member_body")?, "method_declaration")?;
    let list = child(method, "parameter_list")?;
    children(list, "parameter").filter(|_| marked).find(|p| child(p, "type_").and_then(|t| resolved(types, t)).is_some_and(|name| unsafe_type(&name, graph))).map(|p| p.span)
}
