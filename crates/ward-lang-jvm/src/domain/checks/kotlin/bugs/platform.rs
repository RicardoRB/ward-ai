//! Reports a declaration that exposes a platform type, and tells from a path whether a Kotlin file
//! can see Java at all.
use super::{child, nodes};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{
    CallTarget, FactKind, Nullness, UnitTypeFacts, nullness_of,
};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const PROPERTY: &str = "propertyDeclaration";
const FUNCTION: &str = "functionDeclaration";
const EXPRESSION: &str = "expression";
const TYPE: &str = "type";
const JVM_TARGETS: [&str; 3] = ["jvm", "android", "desktop"];

static TARGET_SOURCE_SET: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new("(.+)(?:Main|Test)").ok());

/// Reports a public or protected property or function without a written type whose value is the
/// result of a call to a `java.*` member that returns an unannotated reference type. Such a result
/// is a platform type, which the declaration then exposes. A Kotlin callee, a private or internal
/// declaration, an override, a local declaration, a member of an anonymous object, a primitive
/// result, or any unknown fact is no finding. A file in a source set without Java (see
/// [`may_use_java`], for example `commonMain`) is never reported, since no platform type exists
/// there.
pub struct PlatformTypeCheck {
    /// The message reported at the declaration.
    pub message: String,
}

impl RuleCheck for PlatformTypeCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&[EXPRESSION], &[FactKind::Call])
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        if !may_use_java(unit.path()) {
            return Vec::new();
        }
        visits(root, &|kind| kind == PROPERTY || kind == FUNCTION)
            .iter()
            .filter(|visit| !is_outside_public_api(&visit.ancestors))
            .map(|visit| visit.node)
            .filter(|declaration| is_platform(declaration, types))
            .map(|declaration| RuleMatch::at(declaration.span, self.message.clone()))
            .collect()
    }
}

/// Whether the declaration is local, or a member of an anonymous object: the nearest enclosing
/// statement list, or class body of an object literal, is not part of any public API.
fn is_outside_public_api(ancestors: &[&SyntaxNode]) -> bool {
    for index in (0..ancestors.len()).rev() {
        match ancestors[index].kind.as_str() {
            "statements" => return true,
            "classBody" => return index > 0 && ancestors[index - 1].kind == "objectLiteral",
            "enumClassBody" => return false,
            _ => {}
        }
    }
    false
}

fn is_platform(declaration: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    is_exposed(declaration)
        && !is_override(declaration)
        && !has_written_type(declaration)
        && initializer(declaration)
            .filter(|value| text(value).ends_with(')'))
            .and_then(|value| types.call_target(&value.span))
            .is_some_and(is_java_reference)
}

pub(super) fn modifier_list(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    declaration
        .children
        .iter()
        .find(|c| c.kind == "modifierList" || c.kind == "functionModifierList")
}

/// Whether the declaration is public or protected, which is the default.
fn is_exposed(declaration: &SyntaxNode) -> bool {
    modifier_list(declaration)
        .and_then(|list| nodes(list, "visibilityModifier").into_iter().next())
        .is_none_or(|visibility| !matches!(text(visibility).as_str(), "private" | "internal"))
}

/// Whether the declaration overrides a member, whose type its supertype fixes.
pub(super) fn is_override(declaration: &SyntaxNode) -> bool {
    modifier_list(declaration).is_some_and(|list| {
        nodes(list, "memberModifier")
            .into_iter()
            .any(|modifier| text(modifier) == "override")
    })
}

/// Whether a property names its type in its variable, or a function in its header.
pub(super) fn has_written_type(declaration: &SyntaxNode) -> bool {
    if declaration.kind == PROPERTY {
        return declaration
            .children
            .iter()
            .filter(|c| c.kind == "variableDeclaration")
            .any(|variable| child(variable, TYPE).is_some());
    }
    declaration
        .children
        .iter()
        .any(|c| c.kind == TYPE || c.kind == "':'")
}

/// The expression that gives a property or an expression-bodied function its value.
pub(super) fn initializer(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    if declaration.kind == PROPERTY {
        return child(declaration, EXPRESSION);
    }
    declaration
        .children
        .iter()
        .filter(|c| c.kind == "functionBody")
        .find_map(|body| child(body, EXPRESSION))
}

/// Whether a call reaches a `java.*` method that returns an unannotated reference.
fn is_java_reference(target: &CallTarget) -> bool {
    let declared_in_java = target
        .declaring_type
        .as_ref()
        .is_some_and(|ty| ty.name.starts_with("java."));
    declared_in_java
        && target
            .return_type
            .as_ref()
            .is_some_and(|returned| !returned.primitive)
            && nullness_of(&target.annotations, &target.declaring_annotations) == Nullness::Unknown
}

/// Whether a file at `path` may use Java types. In a multiplatform project the source sets are the
/// folders `src/<target>Main` and `src/<target>Test`: only `jvm`, `android` and `desktop` targets
/// run on the JVM, so any other one (`common`, `native`, `js`, `ios`, `wasmJs`, ...) has no Java
/// interop and no platform type. A path with no such folder, such as `src/main/kotlin`, is a plain
/// JVM project. A JVM target with another custom name is read as non-JVM, which only makes a rule
/// quieter.
#[must_use]
pub fn may_use_java(path: &str) -> bool {
    let Some(source_set) = TARGET_SOURCE_SET.as_ref() else {
        return true;
    };
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').collect();
    for pair in segments.windows(2) {
        if pair[0] != "src" {
            continue;
        }
        if let Some(set) = source_set.whole_captures(pair[1]) {
            return JVM_TARGETS
                .iter()
                .any(|target| set.text(1).starts_with(target));
        }
    }
    true
}
