//! Checks of calls into APIs that the target declares restricted, internal or pointless: an
//! `@RestrictedApi` call, a JDK-internal import or call, a constant null check and an empty mock
//! verification.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::finder_checks::Hit;
use crate::domain::checks::type_compat::{EXPRESSION, expressions};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const ANNOTATION: &str = "com.google.errorprone.annotations.RestrictedApi";
const DECLARATIONS: [&str; 8] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "methodDeclaration",
    "constructorDeclaration",
    "genericMethodDeclaration",
    "genericConstructorDeclaration",
];
const ALLOWLISTS: [&str; 4] = [
    "allowlistAnnotations",
    "whitelistAnnotations",
    "allowlistWithWarningAnnotations",
    "whitelistWithWarningAnnotations",
];

/// Finds the places, with their `{value}`, of a check that reads the unit and its type facts.
pub type UnitTypedFind =
    Box<dyn Fn(&SyntaxNode, &SourceUnit, &UnitTypeFacts) -> Vec<Hit> + Send + Sync>;

/// A check that reports its message at each place its finder returns, given the facts of a unit.
pub struct UnitTypedCheck {
    message: String,
    need: FactNeed,
    find: UnitTypedFind,
}

impl UnitTypedCheck {
    /// A check with the message of the rule, what it reads and its finder.
    #[must_use]
    pub fn new(message: String, need: FactNeed, find: UnitTypedFind) -> Self {
        Self {
            message,
            need,
            find,
        }
    }
}

impl RuleCheck for UnitTypedCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        (self.find)(root, unit, types)
            .into_iter()
            .map(|hit| RuleMatch::at(hit.span, self.message.replace("{value}", &hit.value)))
            .collect()
    }
}

/// What `restricted-api` reads.
#[must_use]
pub fn restricted_need() -> FactNeed {
    let mut kinds: Vec<&str> = DECLARATIONS.to_vec();
    kinds.push(EXPRESSION);
    FactNeed::of(&kinds, &[FactKind::Call, FactKind::Annotations])
}

/// A call to a method annotated `@RestrictedApi` outside every place the annotation allows.
pub fn restricted_api() -> UnitTypedFind {
    Box::new(|root, unit, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| text(visit.node).ends_with(')'))
            .filter_map(|visit| {
                let target = types.call_target(&visit.node.span)?;
                restricted(&visit.ancestors, target, unit.path(), types)
                    .then(|| Hit::with(visit.node.span, explanation(target)))
            })
            .collect()
    })
}

fn values<'a>(target: &'a CallTarget, element: &str) -> &'a [String] {
    target
        .annotation_values
        .get(&format!("{ANNOTATION}#{element}"))
        .map_or(&[], Vec::as_slice)
}

fn restricted(
    ancestors: &[&SyntaxNode],
    target: &CallTarget,
    path: &str,
    types: &UnitTypeFacts,
) -> bool {
    if !target.annotations.iter().any(|a| a == ANNOTATION) {
        return false;
    }
    let allowed: BTreeSet<&str> = ALLOWLISTS
        .iter()
        .flat_map(|element| values(target, element))
        .map(String::as_str)
        .collect();
    values(target, "allowedPaths").is_empty()
        && !values(target, "allowedInTestonlyTargets").iter().any(|v| v == "true")
        && !allowed_on_path(values(target, "allowedOnPath"), path)
        && !enclosed_by(ancestors, &allowed, types)
}

fn allowed_on_path(patterns: &[String], path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    patterns.iter().any(|regex| match JavaRegex::new(regex) {
        // An invalid pattern allows the path, as it cannot be told apart from a broad one.
        Err(_) => true,
        Ok(compiled) => {
            compiled.is_whole_match(path)
                || compiled.is_whole_match(&format!("/{path}"))
                || compiled.is_whole_match(file)
        }
    })
}

fn enclosed_by(ancestors: &[&SyntaxNode], names: &BTreeSet<&str>, types: &UnitTypeFacts) -> bool {
    !names.is_empty()
        && ancestors
            .iter()
            .filter(|node| DECLARATIONS.contains(&node.kind.as_str()))
            .any(|node| {
                types
                    .at(&node.span)
                    .annotations
                    .iter()
                    .any(|a| names.contains(a.as_str()))
            })
}

fn explanation(target: &CallTarget) -> String {
    values(target, "explanation")
        .first()
        .cloned()
        .unwrap_or_else(|| target.name.clone())
}

const INTERNAL: [&str; 3] = ["sun.", "com.sun.", "jdk.internal."];
const SUPPORTED: [&str; 11] = [
    "com.sun.net.httpserver.",
    "com.sun.source.",
    "com.sun.management.",
    "com.sun.jdi.",
    "com.sun.tools.attach.",
    "com.sun.tools.jconsole.",
    "com.sun.nio.sctp.",
    "com.sun.nio.file.",
    "com.sun.security.auth.",
    "com.sun.security.jgss.",
    "com.sun.jarsigner.",
];

/// A JDK-internal import, and with type facts a call into a JDK-internal type.
pub struct InternalApiCheck {
    message: String,
}

impl InternalApiCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn fill(&self, name: &str) -> String {
        self.message.replace("{value}", name)
    }

    fn imports(&self, root: &SyntaxNode) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "importDeclaration")
            .into_iter()
            .filter_map(|visit| {
                let name = imported_name(visit.node);
                is_internal(&name).then(|| RuleMatch::at(visit.node.span, self.fill(&name)))
            })
            .collect()
    }
}

fn is_internal(name: &str) -> bool {
    INTERNAL.iter().any(|p| name.starts_with(p)) && !SUPPORTED.iter().any(|p| name.starts_with(p))
}

fn imported_name(node: &SyntaxNode) -> String {
    let written = text(node);
    let body = written
        .strip_prefix("importstatic")
        .or_else(|| written.strip_prefix("import"))
        .unwrap_or(&written);
    body.strip_suffix(';').unwrap_or(body).to_owned()
}

impl RuleCheck for InternalApiCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.imports(root)
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&[EXPRESSION], &[FactKind::Call])
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        let mut found = self.imports(root);
        found.extend(expressions(root).into_iter().filter_map(|node| {
            let owner = types.call_target(&node.span)?.declaring_type.as_ref()?;
            is_internal(&owner.name).then(|| RuleMatch::at(node.span, self.fill(&owner.name)))
        }));
        found
    }
}

/// Which library misuse a `library-call` rule looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A null check of a string literal.
    NullCheckOfConstant,
    /// `replay`, `verify` or `reset` of EasyMock without a mock.
    EmptyMocks,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "null-check-of-constant" => Some(Self::NullCheckOfConstant),
            "empty-mocks" => Some(Self::EmptyMocks),
            _ => None,
        }
    }
}

const GUAVA_PRECONDITIONS: &str = "com.google.common.base.Preconditions";
const GUAVA_STRING: &str = "com.google.common.base.Strings";
const ASSERTIONS: [&str; 3] = [
    "junit.framework.Assert",
    "org.junit.Assert",
    "org.junit.jupiter.api.Assertions",
];

/// What `library-call` reads.
#[must_use]
pub fn library_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

/// The finder of `library-call` for a mode.
pub fn library_call(mode: Mode) -> crate::domain::checks::finder_checks::TypedFind {
    let literal = Arc::new(
        Builtin::new("\"(?:[^\"\\\\]|\\\\.)*+\""),
    );
    Box::new(move |root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| {
                types.call_target(&call.span).is_some_and(|target| {
                    let arguments = call_arguments(call);
                    match mode {
                        Mode::EmptyMocks => empty_mocks(target, &arguments),
                        Mode::NullCheckOfConstant => constant_null_check(target, &arguments, &literal),
                    }
                })
            })
            .map(|call| call.span)
            .collect()
    })
}

fn empty_mocks(target: &CallTarget, arguments: &[&SyntaxNode]) -> bool {
    let name = target.name.as_str();
    target.declaring_type.as_ref().is_some_and(|t| t.name == "org.easymock.EasyMock")
        && (name == "replay" || name == "verify" || name.starts_with("reset"))
        && matches!(target.parameters.as_slice(), [only] if only.array_depth == 1)
        && arguments.is_empty()
}

fn constant_null_check(target: &CallTarget, arguments: &[&SyntaxNode], literal: &Builtin) -> bool {
    let Some(owner) = target.declaring_type.as_ref().map(|t| t.name.as_str()) else {
        return false;
    };
    let name = target.name.as_str();
    let is_literal = |argument: &SyntaxNode| literal.is_whole_match(&text(argument));
    let (Some(first), Some(last)) = (arguments.first(), arguments.last()) else {
        return false;
    };
    if owner == GUAVA_PRECONDITIONS && name == "checkNotNull" {
        return is_literal(first)
            && (arguments.len() == 1 || (arguments.len() == 2 && is_literal(arguments[1])));
    }
    if owner == GUAVA_STRING && matches!(name, "nullToEmpty" | "emptyToNull" | "isNullOrEmpty") {
        return arguments.len() == 1 && is_literal(first);
    }
    ASSERTIONS.contains(&owner)
        && name == "assertNotNull"
        && is_literal(last)
        && (arguments.len() == 1 || (arguments.len() == 2 && is_literal(first)))
}

const BUNDLE_CAST_PARTS: usize = 4;
const CHAR_SEQUENCE_CLASSES: [&str; 3] = [
    "java.lang.StringBuilder",
    "java.lang.StringBuffer",
    "java.nio.CharBuffer",
];

/// What `bundle-deserialization-cast` reads.
#[must_use]
pub fn bundle_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type, FactKind::Members])
}

/// A cast of `Bundle.getSerializable` to a type the bundle may not hold safely.
pub fn bundle_deserialization_cast() -> crate::domain::checks::finder_checks::TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|cast| is_bundle_cast(cast, types))
            .filter_map(|cast| {
                let ty = types.type_of(&cast.span)?;
                let base = base(ty, types.members_of(&cast.span).map(|m| {
                    m.ancestors.iter().map(|a| a.name.as_str()).collect::<BTreeSet<_>>()
                }))?;
                Some(Hit::with_limit(cast.span, ty.name.clone(), base))
            })
            .collect()
    })
}

fn is_bundle_cast(cast: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let parts = &cast.children;
    parts.len() == BUNDLE_CAST_PARTS
        && parts[0].kind == "'('"
        && parts[1].kind == "typeType"
        && matches!(parts[3].children.as_slice(), [_, _, call] if call.kind == "methodCall")
        && parts[3].kind == EXPRESSION
        && types.call_target(&parts[3].span).is_some_and(|t| {
            !t.is_static
                && t.name == "getSerializable"
                && t.declaring_type.as_ref().is_some_and(|d| d.name == "android.os.Bundle")
        })
}

fn base(
    ty: &ward_analysis_api::domain::types::TypeRef,
    known: Option<BTreeSet<&str>>,
) -> Option<String> {
    let supers = known.clone().unwrap_or_default();
    let name = ty.name.as_str();
    if ty.primitive || ty.array_depth > 0 {
        return (ty.array_depth == 1 && CHAR_SEQUENCE_CLASSES.contains(&name))
            .then(|| "CharSequence[]".to_owned());
    }
    if name == "java.lang.String" {
        return None;
    }
    if name == "java.util.Map" || supers.contains("java.util.Map") {
        return exact(name, &["java.util.Map", "java.util.HashMap"], "Map");
    }
    if known.is_none() || supers.contains("android.os.Parcelable") {
        return None;
    }
    flattened(name, &supers)
}

fn flattened(name: &str, supers: &BTreeSet<&str>) -> Option<String> {
    let is_a = |base: &str| name == base || supers.contains(base);
    if is_a("java.lang.CharSequence") {
        return exact(name, &["java.lang.CharSequence"], "CharSequence");
    }
    if is_a("java.util.List") {
        return exact(name, &["java.util.List", "java.util.ArrayList"], "List");
    }
    is_a("android.util.SparseArray")
        .then(|| exact(name, &["android.util.SparseArray"], "SparseArray"))
        .flatten()
}

fn exact(name: &str, allowed: &[&str], base: &str) -> Option<String> {
    (!allowed.contains(&name)).then(|| base.to_owned())
}
