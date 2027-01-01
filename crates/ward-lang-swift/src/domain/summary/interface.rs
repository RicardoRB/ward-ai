//! What the public declarations of a file expose, for `redundant-public-accessibility`: the names
//! their signatures write, the conformances and protocol requirements that make a member a witness,
//! and the declarations that something else than a spelled name keeps public. The facts are entries
//! among the used names of the summary, each with a prefix that no identifier has.
use super::{IDENTIFIER, TYPE_NAMES, last_component};
use crate::domain::checks::trees::text_of;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A type name a public signature writes: `api:type:<chain>:<name>`.
const TYPE_FACT: &str = "api:type";
/// A name a default value or an inlinable body writes: `api:value:<chain>:<name>`.
const VALUE_FACT: &str = "api:value";
const BODIES: [&str; 7] = [
    "function_body",
    "code_block",
    "getter_setter_block",
    "getter_setter_keyword_block",
    "willSet_didSet_block",
    "initializer_body",
    "deinitializer_declaration",
];
const TYPE_BODIES: [&str; 4] = ["class_body", "struct_body", "protocol_body", "extension_body"];
const DECLARATIONS: [&str; 17] = [
    "actor_declaration",
    "class_declaration",
    "constant_declaration",
    "enum_declaration",
    "extension_declaration",
    "function_declaration",
    "initializer_declaration",
    "protocol_associated_type_declaration",
    "protocol_declaration",
    "protocol_initializer_declaration",
    "protocol_method_declaration",
    "protocol_property_declaration",
    "protocol_subscript_declaration",
    "struct_declaration",
    "subscript_declaration",
    "typealias_declaration",
    "variable_declaration",
];
/// The nodes that hold the modifiers and attributes of the declaration around them.
const HEADS: [&str; 7] = [
    "function_head",
    "initializer_head",
    "subscript_head",
    "variable_declaration_head",
    "constant_declaration_head",
    "declaration_modifiers",
    "declaration_modifier",
];
const ENUM_STYLES: [&str; 2] = ["union_style_enum", "raw_value_style_enum"];
/// Attributes whose declaration something that spells no Swift name calls.
const RUNTIME_ATTRIBUTES: [&str; 6] = ["objc", "objcMembers", "IBAction", "IBOutlet", "IBDesignable", "IBInspectable"];
/// Attributes of a type whose members the compiler requires to be as visible as the type.
const COMPILER_ATTRIBUTES: [&str; 4] = ["propertyWrapper", "resultBuilder", "dynamicMemberLookup", "dynamicCallable"];
const INLINABLE_ATTRIBUTES: [&str; 2] = ["inlinable", "usableFromInline"];

/// The public declaration around the ones being read.
#[derive(Clone, Default)]
struct Around {
    /// The places of the reportable declarations around, outermost first.
    chain: Vec<String>,
    /// The name of the type or extension whose member this is.
    owner: String,
    /// Whether a member with no access modifier is public here: a requirement of a public
    /// protocol, a member of a `public extension`, a case of a public enum.
    implicit: bool,
    /// Whether the access of the type around hides even what says `public`.
    hidden: bool,
}

/// The access a declaration writes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Public,
    Hidden,
    Unwritten,
}

#[derive(Default)]
struct Head {
    access: Option<Access>,
    attributes: Vec<String>,
    overrides: bool,
}

/// The facts of the file whose tree is `root`.
pub(super) fn facts(root: &SyntaxNode) -> BTreeSet<String> {
    let mut facts = BTreeSet::new();
    walk(root, &Around::default(), &mut facts);
    shared(facts)
}

/// The kinds of fact that end in a name after what several of them share.
const LISTS: [&str; 7] = ["api:type:", "api:value:", "api:super:", "conforms:", "member:", "owner:", "requires:"];

/// Joins the facts that differ only in their last name, `kind:shared:one,two`, so that what they
/// share is held once.
fn shared(facts: BTreeSet<String>) -> BTreeSet<String> {
    let mut lists: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut joined = BTreeSet::new();
    for fact in &facts {
        match fact.rsplit_once(':').filter(|_| LISTS.iter().any(|kind| fact.starts_with(kind))) {
            Some((shared, name)) => lists.entry(shared).or_default().push(name),
            None => {
                joined.insert(fact.clone());
            }
        }
    }
    joined.extend(lists.into_iter().map(|(shared, names)| format!("{shared}:{}", names.join(","))));
    joined
}

fn walk(node: &SyntaxNode, around: &Around, facts: &mut BTreeSet<String>) {
    if DECLARATIONS.contains(&node.kind.as_str()) {
        declaration(node, around, facts);
        return;
    }
    if node.kind == "union_style_enum_case_clause" {
        if around.implicit && !around.hidden {
            names(node, &mut |name| add(facts, TYPE_FACT, &around.chain, name));
        }
        return;
    }
    if BODIES.contains(&node.kind.as_str()) {
        return;
    }
    node.children.iter().for_each(|child| walk(child, around, facts));
}

fn declaration(node: &SyntaxNode, around: &Around, facts: &mut BTreeSet<String>) {
    let head = head(node);
    let access = head.access.unwrap_or(Access::Unwritten);
    let public = !around.hidden && (access == Access::Public || access == Access::Unwritten && around.implicit);
    let is_type = matches!(node.kind.as_str(), "class_declaration" | "struct_declaration" | "enum_declaration" | "protocol_declaration" | "actor_declaration");
    let extension = node.kind == "extension_declaration";
    let name = if extension { extended_name(node) } else { declared_name(node) };
    type_facts(node, name.as_deref(), access == Access::Public, facts);
    let mut chain = around.chain.clone();
    if let Some(place) = name_node(node).filter(|_| access == Access::Public && !extension) {
        let place = format!("{}.{}", place.span.start_line(), place.span.start_column());
        declared_facts(&place, &head, &around.owner, facts);
        chain.push(place);
    }
    if public && !around.owner.is_empty() {
        facts.extend(name.iter().map(|member| format!("member:{}:{member}", around.owner)));
    }
    if head.attributes.iter().any(|a| INLINABLE_ATTRIBUTES.contains(&a.as_str())) {
        all_identifiers(node, &mut |name| add(facts, VALUE_FACT, &[], name));
    }
    if public {
        signature(node, &chain, facts);
        // a property wrapper or result builder that a public declaration names is part of it
        head.attributes.iter().for_each(|attribute| add(facts, TYPE_FACT, &chain, attribute));
    }
    if let Some(name) = name.as_deref().filter(|_| is_type) {
        let compiler = head.attributes.iter().filter(|a| COMPILER_ATTRIBUTES.contains(&a.as_str()));
        compiler.for_each(|attribute| {
            facts.insert(format!("conforms:{name}:@{attribute}"));
        });
    }
    if is_type || extension {
        let inside = Around {
            chain,
            owner: name.unwrap_or_default(),
            implicit: public && (node.kind == "protocol_declaration" || node.kind == "enum_declaration") || extension && access == Access::Public,
            hidden: around.hidden || !extension && !public,
        };
        node.children.iter().for_each(|child| members(child, &inside, facts));
    }
}

/// What an inheritance clause and a declaration of a protocol or class say of `name`. Only a public
/// protocol makes its witnesses public.
fn type_facts(node: &SyntaxNode, name: Option<&str>, public: bool, facts: &mut BTreeSet<String>) {
    conformances(node, name, facts);
    if node.kind == "protocol_declaration" && public {
        requirements(node, name.unwrap_or_default(), facts);
    }
    if node.kind == "class_declaration" {
        facts.extend(name.map(|name| format!("class:{name}")));
    }
}

/// What the head of the public declaration at `place`, a member of `owner` unless that is empty,
/// says of it.
fn declared_facts(place: &str, head: &Head, owner: &str, facts: &mut BTreeSet<String>) {
    if head.attributes.iter().any(|a| RUNTIME_ATTRIBUTES.contains(&a.as_str())) {
        facts.insert(format!("pinned:{place}"));
    }
    if head.overrides {
        facts.insert(format!("override:{place}"));
    }
    if !owner.is_empty() {
        facts.insert(format!("owner:{owner}:{place}"));
    }
}

/// Walks the members below `node`, a part of a type declaration.
fn members(node: &SyntaxNode, inside: &Around, facts: &mut BTreeSet<String>) {
    if TYPE_BODIES.contains(&node.kind.as_str()) || ENUM_STYLES.contains(&node.kind.as_str()) {
        node.children.iter().for_each(|child| walk(child, inside, facts));
    }
}

fn add(facts: &mut BTreeSet<String>, kind: &str, chain: &[String], name: &str) {
    facts.insert(format!("{kind}:{}:{name}", chain.join(",")));
}

fn head(node: &SyntaxNode) -> Head {
    let mut head = Head::default();
    read_head(node, &mut head);
    head
}

fn read_head(node: &SyntaxNode, head: &mut Head) {
    for child in &node.children {
        match child.kind.as_str() {
            "access_level_modifier" => {
                let written = compact_text(child);
                // `private(set)` hides only the setter
                if !written.contains("(set)") {
                    head.access = Some(if written == "public" || written == "open" { Access::Public } else { Access::Hidden });
                }
            }
            "attributes" => all_identifiers(child, &mut |name| head.attributes.push(name.to_owned())),
            "'override'" => head.overrides = true,
            kind if HEADS.contains(&kind) => read_head(child, head),
            _ => {}
        }
    }
}

fn compact_text(node: &SyntaxNode) -> String {
    text_of(node).split_whitespace().collect()
}

fn all_identifiers(node: &SyntaxNode, found: &mut impl FnMut(&str)) {
    if node.kind == IDENTIFIER
        && let Some(name) = node.fields.get("text")
    {
        found(name);
    }
    node.children.iter().for_each(|child| all_identifiers(child, found));
}

/// The identifiers below `node`, parameter names and bodies left out.
fn names(node: &SyntaxNode, found: &mut impl FnMut(&str)) {
    if BODIES.contains(&node.kind.as_str()) || matches!(node.kind.as_str(), "external_parameter_name" | "local_parameter_name" | "attributes") {
        return;
    }
    if node.kind == IDENTIFIER
        && let Some(name) = node.fields.get("text")
    {
        found(name);
    }
    node.children.iter().for_each(|child| names(child, found));
}

/// The names the signature of `node` writes; those of default values are exposed to every caller.
fn signature(node: &SyntaxNode, chain: &[String], facts: &mut BTreeSet<String>) {
    let property = matches!(node.kind.as_str(), "constant_declaration" | "variable_declaration");
    let container = matches!(node.kind.as_str(), "class_declaration" | "struct_declaration" | "enum_declaration" | "actor_declaration" | "extension_declaration");
    // a type may conform to a protocol that is not public, so only its generics are exposed; a
    // superclass is told apart by the engine, which knows the classes of the project
    for child in &node.children {
        match child.kind.as_str() {
            "type_inheritance_clause" if node.kind == "class_declaration" => superclass(child, chain, facts),
            "type_inheritance_clause" if container => {}
            kind if TYPE_BODIES.contains(&kind) || ENUM_STYLES.contains(&kind) || TYPE_NAMES.contains(&kind) => {}
            _ if property => property_types(child, chain, facts),
            _ => signature_part(child, chain, facts),
        }
    }
}

/// The names of the inheritance clause of a class: the superclass is among the listed types, and
/// their generic arguments are types the class exposes.
fn superclass(node: &SyntaxNode, chain: &[String], facts: &mut BTreeSet<String>) {
    if node.kind == "generic_argument_clause" {
        names(node, &mut |name| add(facts, TYPE_FACT, chain, name));
        return;
    }
    if node.kind == IDENTIFIER
        && let Some(name) = node.fields.get("text")
    {
        add(facts, "api:super", chain, name);
    }
    node.children.iter().for_each(|child| superclass(child, chain, facts));
}

fn signature_part(node: &SyntaxNode, chain: &[String], facts: &mut BTreeSet<String>) {
    if BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "default_argument_clause" {
        names(node, &mut |name| add(facts, VALUE_FACT, chain, name));
        return;
    }
    // a result builder or property wrapper of a parameter is part of the signature
    if node.kind == "attributes" {
        all_identifiers(node, &mut |name| add(facts, TYPE_FACT, chain, name));
        return;
    }
    if matches!(node.kind.as_str(), "external_parameter_name" | "local_parameter_name" | "function_name") {
        return;
    }
    if node.kind == IDENTIFIER
        && let Some(name) = node.fields.get("text")
    {
        add(facts, TYPE_FACT, chain, name);
    }
    node.children.iter().for_each(|child| signature_part(child, chain, facts));
}

/// A stored property exposes its written type, or without one the names its value is inferred from.
fn property_types(node: &SyntaxNode, chain: &[String], facts: &mut BTreeSet<String>) {
    if node.kind == "pattern_initializer" {
        let written = crate::domain::checks::trees::descendants(node, "type_annotation");
        if written.is_empty() {
            for initializer in node.children.iter().filter(|c| c.kind == "initializer") {
                names(initializer, &mut |name| add(facts, TYPE_FACT, chain, name));
            }
        } else {
            written.into_iter().for_each(|annotation| names(annotation, &mut |name| add(facts, TYPE_FACT, chain, name)));
        }
        return;
    }
    if node.kind == "type_annotation" {
        names(node, &mut |name| add(facts, TYPE_FACT, chain, name));
        return;
    }
    node.children.iter().for_each(|child| property_types(child, chain, facts));
}

/// The names each type or extension lists in its inheritance clause.
fn conformances(node: &SyntaxNode, owner: Option<&str>, facts: &mut BTreeSet<String>) {
    let Some(owner) = owner else {
        return;
    };
    let clause = |child: &SyntaxNode| child.kind == "type_inheritance_clause";
    let styles = node.children.iter().filter(|c| ENUM_STYLES.contains(&c.kind.as_str())).flat_map(|c| c.children.iter());
    for found in node.children.iter().chain(styles).filter(|c| clause(c)) {
        inherited(found, &mut |name| {
            facts.insert(format!("conforms:{owner}:{name}"));
        });
    }
}

/// The last component of each inherited type, without its generic arguments.
fn inherited(node: &SyntaxNode, found: &mut impl FnMut(&str)) {
    if node.kind == "type_identifier" {
        // the attributes of the item, as `@unchecked`, are not part of the name
        let written = compact_text(node);
        let base = written.split(['<', '&']).next().unwrap_or(&written);
        found(last_component(base));
        return;
    }
    node.children.iter().for_each(|child| inherited(child, found));
}

/// The names a protocol requires its conformers to declare.
fn requirements(node: &SyntaxNode, protocol: &str, facts: &mut BTreeSet<String>) {
    facts.insert(format!("protocol:{protocol}"));
    for body in node.children.iter().filter(|c| c.kind == "protocol_body") {
        for member in body.children.iter().filter(|c| c.kind == "protocol_member") {
            required(member, &mut |name| {
                facts.insert(format!("requires:{protocol}:{name}"));
            });
        }
    }
}

fn required(node: &SyntaxNode, found: &mut impl FnMut(&str)) {
    if node.kind == "protocol_initializer_declaration" {
        found("init");
        return;
    }
    if matches!(node.kind.as_str(), "function_name" | "variable_name" | "typealias_name") {
        found(&compact_text(node));
        return;
    }
    node.children.iter().for_each(|child| required(child, found));
}

fn name_node(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if matches!(node.kind.as_str(), "constant_declaration" | "variable_declaration") {
        return node
            .children
            .iter()
            .find(|c| c.kind == "variable_name")
            .or_else(|| super::initializers(node).first().and_then(|i| i.children.iter().find(|c| c.kind == "pattern")).and_then(super::first_identifier));
    }
    if node.kind == "function_declaration" {
        return node.children.iter().find(|c| c.kind == "function_name");
    }
    if node.kind == "protocol_property_declaration" {
        return node.children.iter().find(|c| c.kind == "variable_name");
    }
    super::name_of(node)
}

fn declared_name(node: &SyntaxNode) -> Option<String> {
    if node.kind == "protocol_method_declaration" {
        return node.children.iter().find(|c| c.kind == "function_name").map(compact_text);
    }
    name_node(node).map(compact_text)
}

fn extended_name(node: &SyntaxNode) -> Option<String> {
    let written = node.children.iter().find(|c| c.kind == "type_identifier").map(compact_text)?;
    Some(last_component(written.split('<').next().unwrap_or(&written)).to_owned())
}
