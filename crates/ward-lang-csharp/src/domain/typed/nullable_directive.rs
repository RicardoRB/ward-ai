//! `redundant-nullable-directive`: a `#nullable enable` that follows another `enable` with no
//! `disable` between, or that the project already has in force, and a `#nullable restore`
//! at a place that already has the context of the project. The project must write its nullable
//! context; a file with a conditional section, or a directive that names only warnings or
//! annotations, is read no further.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The check, reporting `message` at the `#` of each redundant directive.
pub(super) struct NullableDirective {
    pub message: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Enable,
    Disable,
}

impl RuleCheck for NullableDirective {
    /// Without the project nothing is decided.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["compilation_unit"], &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let Some(project) = types.project().map(|p| p.nullable.as_deref()) else { return Vec::new() };
        let context = match project {
            None | Some("disable") => Context::Disable,
            Some("enable") => Context::Enable,
            Some(_) => return Vec::new(),
        };
        let text = unit.text();
        redundant(text, context, &literal_lines(root))
            .into_iter()
            .filter_map(|range| Span::from_byte_range(text, range).ok())
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

/// The byte ranges of the redundant directives of `text`, in a project whose context is `project`.
fn redundant(text: &str, project: Context, inside_literal: &dyn Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut found = Vec::new();
    let mut current = project;
    let (mut offset, mut chars) = (0, 0);
    for line in text.split_inclusive('\n') {
        let (start, first) = (offset, chars);
        offset += line.len();
        chars += line.chars().count();
        let trimmed = line.trim_start();
        let at = start + (line.len() - trimmed.len());
        if trimmed.starts_with("#if") || trimmed.starts_with("#elif") || trimmed.starts_with("#else") {
            return Vec::new();
        }
        let Some(directive) = trimmed.strip_prefix("#nullable") else { continue };
        if inside_literal(first) || !directive.starts_with(char::is_whitespace) {
            continue;
        }
        let words: Vec<&str> = directive.split("//").next().unwrap_or_default().split_whitespace().collect();
        let end = at + "#nullable".len() + directive.trim_end().len();
        match words.as_slice() {
            ["enable"] => {
                if current == Context::Enable {
                    found.push(at..end);
                }
                current = Context::Enable;
            }
            ["disable"] => current = Context::Disable,
            ["restore"] => {
                if current == project {
                    found.push(at..end);
                }
                current = project;
            }
            _ => return found,
        }
    }
    found
}

/// Whether a line starts inside a literal, as a line of a multi-line string does.
fn literal_lines(root: &SyntaxNode) -> impl Fn(usize) -> bool {
    let mut spans = Vec::new();
    multi_line_literals(root, &mut spans);
    move |offset| spans.iter().any(|(from, to)| *from < offset && offset < *to)
}

fn multi_line_literals(node: &SyntaxNode, spans: &mut Vec<(usize, usize)>) {
    let literal = node.kind.to_ascii_lowercase().contains("literal") || node.kind.starts_with("interpolated");
    if literal {
        spans.push((node.span.start_offset(), node.span.end_offset()));
    }
    node.children.iter().for_each(|c| multi_line_literals(c, spans));
}
