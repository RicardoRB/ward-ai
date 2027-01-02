//! Checks on serializable classes and on the fields servlet-like classes keep.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{field_names, holder_modifiers};
use crate::domain::checks::jsyntax::{assignment_target, assignments};
use crate::domain::checks::members::{self, FIELD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// How many ancestors from the end the class and its body stand for an instance member.
const CLASS_BODY_FROM_END: usize = 3;
const CLASS_FROM_END: usize = 4;

const CLASS: &str = "classDeclaration";
const SERIALIZABLE: [&str; 2] = ["Serializable", "Externalizable"];
const RESTORERS: [&str; 2] = ["readObject", "readResolve"];
const CUSTOM: [&str; 2] = ["readObject", "writeObject"];
const SEVERAL: usize = 2;
const NOT_SERIALIZABLE: [&str; 32] = [
    "Thread",
    "InputStream",
    "OutputStream",
    "Reader",
    "Writer",
    "FileInputStream",
    "FileOutputStream",
    "FileReader",
    "FileWriter",
    "BufferedReader",
    "BufferedWriter",
    "PrintStream",
    "PrintWriter",
    "Socket",
    "ServerSocket",
    "Process",
    "ProcessBuilder",
    "Connection",
    "Statement",
    "PreparedStatement",
    "ResultSet",
    "Optional",
    "Stream",
    "Iterator",
    "Scanner",
    "Matcher",
    "ExecutorService",
    "ThreadLocal",
    "Lock",
    "ReentrantLock",
    "Timer",
    "Logger",
];
const SERVLETS: [&str; 2] = ["HttpServlet", "GenericServlet"];
const ACTIONS: [&str; 4] = [
    "Action",
    "DispatchAction",
    "LookupDispatchAction",
    "MappingDispatchAction",
];
const MUTABLE: [&str; 21] = [
    "List",
    "ArrayList",
    "LinkedList",
    "Map",
    "HashMap",
    "TreeMap",
    "LinkedHashMap",
    "Set",
    "HashSet",
    "TreeSet",
    "LinkedHashSet",
    "Collection",
    "Queue",
    "Deque",
    "ArrayDeque",
    "Vector",
    "Hashtable",
    "Date",
    "Calendar",
    "StringBuilder",
    "StringBuffer",
];

/// The simple name of a type text: `List` for `java.util.List<String>`.
pub fn simple(written: &str) -> String {
    let bare = match (written.find('<'), written.rfind('>')) {
        (Some(open), Some(close)) if close > open => {
            format!("{}{}", &written[..open], &written[close + 1..])
        }
        _ => written.to_owned(),
    };
    bare.rsplit('.').next().unwrap_or(&bare).to_owned()
}

fn extends_type(class: &SyntaxNode) -> Option<String> {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'extends'")
        .map(|pair| text(&pair[1]))
}

fn implemented(class: &SyntaxNode) -> Vec<String> {
    class
        .children
        .windows(2)
        .filter(|pair| pair[0].kind == "'implements'" && pair[1].kind == "typeList")
        .flat_map(|pair| pair[1].children.iter())
        .filter(|c| c.kind == "typeType")
        .map(|c| simple(&text(c)))
        .collect()
}

pub(crate) fn implements_serializable(class: &SyntaxNode) -> bool {
    implemented(class)
        .iter()
        .any(|name| SERIALIZABLE.contains(&name.as_str()))
}

pub(crate) fn field_members(class: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter_map(|member| {
            members::declaration(member)
                .filter(|d| d.kind == FIELD)
                .map(|d| (member, d))
        })
        .collect()
}

fn type_text(declaration: &SyntaxNode) -> String {
    declaration
        .children
        .iter()
        .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
        .map(text)
        .unwrap_or_default()
}

fn writes_in(member: &SyntaxNode, name: &str) -> usize {
    let qualified = format!(".{name}");
    assignments(member)
        .into_iter()
        .map(assignment_target)
        .filter(|target| target == name || target.ends_with(&qualified))
        .count()
}

fn transient_hits(class: &SyntaxNode) -> Vec<Hit> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    let mut hits = Vec::new();
    for (member, declaration) in field_members(class) {
        let modifiers = holder_modifiers(member);
        if !modifiers.iter().any(|m| m == "transient") || modifiers.iter().any(|m| m == "static") {
            continue;
        }
        for name in field_names(declaration) {
            let (mut writes, mut restores) = (0, 0);
            for other in members::members(body) {
                let count = writes_in(other, &name);
                let method = crate::domain::checks::jnodes::name(members::declaration_of(other));
                if RESTORERS.contains(&method.as_str()) {
                    restores += count;
                } else {
                    writes += count;
                }
            }
            if restores == 0 && writes >= SEVERAL {
                hits.push(Hit::with(member.span, name));
            }
        }
    }
    hits
}

/// A transient field of a serializable class written in several places but never restored.
pub fn transient_field_not_restored() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|v| implements_serializable(v.node))
            .flat_map(|v| transient_hits(v.node))
            .collect()
    })
}

fn handles_itself(class: &SyntaxNode) -> bool {
    if implemented(class).iter().any(|n| n == "Externalizable") {
        return true;
    }
    let Some(body) = members::body(class) else {
        return false;
    };
    members::members(body)
        .into_iter()
        .map(members::declaration_of)
        .filter(|d| d.kind == members::METHOD || d.kind == members::CONSTRUCTOR)
        .any(|d| CUSTOM.contains(&crate::domain::checks::jnodes::name(d).as_str()))
}

fn local_non_serializable(root: &SyntaxNode) -> BTreeSet<String> {
    visits(root, &|k| k == CLASS)
        .into_iter()
        .filter(|v| !implements_serializable(v.node) && extends_type(v.node).is_none())
        .map(|v| crate::domain::checks::jnodes::name(v.node))
        .collect()
}

fn field_type(declaration: &SyntaxNode) -> String {
    let written = type_text(declaration);
    if written.contains('[') {
        String::new()
    } else {
        simple(&written)
    }
}

/// A non-transient instance field of a serializable class whose type is known not to be.
pub fn bad_serializable_field() -> FindBoxed {
    Box::new(|root, _| {
        let local = local_non_serializable(root);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            if !implements_serializable(visit.node) || handles_itself(visit.node) {
                continue;
            }
            for (member, declaration) in field_members(visit.node) {
                let modifiers = holder_modifiers(member);
                let ty = field_type(declaration);
                let state = !modifiers.iter().any(|m| m == "transient" || m == "static");
                if state && (NOT_SERIALIZABLE.contains(&ty.as_str()) || local.contains(&ty)) {
                    hits.push(Hit::with(member.span, ty));
                }
            }
        }
        hits
    })
}

static STRUTS_IMPORT: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("^importorg.apache.struts.*"));
static SERVLET_IMPORT: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("^import(?:javax|jakarta).servlet.*"));

fn framework_import(root: &SyntaxNode, struts: bool) -> bool {
    let pattern = if struts { &STRUTS_IMPORT } else { &SERVLET_IMPORT };
    visits(root, &|k| k == "importDeclaration")
        .into_iter()
        .any(|v| pattern.is_whole_match(&text(v.node)))
}

fn is_framework(class: &SyntaxNode, imported: bool, struts: bool) -> bool {
    let superclass = extends_type(class).unwrap_or_default();
    let name = simple(&superclass);
    let named = if struts {
        ACTIONS.contains(&name.as_str())
    } else {
        SERVLETS.contains(&name.as_str())
    };
    let qualified = if struts {
        superclass.starts_with("org.apache.struts.")
    } else {
        superclass.contains("servlet.")
    };
    named && (imported || qualified)
}

fn servlet_reported(member: &SyntaxNode, declaration: &SyntaxNode, mutable: bool) -> bool {
    let modifiers = holder_modifiers(member);
    if modifiers.iter().any(|m| m == "static") {
        return false;
    }
    let is_mutable = MUTABLE.contains(&simple(&type_text(declaration)).as_str());
    if mutable {
        is_mutable
    } else {
        !is_mutable && !modifiers.iter().any(|m| m == "final")
    }
}

/// An instance field of a servlet or a Struts action.
pub fn servlet_field(struts: bool, mutable: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let imported = framework_import(root, struts);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            if !is_framework(visit.node, imported, struts) {
                continue;
            }
            for (member, declaration) in field_members(visit.node) {
                if servlet_reported(member, declaration, mutable) {
                    hits.push(Hit::with(member.span, field_names(declaration).join(",")));
                }
            }
        }
        hits
    })
}

fn outer_of<'a>(up: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    let size = up.len();
    let instance_member = size >= CLASS_FROM_END
        && up[size - 1].kind == "memberDeclaration"
        && up[size - 2].kind == "classBodyDeclaration"
        && up[size - CLASS_BODY_FROM_END].kind == "classBody"
        && up[size - CLASS_FROM_END].kind == CLASS
        && !holder_modifiers(up[size - 2]).iter().any(|m| m == "static");
    instance_member.then(|| up[size - CLASS_FROM_END])
}

/// A serializable inner (non-static member) class.
pub fn inner_serializable(outer_serializable: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|v| implements_serializable(v.node))
            .filter(|v| {
                outer_of(&v.ancestors).is_some_and(|outer| {
                    if outer_serializable {
                        implements_serializable(outer)
                    } else {
                        !implements_serializable(outer) && extends_type(outer).is_none()
                    }
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn is_static_initializer(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| c.kind == "block")
        && member.children.iter().any(|c| c.kind == "'static'")
}

fn static_writes(
    class: &SyntaxNode,
    member: &SyntaxNode,
    name: &str,
    mode: &str,
    types: &Builtin,
) -> bool {
    let Some(body) = members::body(class) else {
        return false;
    };
    let declaration = members::declaration_of(member);
    let mut in_initializers = usize::from(text(member).contains('='));
    let mut elsewhere = 0;
    for other in members::members(body) {
        let writes = writes_in(other, name);
        if is_static_initializer(other) {
            in_initializers += writes;
        } else {
            elsewhere += writes;
        }
    }
    match mode {
        "outside" => elsewhere > 0,
        "initializer" => elsewhere == 0 && in_initializers >= SEVERAL,
        _ => types.is_match(&type_text(declaration)),
    }
}

/// A public or protected static field that is not final, by how it is written.
pub fn static_field_writes(mode: String, types: Builtin) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            for (member, declaration) in field_members(visit.node) {
                let modifiers = holder_modifiers(member);
                let has = |name: &str| modifiers.iter().any(|m| m == name);
                if !(has("static") && !has("final") && (has("public") || has("protected"))) {
                    continue;
                }
                hits.extend(
                    field_names(declaration)
                        .into_iter()
                        .filter(|name| static_writes(visit.node, member, name, &mode, &types))
                        .map(|name| Hit::with(member.span, name)),
                );
            }
        }
        hits
    })
}
