//! The members of classes, interfaces and enums, as 0.12.x `MemberSink`, `ClassMemberReader`,
//! `ClassFieldReader` and `InterfaceMemberReader` read them.

use super::sigs;
use crate::domain::types::model::{Member, Sig, TsType};
use crate::domain::types::tree::{find, child, children, has_token, leaves, parts, text, text_of, unquote};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

const PROPERTY_NAME: &str = "propertyName";
const CALL_SIGNATURE: &str = "callSignature";
const CLASS_ELEMENT_NAME: &str = "classElementName";
const TYPE_ANNOTATION: &str = "typeAnnotation";

/// The members, constructors and call signatures read so far; overloads of a method join it.
#[derive(Default)]
pub struct MemberSink {
    pub members: Vec<Member>,
    methods: HashMap<String, usize>,
    pub constructs: Vec<Sig>,
    pub calls: Vec<Sig>,
}

impl MemberSink {
    fn add(&mut self, member: Member) {
        self.members.push(member);
    }

    fn method(&mut self, name: String, sig: Sig, flags: u32, decorators: Vec<String>) {
        if let Some(&index) = self.methods.get(&name) {
            self.members[index].sigs.push(sig);
        } else {
            self.methods.insert(name.clone(), self.members.len());
            self.members.push(Member::new(name, TsType::Fn(Box::new(sig.clone())), vec![sig], flags, decorators));
        }
    }

    fn index_signature(&mut self, node: Option<&SyntaxNode>) {
        if let Some(node) = node {
            self.add(Member::new("[]", sigs::annotated(child(node, TYPE_ANNOTATION)), Vec::new(), 0, Vec::new()));
        }
    }

    /// The members of an enum named `enum_name`.
    pub fn enum_body(&mut self, body: Option<&SyntaxNode>, enum_name: &str) {
        let Some(list) = body.and_then(|body| child(body, "enumMemberList")) else {
            return;
        };
        for member in children(list, "enumMember") {
            let name = unquote(&text_of(child(member, PROPERTY_NAME)));
            let ty = TsType::named(format!("{enum_name}.{name}"));
            self.add(Member::new(name, ty, Vec::new(), Member::READONLY | Member::STATIC, Vec::new()));
        }
    }
}

/// The names of the decorators of `list`, without their arguments.
pub fn decorators(list: Option<&SyntaxNode>) -> Vec<String> {
    let Some(list) = list else {
        return Vec::new();
    };
    children(list, "decorator").into_iter().map(|decorator| leaves(decorator).into_iter().skip(1).take_while(|leaf| leaf != "(").collect()).collect()
}

/// The members and constructors of a class body.
pub fn class_tail(tail: &SyntaxNode, sink: &mut MemberSink) {
    for element in children(tail, "classElement") {
        let decorated = decorators(child(element, "decoratorList"));
        for part in parts(element) {
            match part.kind.as_str() {
                "constructorDeclaration" => constructor(part, sink),
                "propertyMemberDeclaration" => class_member(part, decorated.clone(), sink),
                "indexMemberDeclaration" => sink.index_signature(child(part, "indexSignature")),
                "methodDefinition" => script_method(part, decorated.clone(), sink),
                _ => {}
            }
        }
    }
}

fn script_method(node: &SyntaxNode, decorated: Vec<String>, sink: &mut MemberSink) {
    let flags = if has_token(node, "static") { Member::STATIC } else { 0 };
    if let Some(name) = child(node, CLASS_ELEMENT_NAME) {
        let sig = Sig { type_params: Vec::new(), params: sigs::params(node), returns: TsType::Unknown, guard: None };
        let name = text(name);
        if name == "constructor" {
            sink.constructs.push(sig);
        } else {
            sink.method(name, sig, flags, decorated);
        }
    } else if let Some(getter) = child(node, "getter") {
        sink.add(Member::new(text_of(child(getter, CLASS_ELEMENT_NAME)), TsType::Unknown, Vec::new(), flags, decorated));
    }
}

fn constructor(node: &SyntaxNode, sink: &mut MemberSink) {
    sink.constructs.push(Sig { type_params: Vec::new(), params: sigs::params(node), returns: TsType::Unknown, guard: None });
    for list in children(node, "formalParameterList") {
        for argument in children(list, "formalParameterArg") {
            parameter_property(argument, sink);
        }
    }
}

fn class_member(node: &SyntaxNode, decorated: Vec<String>, sink: &mut MemberSink) {
    let flags = child(node, "propertyMemberBase").map_or(0, |base| modifiers(&leaves(base)));
    let name = child(node, PROPERTY_NAME);
    match (name, child(node, CALL_SIGNATURE)) {
        (Some(name), Some(signature)) => sink.method(unquote(&text(name)), sigs::of(signature), flags | optional(node) | receiver(Some(signature)), decorated),
        (Some(name), None) => property(node, name, flags, decorated, sink),
        _ => other(node, flags, decorated, sink),
    }
}

fn property(node: &SyntaxNode, name: &SyntaxNode, flags: u32, decorated: Vec<String>, sink: &mut MemberSink) {
    let all = flags | optional(node);
    let annotation = child(node, TYPE_ANNOTATION);
    let ty = match (annotation, child(node, "initializer")) {
        (None, Some(initializer)) => sigs::simple_init(child(initializer, "singleExpression"), all & Member::READONLY != 0),
        _ => sigs::annotated(annotation),
    };
    sink.add(Member::new(unquote(&text(name)), ty, Vec::new(), all, decorated));
}

fn optional(node: &SyntaxNode) -> u32 {
    if has_token(node, "?") { Member::OPTIONAL } else { 0 }
}

/// The flag of a signature whose written `this` parameter is typed `void` and nothing more.
fn receiver(signature: Option<&SyntaxNode>) -> u32 {
    let void_this = signature
        .and_then(|signature| find(signature, "parameterList").or_else(|| find(signature, "formalParameterList")))
        .is_some_and(|list| parts(list).iter().any(|parameter| sigs::is_this_parameter(parameter) && is_typed_void(parameter)));
    if void_this { Member::THIS_VOID } else { 0 }
}

/// Whether the annotation of the parameter is `void` alone, not `T | void` or `() => void`.
fn is_typed_void(parameter: &SyntaxNode) -> bool {
    find(parameter, TYPE_ANNOTATION).is_some_and(|annotation| leaves(annotation) == [":", "void"])
}

fn other(node: &SyntaxNode, flags: u32, decorated: Vec<String>, sink: &mut MemberSink) {
    if let Some(accessor) = child(node, "getAccessor") {
        let name = text_of(child(accessor, "getter").and_then(|getter| child(getter, CLASS_ELEMENT_NAME)));
        sink.add(Member::new(name, sigs::returns(accessor), Vec::new(), flags, decorated));
    } else if let Some(abstract_member) = child(node, "abstractDeclaration")
        && let (Some(name), Some(signature)) = (child(abstract_member, "identifier"), child(abstract_member, CALL_SIGNATURE)) {
            sink.method(text(name), sigs::of(signature), Member::ABSTRACT | receiver(Some(signature)), decorated);
        }
}

fn parameter_property(argument: &SyntaxNode, sink: &mut MemberSink) {
    let Some(modifier) = child(argument, "accessibilityModifier") else {
        return;
    };
    let hidden = if text(modifier) == "public" { 0 } else { Member::HIDDEN };
    let list = SyntaxNode { kind: "formalParameterList".into(), span: argument.span, fields: Default::default(), children: vec![argument.clone()].into() };
    let holder = SyntaxNode { kind: "holder".into(), span: argument.span, fields: Default::default(), children: vec![list].into() };
    for param in sigs::params(&holder) {
        // `private readonly a?: T` is a property that may be missing
        let written = ["optionalParameter", "formalParameterArg"].iter().filter_map(|kind| find(argument, kind)).chain([argument]).any(|node| has_token(node, "?"));
        let missing = if written { Member::OPTIONAL } else { 0 };
        sink.add(Member::new(param.name, param.ty, Vec::new(), hidden | missing, Vec::new()));
    }
}

fn modifiers(tokens: &[String]) -> u32 {
    tokens
        .iter()
        .map(|token| match token.as_str() {
            "static" => Member::STATIC,
            "readonly" => Member::READONLY,
            "abstract" => Member::ABSTRACT,
            "private" | "protected" => Member::HIDDEN,
            _ => 0,
        })
        .fold(0, |all, flag| all | flag)
}

/// The members, call and construct signatures of an interface body.
pub fn object_type(object_type: &SyntaxNode, sink: &mut MemberSink) {
    let Some(list) = child(object_type, "typeBody").and_then(|body| child(body, "typeMemberList")) else {
        return;
    };
    for member in children(list, "typeMember") {
        for part in parts(member) {
            match part.kind.as_str() {
                "propertySignatur" => property_signature(part, sink),
                "methodSignature" => {
                    let flags = optional(part) | receiver(child(part, CALL_SIGNATURE));
                    let sig = child(part, CALL_SIGNATURE).map_or_else(empty_sig, sigs::of);
                    sink.method(unquote(&text_of(child(part, PROPERTY_NAME))), sig, flags, Vec::new());
                }
                CALL_SIGNATURE => sink.calls.push(sigs::of(part)),
                "constructSignature" => sink.constructs.push(sigs::of(part)),
                "indexSignature" => sink.index_signature(Some(part)),
                "getter" => {
                    let name = text_of(child(member, "getter").and_then(|getter| child(getter, CLASS_ELEMENT_NAME)));
                    sink.add(Member::new(name, sigs::returns(member), Vec::new(), Member::READONLY, Vec::new()));
                }
                _ => {}
            }
        }
    }
}

fn empty_sig() -> Sig {
    Sig { type_params: Vec::new(), params: Vec::new(), returns: TsType::Unknown, guard: None }
}

fn property_signature(node: &SyntaxNode, sink: &mut MemberSink) {
    let flags = (if has_token(node, "readonly") { Member::READONLY } else { 0 }) | if has_token(node, "?") { Member::OPTIONAL } else { 0 };
    let name = unquote(&text_of(child(node, PROPERTY_NAME)));
    sink.add(Member::new(name, sigs::annotated(child(node, TYPE_ANNOTATION)), Vec::new(), flags, Vec::new()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn node(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let span = Span::new(1, 1, 1, 1, 0, 0).expect("span");
        SyntaxNode { children: children.into(), ..SyntaxNode::leaf(kind.to_owned(), span) }
    }

    fn token(kind: &str, text: &str) -> SyntaxNode {
        let mut leaf = node(kind, Vec::new());
        leaf.fields.insert("text", text.to_owned());
        leaf
    }

    fn flags_of(modifier: &str) -> Vec<u32> {
        let argument = node("formalParameterArg", vec![node("accessibilityModifier", vec![token("token", modifier)]), node("assignable", vec![token("identifier", "field")])]);
        let mut sink = MemberSink::default();
        parameter_property(&argument, &mut sink);
        sink.members.iter().map(|member| member.flags).collect()
    }

    #[test]
    fn a_public_parameter_property_is_visible_and_a_private_or_protected_one_is_hidden() {
        assert_eq!(flags_of("public"), [0]);
        assert_eq!(flags_of("private"), [Member::HIDDEN]);
        assert_eq!(flags_of("protected"), [Member::HIDDEN]);
    }

    #[test]
    fn a_parameter_without_an_access_modifier_is_no_member() {
        let argument = node("formalParameterArg", vec![node("assignable", vec![token("identifier", "plain")])]);
        let mut sink = MemberSink::default();
        parameter_property(&argument, &mut sink);
        assert!(sink.members.is_empty());
    }
}
