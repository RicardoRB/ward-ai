//! The checks of what a layout shows the user.
use super::nodes::{ANDROID, attribute, attributes, elements, local, name, prefix, value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const TEXT_ATTRIBUTES: [&str; 5] = ["text", "hint", "title", "summary", "label"];
const OTHER_ROOTS: [&str; 9] = ["manifest", "resources", "selector", "shape", "vector", "layer-list", "network-security-config", "adaptive-icon", "ripple"];
const HARDCODED_MESSAGE: &str = "Hard-coded text: move it to a string resource and refer to it with @string/.";

/// Finds user-visible text written into a layout, menu, navigation or preference file instead of a
/// string resource: a non-empty literal in `android:text`, `hint`, `title`, `summary` or `label`.
/// A value that starts with `@` or `?` refers to a resource or a theme attribute, and none is
/// literal, and so is a value without a letter (`30`, `00:00:00`, `·`): there is nothing to
/// translate. Files that hold no layout text, such as the manifest and `values` files, are not read.
pub struct HardcodedTextCheck;

impl RuleCheck for HardcodedTextCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        if OTHER_ROOTS.contains(&name(root)) {
            return Vec::new();
        }
        elements(root)
            .into_iter()
            .flat_map(attributes)
            .filter(|child| prefix(child) == ANDROID && TEXT_ATTRIBUTES.contains(&local(child)))
            .filter(|child| literal(value(child)))
            .map(|child| RuleMatch::at(child.span, HARDCODED_MESSAGE))
            .collect()
    }
}

fn literal(text: &str) -> bool {
    text.chars().any(char::is_alphabetic) && !text.starts_with('@') && !text.starts_with('?')
}

const VIEWS: [&str; 5] = [
    "ImageView",
    "ImageButton",
    "androidx.appcompat.widget.AppCompatImageView",
    "androidx.appcompat.widget.AppCompatImageButton",
    "com.google.android.material.imageview.ShapeableImageView",
];
const HIDDEN: [&str; 2] = ["no", "noHideDescendants"];
const DESCRIPTION_MESSAGE: &str = "Image view has no content description: add android:contentDescription, or mark it with android:importantForAccessibility=\"no\" when it is decorative.";

/// Finds an image view that a screen reader cannot describe: an `ImageView`, `ImageButton` or one
/// of their AppCompat and Material forms with neither `android:contentDescription` nor
/// `android:importantForAccessibility` of `no` or `noHideDescendants`.
pub struct ContentDescriptionCheck;

fn described(element: &SyntaxNode) -> bool {
    attribute(element, ANDROID, "contentDescription").is_some()
        || attribute(element, ANDROID, "importantForAccessibility").is_some_and(|found| HIDDEN.contains(&value(found)))
}

impl RuleCheck for ContentDescriptionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        elements(root)
            .into_iter()
            .filter(|element| VIEWS.contains(&name(element)) && !described(element))
            .map(|element| RuleMatch::at(element.span, DESCRIPTION_MESSAGE))
            .collect()
    }
}
