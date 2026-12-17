//! What the JDK documents about methods that may return null, as a table written from the Javadoc.
//! A call is matched by the simple name of its receiver's declared type, the method name and the
//! argument count, so only a receiver that this file declares or names (such as `System`) is
//! known; any other receiver is left alone.
use super::flow::{CHECKS, Call, call};
use super::model::{Method, Type};
use super::regex_group;
use super::syntax::{self, first, scan};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const GET: &str = "get/1";
const GET_PROPERTY: &str = "getProperty/1";
const MAPS: [&str; 12] = [
    "Map",
    "HashMap",
    "TreeMap",
    "LinkedHashMap",
    "SortedMap",
    "NavigableMap",
    "ConcurrentMap",
    "ConcurrentHashMap",
    "WeakHashMap",
    "IdentityHashMap",
    "Hashtable",
    "EnumMap",
];
const QUEUES: [&str; 7] = [
    "Queue",
    "Deque",
    "ArrayDeque",
    "LinkedList",
    "PriorityQueue",
    "BlockingQueue",
    "BlockingDeque",
];
const REFERENCES: [&str; 4] = ["Reference", "WeakReference", "SoftReference", "PhantomReference"];

/// The methods that return null, written `name/arity`, for each group of receiver types.
const MODELS: [(&[&str], &[&str]); 12] = [
    (
        &MAPS,
        &[GET, "put/2", "remove/1", "putIfAbsent/2", "replace/2"],
    ),
    (&["Properties"], &[GET_PROPERTY, GET]),
    (&["System"], &[GET_PROPERTY, "getenv/1"]),
    (
        &["Class"],
        &[
            "getResource/1",
            "getResourceAsStream/1",
            "getPackage/0",
            "getEnclosingClass/0",
            "getDeclaringClass/0",
            "getSuperclass/0",
            "getCanonicalName/0",
            "getClassLoader/0",
        ],
    ),
    (
        &["ClassLoader"],
        &["getResource/1", "getResourceAsStream/1", "getParent/0"],
    ),
    (
        &["Throwable"],
        &["getMessage/0", "getLocalizedMessage/0", "getCause/0"],
    ),
    (&REFERENCES, &["get/0"]),
    (
        &QUEUES,
        &[
            "poll/0",
            "peek/0",
            "pollFirst/0",
            "pollLast/0",
            "peekFirst/0",
            "peekLast/0",
        ],
    ),
    (&["BufferedReader"], &["readLine/0"]),
    (&["File"], &["getParent/0", "getParentFile/0", "list/0"]),
    (&["Path"], &["getParent/0", "getFileName/0", "getRoot/0"]),
    (&["Matcher"], &["group/1"]),
];

/// Methods whose second argument is a default that may be null, with the receivers they exist on.
const DEFAULTED: [(&str, &[&str]); 2] = [
    (
        "getOrDefault/2",
        &[
            "Map",
            "HashMap",
            "TreeMap",
            "LinkedHashMap",
            "ConcurrentHashMap",
        ],
    ),
    ("getProperty/2", &["System", "Properties"]),
];

/// Whether `expression` is a call of a JDK method that may return null, on a receiver whose type
/// is known from this file, and that the method does not check.
pub(super) fn nullable(expression: &SyntaxNode, ty: &Type<'_>, method: &Method<'_>) -> bool {
    let Some(found) = call(expression) else {
        return false;
    };
    if found.receiver.is_empty() {
        return false;
    }
    receiver_type(&found.receiver, ty, method)
        .is_some_and(|receiver| {
            returns_null(&receiver, &found)
                && !named_class_package(&found)
                && !checked(&found, method)
                && !regex_group::required(&found, ty, method)
        })
}

/// `Name.class.getPackage()` on a class literal of a named class: only array, primitive and `void`
/// classes have no package (and since Java 9 the unnamed package is a `Package` too).
fn named_class_package(found: &Call<'_>) -> bool {
    let Some(name) = found.receiver.strip_suffix(".class") else {
        return false;
    };
    found.name == "getPackage"
        && !name.contains('[')
        && name != "void"
        && !super::calls::PRIMITIVES.contains(&name)
}

fn returns_null(receiver: &str, call: &Call<'_>) -> bool {
    let key = format!("{}/{}", call.name, call.args.len());
    let modelled = MODELS
        .iter()
        .any(|(types, methods)| types.contains(&receiver) && methods.contains(&key.as_str()));
    modelled
        || DEFAULTED.iter().any(|(name, types)| {
            *name == key && types.contains(&receiver) && syntax::is_null(call.args[1])
        })
}

fn receiver_type(receiver: &str, ty: &Type<'_>, method: &Method<'_>) -> Option<String> {
    if receiver.ends_with(".class") {
        return Some("Class".to_owned());
    }
    let written = declared(receiver, ty, method)
        .or_else(|| (receiver == "System").then(|| receiver.to_owned()))?;
    Some(family(written))
}

/// Maps every exception or error class name to `Throwable`, which declares the methods.
fn family(name: String) -> String {
    if name.ends_with("Exception") || name.ends_with("Error") {
        "Throwable".to_owned()
    } else {
        name
    }
}

/// Whether `method` compares the call's text with null, passes it to a null check, or asks its
/// receiver whether it holds a key.
fn checked(found: &Call<'_>, method: &Method<'_>) -> bool {
    let written = text(found.node);
    syntax::expressions(method.body)
        .into_iter()
        .any(|expression| {
            let parts = &expression.children;
            let operator = syntax::operator(expression);
            let compared = (operator == "==" || operator == "!=")
                && (text(&parts[0]) == written || text(&parts[2]) == written);
            compared || call(expression).is_some_and(|other| asks(&other, found, &written))
        })
}

fn asks(other: &Call<'_>, found: &Call<'_>, written: &str) -> bool {
    let membership = ["containsKey", "containsValue", "contains"].contains(&other.name.as_str())
        && other.receiver == found.receiver;
    // `computeIfAbsent(k, f)` and `put(k, value)` leave a mapping for `k`, so `get(k)` on the same
    // map finds it, unless the function or the value can be null.
    let stored = found.name == "get"
        && other.receiver == found.receiver
        && other.args.first().zip(found.args.first()).is_some_and(|(a, b)| text(a) == text(b))
        && other.args.get(1).is_some_and(|value| !text(value).contains("null"))
        && ["computeIfAbsent", "put"].contains(&other.name.as_str());
    let checks = CHECKS.contains(&other.name.as_str())
        && other.args.first().is_some_and(|arg| text(arg) == written);
    // `assertInstanceOf(type, value)` fails for a null value.
    let instance = other.name == "assertInstanceOf"
        && other.args.get(1).is_some_and(|arg| text(arg) == written);
    membership || stored || checks || instance
}

/// The simple name, without type arguments, of the declared type of `name`: a local, a parameter,
/// a catch parameter or a field.
fn declared(name: &str, ty: &Type<'_>, method: &Method<'_>) -> Option<String> {
    local(name, method)
        .or_else(|| {
            method
                .params
                .iter()
                .find(|param| param.name == name)
                .and_then(|param| first(param.node, "typeType"))
                .map(simple)
        })
        .or_else(|| {
            ty.fields
                .iter()
                .find(|field| field.name == name || format!("this.{}", field.name) == name)
                .map(|field| simple(field.type_node))
        })
}

fn local(name: &str, method: &Method<'_>) -> Option<String> {
    for declaration in scan(method.body, &["localVariableDeclaration", "catchClause"]) {
        let named = visits(declaration, &|kind| kind == "variableDeclaratorId")
            .iter()
            .any(|visit| text(visit.node) == name);
        let written = syntax::first_descendant(declaration, "typeType", &[])
            .or_else(|| syntax::first_descendant(declaration, "catchType", &[]));
        if let (true, Some(found)) = (named, written) {
            return Some(simple(found));
        }
    }
    None
}

fn simple(node: &SyntaxNode) -> String {
    let bare = syntax::base_name(node);
    bare.rsplit('.').next().unwrap_or_default().to_owned()
}
