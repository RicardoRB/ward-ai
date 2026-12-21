//! The checks of classes and modules: constructor placement, empty exports, constant clamps and
//! the CommonJS globals in an ES module.

use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, UnitViews, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The capture groups of the name and of the value of the inner call of a clamp.
const INNER_NAME_GROUP: usize = 3;
const INNER_VALUE_GROUP: usize = 4;

/// Reports a constructor of a class body that comes after a member that followed an earlier
/// constructor, so the constructors are not grouped.
#[derive(Debug, Clone)]
pub struct ConstructorGroupCheck {
    message: String,
}

fn is_constructor_member(member: &SyntaxNode) -> bool {
    let source = text(member);
    let rest = ["public", "private", "protected"]
        .iter()
        .find_map(|modifier| source.strip_prefix(modifier))
        .unwrap_or(&source);
    rest.starts_with("constructor(") || source.starts_with("constructor(")
}

impl ConstructorGroupCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn misplaced(&self, body: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let (mut constructed, mut left_group) = (false, false);
        for member in body.children.iter().filter(|c| c.kind == "classElement") {
            let constructor = is_constructor_member(member);
            if constructor && left_group {
                matches.push(RuleMatch::at(member.span, self.message.clone()));
            }
            if constructor {
                constructed = true;
            } else if constructed {
                left_group = true;
            }
        }
    }
}

impl RuleCheck for ConstructorGroupCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        in_class_tails(root, |body, matches| self.misplaced(body, matches))
    }
}

/// What `misplaced` finds in every class body (`classTail`) of the tree under `root`.
pub(super) fn in_class_tails(root: &SyntaxNode, misplaced: impl Fn(&SyntaxNode, &mut Vec<RuleMatch>)) -> Vec<RuleMatch> {
    fn walk(node: &SyntaxNode, misplaced: &impl Fn(&SyntaxNode, &mut Vec<RuleMatch>), matches: &mut Vec<RuleMatch>) {
        if node.kind == "classTail" {
            misplaced(node, matches);
        }
        for child in &node.children {
            walk(child, misplaced, matches);
        }
    }
    let mut matches = Vec::new();
    walk(root, &misplaced, &mut matches);
    matches
}

/// Reports a call `Math.min(a, Math.max(b, x))` (or the reverse) whose constants make it always
/// return the same value.
#[derive(Debug, Clone)]
pub struct ConstantClampCheck {
    message: String,
}

static CLAMP: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(r"^Math\.(min|max)\((-?\d+(?:\.\d+)?),Math\.(min|max)\((-?\d+(?:\.\d+)?),").ok()
});

impl ConstantClampCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn constant_clamp(source: &str) -> bool {
        let Some(clamp) = CLAMP.as_ref().and_then(|regex| regex.captures(source)) else {
            return false;
        };
        let value = |index| clamp.text(index).parse::<f64>().unwrap_or(f64::NAN);
        let (outer, inner) = (clamp.text(1), clamp.text(INNER_NAME_GROUP));
        let (outer_value, inner_value) = (value(2), value(INNER_VALUE_GROUP));
        outer == "min" && inner == "max" && outer_value < inner_value
            || outer == "max" && inner == "min" && outer_value > inner_value
    }
}

impl RuleCheck for ConstantClampCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "singleExpression")
            .into_iter()
            .filter(|visit| Self::constant_clamp(&text(visit.node)))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

/// Reports an `export {}` in a file that has other imports or exports, which make it a module.
#[derive(Debug, Clone)]
pub struct UselessEmptyExportCheck {
    message: String,
}

const MODULE_SCOPES: [&str; 6] = [
    "block",
    "functionBody",
    "classTail",
    "namespaceDeclaration",
    "typeBody",
    "enumBody",
];

fn has_token(node: &SyntaxNode, token: &str) -> bool {
    node.children.iter().any(|child| {
        child.children.is_empty() && child.kind != COMMENT_KIND && text(child) == token
    })
}

impl UselessEmptyExportCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn is_empty(node: &SyntaxNode) -> bool {
        node.kind == "exportStatement"
            && text(node).replace("<EOF>", "").replace(';', "") == "export{}"
    }

    fn collect<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
        let module_item = matches!(node.kind.as_str(), "exportStatement" | "importStatement")
            || node.kind == "sourceElement" && has_token(node, "export");
        if module_item {
            out.push(node);
        } else if !MODULE_SCOPES.contains(&node.kind.as_str()) {
            for child in &node.children {
                Self::collect(child, out);
            }
        }
    }
}

impl RuleCheck for UselessEmptyExportCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut items = Vec::new();
        Self::collect(root, &mut items);
        let empty: Vec<&SyntaxNode> = items
            .iter()
            .copied()
            .filter(|n| Self::is_empty(n))
            .collect();
        if empty.len() == items.len() {
            return Vec::new();
        }
        empty
            .into_iter()
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a read of `__dirname` or `__filename` that no declaration resolves, in an ES module.
#[derive(Debug, Clone)]
pub struct GlobalDirnameFilenameCheck {
    message: String,
}

impl GlobalDirnameFilenameCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn is_es_module(root: &SyntaxNode, path: &str) -> bool {
        if path.ends_with(".cjs") || path.ends_with(".cts") {
            return false;
        }
        path.ends_with(".mjs") || path.ends_with(".mts") || Self::declares_module_item(root)
    }

    fn declares_module_item(node: &SyntaxNode) -> bool {
        matches!(node.kind.as_str(), "importStatement" | "exportStatement")
            || node.kind == "sourceElement"
            && node
                .children
                .first()
                .is_some_and(|first| text(first) == "export")
                || node.children.iter().any(Self::declares_module_item)
    }
}

impl RuleCheck for GlobalDirnameFilenameCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        if !Self::is_es_module(root, unit.path()) {
            return Vec::new();
        }
        view.scopes()
            .references()
            .iter()
            .filter(|reference| reference.resolved.is_none())
            .filter(|reference| matches!(reference.name.as_str(), "__dirname" | "__filename"))
            .map(|reference| RuleMatch::at(reference.span, self.message.clone()))
            .collect()
    }
}
