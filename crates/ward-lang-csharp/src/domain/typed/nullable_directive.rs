//! `redundant-nullable-directive` and `unnecessary-nullable-directive`.
//!
//! `redundant-nullable-directive`: a `#nullable enable` that follows another `enable` with no
//! `disable` between, or that the project already has in force, and a `#nullable restore`
//! at a place that already has the context of the project. The project must write its nullable
//! context; a file with a conditional section, or a directive that names only warnings or
//! annotations, is read no further.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};
use super::Own;

/// The rules of this module that build their own check, by name.
pub(super) const OWN_RULES: &[(&str, Own)] = &[
    ("redundant-nullable-directive", |message| Box::new(NullableDirective { message, unnecessary: false })),
    ("unnecessary-nullable-directive", |message| Box::new(NullableDirective { message, unnecessary: true })),
];

/// The check, reporting `message` at the `#` of each redundant directive, or with `unnecessary`
/// of each directive that changes nothing that follows it and is not redundant.
pub(super) struct NullableDirective {
    pub message: String,
    pub unnecessary: bool,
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
        let inside = literal_lines(root);
        let ranges = if self.unnecessary { unnecessary(text, context, &inside) } else { redundant(text, context, &inside) };
        ranges
            .into_iter()
            .filter_map(|range| Span::from_byte_range(text, range).ok())
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

/// One line of a file: where it starts in bytes and in characters, where the next one starts, and
/// its text without the leading blanks with where that text starts.
struct Line<'t> {
    start: usize,
    first: usize,
    after: usize,
    trimmed: &'t str,
    at: usize,
}

impl Line<'_> {
    /// Whether the line opens, continues or closes a conditional section.
    fn conditional(&self) -> bool {
        ["#if", "#elif", "#else"].iter().any(|d| self.trimmed.starts_with(d))
    }
}

fn lines(text: &str) -> impl Iterator<Item = Line<'_>> {
    let (mut offset, mut chars) = (0, 0);
    text.split_inclusive('\n').map(move |line| {
        let (start, first) = (offset, chars);
        offset += line.len();
        chars += line.chars().count();
        let trimmed = line.trim_start();
        Line { start, first, after: offset, trimmed, at: start + (line.len() - trimmed.len()) }
    })
}

/// The words of a directive's arguments, without a trailing `//` comment.
fn words(rest: &str) -> Vec<&str> {
    rest.split("//").next().unwrap_or_default().split_whitespace().collect()
}

/// The byte ranges of the redundant directives of `text`, in a project whose context is `project`.
fn redundant(text: &str, project: Context, inside_literal: &dyn Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut found = Vec::new();
    let mut current = project;
    for line in lines(text) {
        if line.conditional() {
            return Vec::new();
        }
        let Some(directive) = line.trimmed.strip_prefix("#nullable") else { continue };
        if inside_literal(line.first) || !directive.starts_with(char::is_whitespace) {
            continue;
        }
        let (at, end) = (line.at, line.at + "#nullable".len() + directive.trim_end().len());
        match words(directive).as_slice() {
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

/// A `#nullable enable|disable|restore` line.
struct Directive {
    range: std::ops::Range<usize>,
    /// Where the next line starts.
    after: usize,
    /// Where the next `#nullable` line, or the end of the text, starts.
    until: usize,
    word: &'static str,
}

/// The directives of `text` that say nothing to the code after them: a `disable` where the context
/// is already disabled, and any directive followed by no code before the next one or the end. A
/// directive that `redundant` reports is left to that rule.
fn unnecessary(text: &str, project: Context, inside_literal: &dyn Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let listed = directives(text, inside_literal);
    let already: Vec<usize> = redundant(text, project, inside_literal).into_iter().map(|r| r.start).collect();
    let mut current = project;
    let mut found = Vec::new();
    for directive in &listed {
        let empty = text[directive.after..directive.until].lines().all(|l| l.trim().is_empty() || l.trim_start().starts_with("//"));
        let disabled_again = directive.word == "disable" && current == Context::Disable;
        if (empty || disabled_again) && !already.contains(&directive.range.start) {
            found.push(directive.range.clone());
        }
        current = match directive.word {
            "enable" => Context::Enable,
            "disable" => Context::Disable,
            _ => project,
        };
    }
    found
}

/// The plain directives of `text`, none when the file has a conditional section; the list ends at
/// a `#nullable` line of another form.
fn directives(text: &str, inside_literal: &dyn Fn(usize) -> bool) -> Vec<Directive> {
    let mut found: Vec<Directive> = Vec::new();
    for line in lines(text) {
        if line.conditional() {
            return Vec::new();
        }
        let Some(rest) = line.trimmed.strip_prefix("#nullable").filter(|r| r.starts_with(char::is_whitespace)) else { continue };
        if inside_literal(line.first) {
            continue;
        }
        if let Some(last) = found.last_mut() {
            last.until = line.start;
        }
        let word = match words(rest).as_slice() {
            ["enable"] => "enable",
            ["disable"] => "disable",
            ["restore"] => "restore",
            _ => return found,
        };
        found.push(Directive { range: line.at..line.at + "#nullable".len() + rest.trim_end().len(), after: line.after, until: text.len(), word });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Context, directives, redundant};

    const INDENTED: &str = "class A {}\n    #nullable enable   \n";

    #[test]
    fn a_redundant_directive_is_reported_from_its_hash_to_the_end_of_its_words() {
        let found = redundant(INDENTED, Context::Enable, &|_| false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0], 15..31);
    }

    #[test]
    fn the_directives_of_a_file_are_listed_from_their_hash_to_the_end_of_their_words() {
        let listed = directives(INDENTED, &|_| false);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].range, 15..31);
        assert_eq!(listed[0].after, INDENTED.len());
    }

    #[test]
    fn a_file_with_a_conditional_section_is_read_no_further() {
        let text = "#if DEBUG\n#endif\n#nullable enable\n#nullable enable\n";
        assert!(redundant(text, Context::Enable, &|_| false).is_empty());
        assert!(directives(text, &|_| false).is_empty());
        let plain = "#nullable enable\n#nullable enable\n";
        assert_eq!(redundant(plain, Context::Enable, &|_| false).len(), 2);
    }
}
