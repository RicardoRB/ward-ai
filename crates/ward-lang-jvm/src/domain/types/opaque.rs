//! Proves that the text of an object of a project class holds nothing of its content: neither the
//! class nor a superclass or subclass writes a `toString`, by hand or through an annotation, so it
//! is the `Name@hash` of `Object`. Every step that is not known fails the proof.
//!
//! The classes of the index do not show a local or an anonymous class, so each file also gives a
//! [`Declaration`] for every class it declares anywhere.
use super::model::{JvmClass, Kind};
use super::scope::{Imports, qualified};
use super::syntax::{child, children, find, has_token, text, token};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;

const OBJECT: &str = "java.lang.Object";

/// The interfaces that change nothing in how an object is written; another library interface, such
/// as `CharSequence`, may let a logger write the content.
const SILENT_INTERFACES: [&str; 3] = ["java.io.Serializable", "java.lang.Cloneable", "java.lang.Comparable"];

/// The annotations of `java.lang` that may stand on a class without an import.
const LANG_ANNOTATIONS: [&str; 3] = ["java.lang.Deprecated", "java.lang.SafeVarargs", "java.lang.SuppressWarnings"];

/// The annotations of a class that write no `toString` into it. An annotation not listed may.
const INERT_ANNOTATIONS: [&str; 7] = ["javax.persistence.", "jakarta.persistence.", "com.fasterxml.jackson.annotation.", "com.fasterxml.jackson.databind.annotation.", "org.springframework.stereotype.", "org.springframework.validation.annotation.", "lombok."];

/// Simple names of the annotations of each of [`INERT_ANNOTATIONS`], by the same position.
const INERT_NAMES: [&[&str]; 7] = [PERSISTENCE, PERSISTENCE, JACKSON, DATABIND, STEREOTYPES, &["Validated"], LOMBOK];

const PERSISTENCE: &[&str] = &[
    "Access", "AttributeOverride", "AttributeOverrides", "Cacheable", "DiscriminatorColumn", "DiscriminatorValue", "Embeddable", "Entity", "EntityListeners", "IdClass",
    "Inheritance", "MappedSuperclass", "NamedEntityGraph", "NamedQueries", "NamedQuery", "SecondaryTable", "SequenceGenerator", "Table", "TableGenerator",
];
/// `@JsonSubTypes`, `@JsonTypeInfo` and `@JsonDeserialize` are left out: they may choose another
/// class for the object, also one of a library, and that class may have a `toString`.
const JACKSON: &[&str] = &["JsonAutoDetect", "JsonIgnoreProperties", "JsonInclude", "JsonPropertyOrder", "JsonRootName", "JsonTypeName"];
const DATABIND: &[&str] = &["JsonNaming", "JsonSerialize"];
const STEREOTYPES: &[&str] = &["Component", "Repository", "Service"];
/// The Lombok annotations that generate no `toString` of the class itself; `@Data`, `@Value` and
/// `@ToString` do.
const LOMBOK: &[&str] = &["AllArgsConstructor", "Builder", "EqualsAndHashCode", "Getter", "NoArgsConstructor", "RequiredArgsConstructor", "Setter"];

/// A class that a file declares, as far as its text is concerned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Declaration {
    /// The binary name of a Java class that is no local and no anonymous class; else empty.
    pub binary: String,
    /// The simple name of what it extends, empty when it extends nothing.
    pub parent: String,
    /// Its simple name, empty for an anonymous class.
    pub name: String,
    /// Whether it may write its content into its text.
    pub textual: bool,
    /// The simple names that must not name a type of the project for the class not to be textual:
    /// an annotation that an import on demand gives would be hidden by it.
    pub unshadowed: Vec<String>,
}

impl Declaration {
}

/// The declarations of the Java unit `tree`.
pub(super) fn java_declarations(tree: &SyntaxNode) -> Vec<Declaration> {
    let imports = Imports::of(tree);
    let mut reader = JavaReader { imports: &imports, found: Vec::new() };
    reader.walk(tree, &[], Some(&qualified(&imports.package, "")));
    reader.found
}

struct JavaReader<'a> {
    imports: &'a Imports,
    found: Vec<Declaration>,
}

impl JavaReader<'_> {
    /// Reads `node`, whose holder has the modifiers `modifiers`; `prefix` starts the binary name of
    /// a member class declared here, none inside a body of code.
    fn walk(&mut self, node: &SyntaxNode, modifiers: &[&SyntaxNode], prefix: Option<&str>) {
        let mut inner = prefix.map(str::to_owned);
        match node.kind.as_str() {
            "classDeclaration" => inner = self.class(node, modifiers, prefix),
            "interfaceDeclaration" | "enumDeclaration" | "recordDeclaration" => {
                inner = prefix.map(|prefix| format!("{prefix}{}$", name_of_declaration(node)));
            }
            "block" | "expression" | "classCreatorRest" | "enumConstant" => inner = None,
            _ => {}
        }
        if matches!(node.kind.as_str(), "creator" | "innerCreator") {
            self.anonymous(node);
        }
        let own = modifiers_of_parts(node, modifiers);
        for part in node.children.iter() {
            self.walk(part, &own, inner.as_deref());
        }
    }

    fn class(&mut self, node: &SyntaxNode, modifiers: &[&SyntaxNode], prefix: Option<&str>) -> Option<String> {
        let name = name_of_declaration(node);
        let binary = prefix.map(|prefix| format!("{prefix}{name}"));
        let mut unshadowed = Vec::new();
        let annotated = modifiers.iter().filter_map(|modifier| find(modifier, "annotation")).any(|annotation| !self.inert(annotation, &mut unshadowed));
        let textual = annotated || child(node, "classBody").is_some_and(declares_to_string);
        self.found.push(Declaration { binary: binary.clone().unwrap_or_default(), parent: extended(node), name, textual, unshadowed });
        binary.map(|binary| format!("{binary}$"))
    }

    fn anonymous(&mut self, creator: &SyntaxNode) {
        let Some(body) = child(creator, "classCreatorRest").and_then(|rest| child(rest, "classBody")) else { return };
        let created = child(creator, "createdName").unwrap_or(creator);
        let parent = children(created, "identifier").last().map(|name| text(name)).unwrap_or_default();
        self.found.push(Declaration { binary: String::new(), parent, name: String::new(), textual: declares_to_string(body), unshadowed: Vec::new() });
    }

    /// Whether `annotation` is one that writes no `toString`; a name that an import on demand
    /// gives is added to `unshadowed`.
    fn inert(&self, annotation: &SyntaxNode, unshadowed: &mut Vec<String>) -> bool {
        let written = child(annotation, "qualifiedName").map(text).unwrap_or_default();
        if written.contains('.') {
            return listed(&written);
        }
        if let Some(imported) = self.imports.single_import(&written) {
            return listed(&imported);
        }
        let lang = format!("java.lang.{written}");
        let given = LANG_ANNOTATIONS.contains(&lang.as_str()) || self.imports.on_demand().iter().any(|package| listed(&format!("{package}.{written}")));
        if given {
            unshadowed.push(written);
        }
        given
    }
}

/// The modifiers that the parts of `node` have: the ones written in it, and for the node between a
/// member and its modifiers those of its holder.
fn modifiers_of_parts<'a>(node: &'a SyntaxNode, holder: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    if matches!(node.kind.as_str(), "memberDeclaration" | "interfaceMemberDeclaration" | "annotationTypeElementRest") {
        return holder.to_vec();
    }
    node.children.iter().filter(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier" | "variableModifier")).collect()
}

/// Takes nothing on trust from the `declarations` of a file of the text `text` that has a syntax
/// error: none of them is silent, and any name in it may be that of a class it extends.
pub(super) fn distrust(declarations: &mut Vec<Declaration>, text: &str) {
    for declaration in declarations.iter_mut() {
        declaration.textual = true;
    }
    let names: BTreeSet<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).filter(|word| !word.is_empty()).collect();
    declarations.extend(names.into_iter().map(|name| Declaration { binary: String::new(), parent: name.to_owned(), name: String::new(), textual: true, unshadowed: Vec::new() }));
}

/// Whether the annotation of the qualified name `name` is listed as writing no `toString`.
fn listed(name: &str) -> bool {
    LANG_ANNOTATIONS.contains(&name)
        || INERT_ANNOTATIONS.iter().zip(INERT_NAMES).any(|(package, names)| name.strip_prefix(package).is_some_and(|simple| names.contains(&simple)))
}

fn name_of_declaration(node: &SyntaxNode) -> String {
    child(node, "identifier").map(text).unwrap_or_default()
}

/// The simple name of the class that the `classDeclaration` `node` extends.
fn extended(node: &SyntaxNode) -> String {
    let mut parts = node.children.iter().skip_while(|part| token(part) != "extends").skip(1);
    let class = parts.next().and_then(|ty| find(ty, "classType"));
    class.and_then(|class| child(class, "typeIdentifier")).map(text).unwrap_or_default()
}

/// Whether the `classBody` declares a `toString` without parameters.
fn declares_to_string(body: &SyntaxNode) -> bool {
    children(body, "classBodyDeclaration")
        .into_iter()
        .filter_map(|declaration| child(declaration, "memberDeclaration"))
        .filter_map(|member| child(member, "methodDeclaration"))
        .any(|method| {
            child(method, "identifier").map(text).as_deref() == Some("toString")
                && child(method, "formalParameters").is_some_and(|parameters| parameters.children.iter().all(|part| part.children.is_empty()))
        })
}

/// The declarations of the Kotlin unit `tree`: every class that has a supertype may write its text,
/// as does every class that another name of one could extend.
pub(super) fn kotlin_declarations(tree: &SyntaxNode) -> Vec<Declaration> {
    let mut found = Vec::new();
    let mut pending = vec![tree];
    while let Some(node) = pending.pop() {
        let parents: Vec<String> = match node.kind.as_str() {
            "delegationSpecifier" => user_type(node).into_iter().collect(),
            "importHeader" if child(node, "importAlias").is_some() => identifiers(child(node, "identifier").unwrap_or(node)).pop().into_iter().collect(),
            "typeAlias" => child(node, "type").map(identifiers).unwrap_or_default(),
            _ => Vec::new(),
        };
        found.extend(parents.into_iter().map(|parent| Declaration { binary: String::new(), parent, name: String::new(), textual: true, unshadowed: Vec::new() }));
        pending.extend(node.children.iter().rev());
    }
    found
}

/// The last simple name of the type that a `delegationSpecifier` writes, without its arguments.
fn user_type(specifier: &SyntaxNode) -> Option<String> {
    let written = find(specifier, "userType")?;
    let last = *children(written, "simpleUserType").last()?;
    child(last, "simpleIdentifier").map(text)
}

/// The names written below `node`.
fn identifiers(node: &SyntaxNode) -> Vec<String> {
    if node.kind == "simpleIdentifier" {
        return vec![text(node)];
    }
    node.children.iter().filter(|c| !has_token(c, "import")).flat_map(identifiers).collect()
}

/// The declarations of every file of a project, by the class and by what they extend.
#[derive(Default)]
struct Declarations<'a> {
    by_binary: HashMap<&'a str, Vec<&'a Declaration>>,
    by_parent: HashMap<&'a str, Vec<&'a Declaration>>,
    /// The simple names of the types the project declares.
    types: HashSet<&'a str>,
}

/// The classes `classes` of a project, whose files give `declarations`, that write nothing of
/// their content: every object that a place of such a class can hold shows its identity alone.
/// The proof reads no more than this, so the digest of the project holds it and not the
/// declarations, and an edit that proves or disproves no class keeps the cached files.
pub(super) fn proven<'a>(classes: &'a HashMap<String, Arc<JvmClass>>, declarations: &[&'a Declaration]) -> BTreeSet<String> {
    let declared = Declarations::new(declarations, classes.keys().map(String::as_str));
    let textual_below = declared.textual_below();
    let mut silent = HashMap::new();
    let mut found = BTreeSet::new();
    for name in declared.by_binary.keys() {
        let open = |class: &Arc<JvmClass>| !class.is_final() && textual_below.contains(simple(name));
        if declared.ancestry_is_silent(classes, name, &mut silent) && !classes.get(*name).is_none_or(open) {
            found.insert((*name).to_owned());
        }
    }
    found
}

impl<'a> Declarations<'a> {
    fn new(declarations: &[&'a Declaration], binaries: impl Iterator<Item = &'a str>) -> Self {
        let mut found = Self { types: binaries.map(simple).collect(), ..Self::default() };
        for declaration in declarations {
            if !declaration.binary.is_empty() {
                found.by_binary.entry(&declaration.binary).or_default().push(declaration);
            }
            if !declaration.parent.is_empty() {
                found.by_parent.entry(&declaration.parent).or_default().push(declaration);
            }
        }
        found
    }

    /// Whether the class and every superclass up to `Object` are Java classes of the project that
    /// write no text. `known` keeps the answer for every class on the way.
    fn ancestry_is_silent(&self, classes: &'a HashMap<String, Arc<JvmClass>>, name: &'a str, known: &mut HashMap<&'a str, bool>) -> bool {
        let mut path = Vec::new();
        let mut current = name;
        let answer = loop {
            if current == OBJECT {
                break !path.is_empty();
            }
            if let Some(known) = known.get(current) {
                break *known;
            }
            // A class on the way counts as not silent until the walk ends, which ends a cycle.
            known.insert(current, false);
            path.push(current);
            match self.silent_parent(classes, current) {
                Some(parent) => current = parent,
                None => break false,
            }
        };
        for class in path {
            known.insert(class, answer);
        }
        answer
    }

    /// The superclass of the class `name`, when the class itself writes no text.
    fn silent_parent(&self, classes: &'a HashMap<String, Arc<JvmClass>>, name: &str) -> Option<&'a str> {
        let class = classes.get(name).filter(|class| class.kind == Kind::Class)?;
        if !self.is_silent(name) || !silent_interfaces(classes, class) {
            return None;
        }
        class.superclass.as_ref().map(|parent| parent.erased_name())
    }

    /// Whether one file of the project declares the class, and that declaration may not write its
    /// content. Two declarations of one name may not agree on what they extend.
    fn is_silent(&self, binary: &str) -> bool {
        matches!(self.by_binary.get(binary).map(Vec::as_slice), Some([only]) if self.writes_nothing(only))
    }

    fn writes_nothing(&self, declaration: &Declaration) -> bool {
        !declaration.textual && declaration.unshadowed.iter().all(|name| !self.types.contains(name.as_str()))
    }

    /// The simple names that a class extends, directly or not, which may write its content. Names
    /// are matched alone, so classes of the same name count together.
    fn textual_below(&self) -> HashSet<&'a str> {
        let mut parents_of: HashMap<&str, Vec<&'a str>> = HashMap::new();
        let mut pending = Vec::new();
        for (parent, heirs) in &self.by_parent {
            for heir in heirs {
                if !heir.name.is_empty() {
                    parents_of.entry(&heir.name).or_default().push(parent);
                }
            }
            if !heirs.iter().all(|heir| self.writes_nothing(heir)) {
                pending.push(*parent);
            }
        }
        let mut found = HashSet::new();
        while let Some(name) = pending.pop() {
            if found.insert(name) {
                pending.extend(parents_of.get(name).into_iter().flatten().copied());
            }
        }
        found
    }
}

/// The last simple name of a binary name.
fn simple(binary: &str) -> &str {
    binary.rsplit(['.', '$']).next().unwrap_or(binary)
}

/// Whether the class is one the sources declare whole, and every interface it has, directly or
/// not, changes nothing in how it is written.
fn silent_interfaces(classes: &HashMap<String, Arc<JvmClass>>, class: &JvmClass) -> bool {
    let mut pending: Vec<&str> = class.interfaces.iter().map(|ty| ty.erased_name()).collect();
    let mut seen = HashSet::new();
    let mut whole = !class.unresolved_supertype;
    while let Some(name) = pending.pop() {
        if SILENT_INTERFACES.contains(&name) || !seen.insert(name) {
            continue;
        }
        let found = classes.get(name).filter(|found| !found.unresolved_supertype);
        whole &= found.is_some();
        pending.extend(found.iter().flat_map(|found| found.interfaces.iter().map(|ty| ty.erased_name())));
    }
    whole
}
