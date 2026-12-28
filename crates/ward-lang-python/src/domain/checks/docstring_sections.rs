//! The sections of a docstring (`Args:`, or `Parameters` over a dashed line): their headers, their
//! layout and what they say about the parameters, returns, yields and exceptions of the function.
use crate::domain::syntax::TRIPLE_QUOTE_LEN;
use super::bodies::{own_scope, parameter_names};
use super::docstring::{body, docstring};
use super::helpers::{decorator_names, of_kinds};
use super::shapes::statements;
use super::support::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

const NUMPY: &[&str] = &[
    "Short Summary", "Extended Summary", "Parameters", "Returns", "Yields", "Receives",
    "Other Parameters", "Raises", "Warns", "Warnings", "See Also", "Notes", "References",
    "Examples", "Attributes", "Methods",
];
const GOOGLE: &[&str] = &[
    "Args", "Arguments", "Attention", "Attributes", "Caution", "Danger", "Error", "Example",
    "Examples", "Hint", "Important", "Keyword Args", "Keyword Arguments", "Methods", "Note",
    "Notes", "Return", "Returns", "Raises", "References", "See Also", "Tip", "Todo", "Warning",
    "Warnings", "Warns", "Yield", "Yields",
];
/// The order the numpy layout gives its sections.
const ORDER: &[&str] = &[
    "Short Summary", "Extended Summary", "Parameters", "Returns", "Yields", "Receives",
    "Other Parameters", "Raises", "Warns", "Warnings", "See Also", "Notes", "References", "Examples",
];
const PARAMETER_SECTIONS: &[&str] = &["args", "arguments", "parameters"];
const VERBS: &[&str] = &[
    "return", "returns", "get", "gets", "set", "sets", "compute", "computes", "calculate",
    "calculates", "fetch", "fetches", "retrieve", "retrieves",
];

/// A place in a docstring: the line of its body, the column on that line, its length.
type Place = (usize, usize, usize);

struct Section {
    line: usize,
    name: String,
    canonical: &'static str,
    colon: bool,
    indent: usize,
    underline: Option<usize>,
    gap: bool,
    end: usize,
}

struct Bare {
    line: usize,
    name: &'static str,
    indent: usize,
}

struct Parsed {
    lines: Vec<String>,
    sections: Vec<Section>,
    bare: Vec<Bare>,
    numpy_style: bool,
    base: usize,
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn is_dashes(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && trimmed.chars().all(|c| c == '-')
}

fn known(name: &str) -> Option<&'static str> {
    // the same as comparing `to_lowercase` of both, which the titles, all ASCII, allow
    let ascii = name.is_ascii();
    let same = |title: &&&'static str| {
        if ascii {
            title.eq_ignore_ascii_case(name)
        } else {
            name.chars().flat_map(char::to_lowercase).eq(title.chars().flat_map(char::to_lowercase))
        }
    };
    NUMPY.iter().chain(GOOGLE).find(same).copied()
}

/// The line of the dashes below the header at `at`, and whether a blank line separates them.
fn underline_below(lines: &[String], at: usize) -> Option<(usize, bool)> {
    match (lines.get(at + 1), lines.get(at + 2)) {
        (Some(next), _) if is_dashes(next) => Some((at + 1, false)),
        (Some(next), Some(after)) if is_blank(next) && is_dashes(after) => Some((at + 2, true)),
        _ => None,
    }
}

fn header_of(lines: &[String], at: usize) -> Option<Section> {
    let line = lines[at].trim_end();
    let trimmed = line.trim();
    let (name, colon) = trimmed.strip_suffix(':').map_or((trimmed, false), |n| (n, true));
    let canonical = known(name)?;
    let underline = underline_below(lines, at);
    let prev_blank = at > 0 && is_blank(&lines[at - 1]);
    let valid = underline.is_some() || (colon && (prev_blank || name == canonical));
    valid.then(|| Section {
        line: at,
        name: name.to_owned(),
        canonical,
        colon,
        indent: indent_of(line),
        underline: underline.map(|(i, _)| i),
        gap: underline.is_some_and(|(_, gap)| gap),
        end: lines.len(),
    })
}

fn bare_header(lines: &[String], at: usize) -> Option<Bare> {
    let trimmed = lines[at].trim();
    let canonical = known(trimmed).filter(|title| *title == trimmed)?;
    let next = lines.get(at + 1)?;
    (at > 0 && is_blank(&lines[at - 1]) && !is_blank(next) && underline_below(lines, at).is_none())
        .then(|| Bare { line: at, name: canonical, indent: indent_of(&lines[at]) })
}

fn parse(leaf: &SyntaxNode) -> Parsed {
    let lines: Vec<String> = body(leaf).split('\n').map(|l| l.trim_end_matches('\r').to_owned()).collect();
    let mut sections: Vec<Section> = Vec::new();
    let mut bare = Vec::new();
    let mut content_indent: Option<usize> = None;
    let mut at = 1;
    while at < lines.len() {
        let line = &lines[at];
        if is_blank(line) {
            at += 1;
            continue;
        }
        let here = indent_of(line);
        let inside = content_indent.is_some_and(|ci| here >= ci);
        let header = header_of(&lines, at).filter(|h| h.underline.is_some() || !inside);
        if let Some(header) = header {
            at = header.underline.unwrap_or(at) + 1;
            content_indent = None;
            sections.push(header);
            continue;
        }
        if !inside && let Some(found) = bare_header(&lines, at) {
            bare.push(found);
        } else if content_indent.is_none() && sections.last().is_some_and(|s| s.underline.is_none()) {
            content_indent = Some(here);
        }
        at += 1;
    }
    let ends: Vec<usize> = sections.iter().skip(1).map(|s| s.line).collect();
    for (section, end) in sections.iter_mut().zip(ends) {
        section.end = end;
    }
    let numpy_style = sections.iter().any(|s| s.underline.is_some());
    Parsed { lines, sections, bare, numpy_style, base: leaf.span.start_column() - 1 }
}

// ---- the places of each style problem ----

fn at_header(section: &Section) -> Place {
    (section.line, section.indent, section.name.chars().count())
}

fn prev_blank(parsed: &Parsed, line: usize) -> bool {
    line > 0 && is_blank(&parsed.lines[line - 1])
}

fn non_capitalized(parsed: &Parsed) -> Vec<Place> {
    parsed
        .sections
        .iter()
        .filter(|s| s.name != s.canonical && (s.underline.is_some() || prev_blank(parsed, s.line)))
        .map(at_header)
        .collect()
}

fn newline_after_name(parsed: &Parsed) -> Vec<Place> {
    parsed.sections.iter().filter(|s| s.underline.is_some() && s.colon).map(at_header).collect()
}

fn dashed_underline(parsed: &Parsed) -> Vec<Place> {
    if !parsed.numpy_style {
        return Vec::new();
    }
    parsed
        .bare
        .iter()
        .filter(|b| NUMPY.contains(&b.name))
        .map(|b| (b.line, b.indent, b.name.chars().count()))
        .collect()
}

fn underline_after_name(parsed: &Parsed) -> Vec<Place> {
    parsed.sections.iter().filter(|s| s.gap).map(at_header).collect()
}

fn blank_before_content(parsed: &Parsed) -> Vec<Place> {
    parsed
        .sections
        .iter()
        .filter(|s| {
            let from = s.underline.unwrap_or(s.line) + 1;
            parsed.lines.get(from).is_some_and(|line| is_blank(line))
                && parsed.lines[from..s.end.min(parsed.lines.len())].iter().any(|line| !is_blank(line))
        })
        .map(at_header)
        .collect()
}

fn mismatched_underline(parsed: &Parsed) -> Vec<Place> {
    parsed
        .sections
        .iter()
        .filter_map(|s| {
            let line = &parsed.lines[s.underline?];
            let dashes = line.trim().chars().count();
            (dashes != s.name.chars().count()).then_some((s.underline?, indent_of(line), dashes))
        })
        .collect()
}

fn has_content(parsed: &Parsed, section: &Section) -> bool {
    let from = section.underline.unwrap_or(section.line) + 1;
    parsed.lines[from.min(section.end)..section.end].iter().any(|l| !is_blank(l))
}

fn no_blank_after(parsed: &Parsed) -> Vec<Place> {
    parsed
        .sections
        .iter()
        .take(parsed.sections.len().saturating_sub(1))
        .filter(|s| has_content(parsed, s) && !is_blank(&parsed.lines[s.end - 1]))
        .map(at_header)
        .collect()
}

fn no_blank_before(parsed: &Parsed) -> Vec<Place> {
    parsed.sections.iter().filter(|s| !prev_blank(parsed, s.line)).map(at_header).collect()
}

fn no_blank_after_last(parsed: &Parsed) -> Vec<Place> {
    let Some(last) = parsed.sections.last() else { return Vec::new() };
    let count = parsed.lines.len();
    let closing_alone = count > 1 && is_blank(&parsed.lines[count - 1]);
    let text_before = count > 1 && has_content(parsed, last) && !is_blank(&parsed.lines[count - 2]);
    if closing_alone && text_before { vec![at_header(last)] } else { Vec::new() }
}

fn empty_section(parsed: &Parsed) -> Vec<Place> {
    parsed.sections.iter().filter(|s| !has_content(parsed, s)).map(at_header).collect()
}

fn missing_colon(parsed: &Parsed) -> Vec<Place> {
    if parsed.numpy_style {
        return Vec::new();
    }
    parsed
        .bare
        .iter()
        .filter(|b| GOOGLE.contains(&b.name))
        .filter(|b| parsed.lines.get(b.line + 1).is_some_and(|next| indent_of(next) > b.indent))
        .map(|b| (b.line, b.indent, b.name.chars().count()))
        .collect()
}

fn overindented_section(parsed: &Parsed) -> Vec<Place> {
    parsed.sections.iter().filter(|s| s.indent > parsed.base).map(at_header).collect()
}

fn overindented_underline(parsed: &Parsed) -> Vec<Place> {
    parsed
        .sections
        .iter()
        .filter_map(|s| {
            let line = &parsed.lines[s.underline?];
            let indent = indent_of(line);
            (indent > parsed.base).then_some((s.underline?, indent, line.trim().chars().count()))
        })
        .collect()
}

fn out_of_order(parsed: &Parsed) -> Vec<Place> {
    let mut highest = 0;
    let mut found = Vec::new();
    for section in parsed.sections.iter().filter(|s| s.underline.is_some()) {
        let Some(rank) = ORDER.iter().position(|t| *t == section.canonical) else { continue };
        if rank < highest {
            found.push(at_header(section));
        }
        highest = highest.max(rank);
    }
    found
}

type Layout = fn(&Parsed) -> Vec<Place>;

fn layout(problem: &str) -> Option<Layout> {
    Some(match problem {
        "section-name-case" => non_capitalized,
        "section-name-newline" => newline_after_name,
        "section-underline-missing" => dashed_underline,
        "section-underline-gap" => underline_after_name,
        "section-underline-length" => mismatched_underline,
        "section-blank-before-content" => blank_before_content,
        "section-no-blank-after" => no_blank_after,
        "section-no-blank-before" => no_blank_before,
        "section-no-blank-after-last" => no_blank_after_last,
        "section-empty" => empty_section,
        "section-colon-missing" => missing_colon,
        "section-overindented" => overindented_section,
        "section-underline-overindented" => overindented_underline,
        "section-order" => out_of_order,
        _ => return None,
    })
}

/// The hit of a place of the docstring `leaf`.
fn hit(leaf: &SyntaxNode, parsed: &Parsed, (line, column, length): Place) -> Hit {
    let token = text(leaf);
    let prefix = token.chars().take_while(|c| "rRuUbB".contains(*c)).count();
    let quote = if token[prefix..].starts_with("\"\"\"") || token[prefix..].starts_with("'''") { TRIPLE_QUOTE_LEN } else { 1 };
    let before: usize = parsed.lines[..line].iter().map(|l| l.chars().count() + 1).sum();
    let span = leaf.span;
    let start = span.start_offset() + prefix + quote + before + column;
    Span::new(span.start_line() + line, column + 1, span.start_line() + line, column + 1 + length, start, start + length)
        .map_or_else(|_| Hit::at(span), Hit::at)
}

fn layout_check(problem: &str) -> Option<FindBoxed> {
    let find = layout(problem)?;
    Some(Box::new(move |root, _| {
        super::docstring::docstrings(root)
            .into_iter()
            .flat_map(|leaf| {
                let parsed = parse(leaf);
                find(&parsed).into_iter().map(|place| hit(leaf, &parsed, place)).collect::<Vec<_>>()
            })
            .collect()
    }))
}

// ---- what the sections say about the function ----

fn has_section(parsed: &Parsed, names: &[&str]) -> bool {
    parsed.sections.iter().any(|s| names.contains(&s.canonical.to_lowercase().as_str()))
}

fn is_generator(function: &SyntaxNode) -> bool {
    !own_scope(function, &["yield_expr", "yield_stmt"]).is_empty()
}

fn returns_a_value(function: &SyntaxNode) -> bool {
    own_scope(function, &["return_stmt"])
        .iter()
        .any(|r| r.children.get(1).is_some_and(|value| text(value) != "None"))
}

fn is_stub(function: &SyntaxNode) -> bool {
    let Some(block) = function.children.iter().find(|c| c.kind == "block") else { return true };
    let body = statements(block);
    let skip = usize::from(docstring(function).is_some());
    body[skip.min(body.len())..].iter().all(|s| {
        let source = text(s);
        let source = source.trim();
        matches!(source, "pass" | "...") || source.starts_with("raiseNotImplementedError")
    })
}

fn decorators_of(ancestors: &[&SyntaxNode]) -> Vec<String> {
    let from = ancestors.len().saturating_sub(2);
    ancestors[from..].iter().filter(|a| a.kind == "decorated").flat_map(|a| decorator_names(a)).collect()
}

fn last_segment(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn is_property(decorators: &[String]) -> bool {
    decorators.iter().any(|d| {
        let last = last_segment(d);
        last.ends_with("property") || last == "setter" || last == "deleter" || last == "getter"
    })
}

fn is_abstract(decorators: &[String]) -> bool {
    decorators.iter().any(|d| matches!(last_segment(d), "abstractmethod" | "overload"))
}

/// A function with a docstring that has at least one section, so it follows a sectioned layout.
struct Documented<'t> {
    function: &'t SyntaxNode,
    doc: &'t SyntaxNode,
    parsed: Parsed,
    decorators: Vec<String>,
}

fn documented(root: &SyntaxNode) -> Vec<Documented<'_>> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|visit| {
            let doc = docstring(visit.node)?;
            let parsed = parse(doc);
            let decorators = decorators_of(&visit.ancestors);
            (!parsed.sections.is_empty() && !is_stub(visit.node) && !is_abstract(&decorators))
                .then_some(Documented { function: visit.node, doc, parsed, decorators })
        })
        .collect()
}

fn header_hit(item: &Documented<'_>, names: &[&str]) -> Vec<Hit> {
    item.parsed
        .sections
        .iter()
        .filter(|s| names.contains(&s.canonical.to_lowercase().as_str()))
        .map(|s| hit(item.doc, &item.parsed, at_header(s)))
        .collect()
}

fn missing_returns(root: &SyntaxNode) -> Vec<Hit> {
    documented(root)
        .iter()
        .filter(|d| !is_property(&d.decorators) && !is_generator(d.function))
        .filter(|d| returns_a_value(d.function) && !has_section(&d.parsed, &["returns", "return"]))
        .map(|d| Hit::at(d.doc.span))
        .collect()
}

fn extraneous_returns(root: &SyntaxNode) -> Vec<Hit> {
    documented(root)
        .iter()
        .filter(|d| !is_generator(d.function) && !returns_a_value(d.function))
        .filter(|d| own_scope(d.function, &["raise_stmt"]).is_empty())
        .flat_map(|d| header_hit(d, &["returns", "return"]))
        .collect()
}

fn missing_yields(root: &SyntaxNode) -> Vec<Hit> {
    documented(root)
        .iter()
        .filter(|d| is_generator(d.function) && !has_section(&d.parsed, &["yields", "yield"]))
        .map(|d| Hit::at(d.doc.span))
        .collect()
}

fn extraneous_yields(root: &SyntaxNode) -> Vec<Hit> {
    documented(root)
        .iter()
        .filter(|d| !is_generator(d.function))
        .flat_map(|d| header_hit(d, &["yields", "yield"]))
        .collect()
}

/// The raise statements of `function` that are not in a nested scope, with the try bodies left out.
fn raises(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_raises(function, &mut found);
    found
}

fn collect_raises<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let protected = node.kind == "try_stmt";
    let mut first_block = true;
    for child in &node.children {
        if matches!(child.kind.as_str(), "funcdef" | "classdef" | "lambdef") {
            continue;
        }
        if protected && child.kind == "block" && std::mem::take(&mut first_block) {
            continue;
        }
        if child.kind == "raise_stmt" {
            found.push(child);
        }
        collect_raises(child, found);
    }
}

/// The exception a raise statement names, `None` for a bare re-raise or a raised variable.
fn raised_name(statement: &SyntaxNode) -> Option<String> {
    let value = text(statement.children.get(1)?);
    let called = value.split('(').next().unwrap_or_default();
    let last = last_segment(called);
    let named = last.chars().all(|c| c.is_alphanumeric() || c == '_');
    (named && last.starts_with(|c: char| c.is_uppercase())).then(|| last.to_owned())
}

fn missing_exception(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for item in documented(root).iter().filter(|d| !has_section(&d.parsed, &["raises"])) {
        let mut seen = BTreeSet::new();
        for statement in raises(item.function) {
            let named = raised_name(statement).filter(|n| n != "NotImplementedError");
            if named.is_some_and(|name| seen.insert(name)) {
                found.push(Hit::at(statement.span));
            }
        }
    }
    found
}

/// The names the entries of a section document: `name:` or `name (type):` of a Google layout, a
/// line of names at the header's indent of a numpy layout.
fn entries(parsed: &Parsed, section: &Section) -> Vec<String> {
    let from = section.underline.unwrap_or(section.line) + 1;
    let lines = &parsed.lines[from.min(section.end)..section.end];
    let Some(first) = lines.iter().find(|l| !is_blank(l)) else { return Vec::new() };
    let level = indent_of(first);
    lines
        .iter()
        .filter(|l| !is_blank(l) && indent_of(l) == level)
        .flat_map(|l| entry_names(l.trim()))
        .collect()
}

fn entry_names(line: &str) -> Vec<String> {
    let head = line.split([':', '(']).next().unwrap_or_default();
    let names: Vec<String> = head.split(',').map(|n| n.trim().trim_start_matches('*').to_owned()).collect();
    let word = |n: &String| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_');
    if names.iter().all(word) { names } else { Vec::new() }
}

fn extraneous_exception(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for item in documented(root) {
        let raised = raises(item.function);
        let names: BTreeSet<String> = raised.iter().filter_map(|r| raised_name(r)).collect();
        if names.len() != raised.len() {
            continue;
        }
        for section in item.parsed.sections.iter().filter(|s| s.canonical == "Raises") {
            let unraised: Vec<String> = entries(&item.parsed, section)
                .into_iter()
                .filter(|n| !names.contains(last_segment(n)))
                .collect();
            if !unraised.is_empty() {
                let place = hit(item.doc, &item.parsed, at_header(section));
                found.push(Hit::with(place.span, unraised.join(", ")));
            }
        }
    }
    found
}

fn takes_keywords(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .take_while(|c| c.kind != "block")
        .any(|c| leaves(c).iter().any(|l| text(l) == "**"))
}

fn extraneous_parameter(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for item in documented(root).iter().filter(|d| !takes_keywords(d.function)) {
        let parameters = parameter_names(item.function);
        for section in item.parsed.sections.iter().filter(|s| {
            PARAMETER_SECTIONS.contains(&s.canonical.to_lowercase().as_str())
        }) {
            if entries(&item.parsed, section).iter().any(|n| !parameters.contains(n)) {
                found.push(hit(item.doc, &item.parsed, at_header(section)));
            }
        }
    }
    found
}

fn property_with_verb(root: &SyntaxNode) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| is_property(&decorators_of(&v.ancestors)) && !decorators_of(&v.ancestors).iter().any(|d| last_segment(d) == "setter"))
        .filter_map(|v| docstring(v.node))
        .filter(|doc| {
            let source = body(doc);
            let word = source.split_whitespace().next().unwrap_or_default().to_lowercase();
            VERBS.contains(&word.as_str())
        })
        .map(|doc| Hit::at(doc.span))
        .collect()
}

/// The finder of a problem about the sections of a docstring, or `None` for another problem.
pub fn section_check(problem: &str) -> Option<FindBoxed> {
    if let Some(found) = layout_check(problem) {
        return Some(found);
    }
    let find: fn(&SyntaxNode) -> Vec<Hit> = match problem {
        "returns-missing" => missing_returns,
        "returns-extraneous" => extraneous_returns,
        "yields-missing" => missing_yields,
        "yields-extraneous" => extraneous_yields,
        "exception-missing" => missing_exception,
        "exception-extraneous" => extraneous_exception,
        "parameter-extraneous" => extraneous_parameter,
        "property-verb" => property_with_verb,
        _ => return None,
    };
    Some(Box::new(move |root, _| find(root)))
}

#[cfg(test)]
mod tests {
    use super::known;

    #[test]
    fn a_title_is_known_whatever_its_case() {
        assert_eq!(known("keyword args"), Some("Keyword Args"));
        assert_eq!(known("RETURNS"), Some("Returns"));
        // the Kelvin sign has the lowercase `k`
        assert_eq!(known("\u{212a}eyword Args"), Some("Keyword Args"));
        assert_eq!(known("Return Type"), None);
        assert_eq!(known("Args "), None);
    }
}
