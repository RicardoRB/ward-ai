//! Doc comment text that Markdown reads in another way than the author meant: a link whose target breaks across lines,
//! a footnote reference without a footnote, and an item name or bare URL written without backticks. The text of a
//! comment is read line by line; fenced and indented code, inline code, link targets, autolinks and quotes are not
//! text, and what the tree cannot say about the Markdown around a line makes the rules report one finding per line.
use super::Found;
use super::doc_sections::{doc_runs, visit_siblings};
use crate::domain::trees::text;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The indent from which a line after a blank line is an indented code block.
const CODE_BLOCK_INDENT: usize = 4;

/// A link whose target starts on this line and has no closing parenthesis on it.
static OPEN_TARGET: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"\[[^\]]*\]\([^)"'\s][^)"']*$"#));
/// A footnote reference `[^1]`, and the colon of a definition after it.
static FOOTNOTE: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"\[\^(\d+)\](:?)"));
/// The label of a footnote definition at the start of a line.
static DEFINITION: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"^\s*\[\^(\d+)\]:"));
/// A link target in parentheses after the text of a link, and a reference definition.
static TARGET: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"\]\([^)]*\)|<[^>\s]*>"));
static HTTP_LINK: LazyLock<StdBuiltin> =
    LazyLock::new(|| StdBuiltin::new(r"\[[^\]]*\]\(https?://[^)]*\)"));
static REFERENCE: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"^\s*\[[^\]]+\]:"));

/// Names that look like items and are written in plain text, and the words of the Markdown a camel-case word is.
const PLAIN_NAMES: [&str; 81] = [
    "KiB", "MiB", "GiB", "TiB", "PiB", "EiB", "MHz", "GHz", "THz", "AccessKit", "CoAP", "CoreFoundation",
    "CoreGraphics", "CoreText", "DevOps", "Direct2D", "Direct3D", "DirectWrite", "DirectX", "ECMAScript", "GPLv2",
    "GPLv3", "GitHub", "GitLab", "IPv4", "IPv6", "InfiniBand", "RoCE", "ClojureScript", "CoffeeScript", "JavaScript",
    "PostScript", "PureScript", "TypeScript", "PowerPC", "PowerShell", "WebAssembly", "NaN", "NaNs", "OAuth",
    "GraphQL", "SQLite", "MySQL", "PostgreSQL", "MariaDB", "MongoDB", "OCaml", "OpenAL", "OpenDNS", "OpenGL",
    "OpenMP", "OpenSSH", "OpenSSL", "OpenStreetMap", "OpenTelemetry", "OpenType", "WebAuthn", "WebGL", "WebGL2",
    "WebGPU", "WebRTC", "WebSocket", "WebTransport", "WebP", "OpenExr", "YCbCr", "sRGB", "TensorFlow", "TrueType",
    "iOS", "macOS", "FreeBSD", "NetBSD", "OpenBSD", "NixOS", "TeX", "LaTeX", "BibTeX", "BibLaTeX", "MinGW",
    "CamelCase",
];

/// One line of a doc comment: where it is and what it says after the marker and the space that follows it.
struct DocLine {
    span: Span,
    text: String,
}

/// A line comment, or a line of a block comment, as a doc line.
fn doc_lines(comment: &SyntaxNode) -> Vec<DocLine> {
    let written = text(comment);
    let (body, line) = match written.strip_prefix("///").or_else(|| written.strip_prefix("//!")) {
        Some(rest) => (rest.to_owned(), true),
        None => (written.trim_start_matches("/**").trim_start_matches("/*!").trim_end_matches("*/").to_owned(), false),
    };
    let make = |line: &str| DocLine { span: comment.span, text: line.strip_prefix(' ').unwrap_or(line).to_owned() };
    if line {
        vec![make(&body)]
    } else {
        body.lines().map(|l| make(l.trim_start().trim_start_matches('*'))).collect()
    }
}

/// The runs of doc comments of a file, each as its lines.
fn runs(root: &SyntaxNode) -> Vec<Vec<DocLine>> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for run in doc_runs(siblings) {
            found.push(run.iter().flat_map(|c| doc_lines(c)).collect());
        }
    });
    found
}

/// The index of each line that is text, with the line as plain text: no code, no quotes, no reference definitions.
fn prose(lines: &[DocLine]) -> Vec<(usize, String)> {
    let (mut fenced, mut after_blank, mut in_list) = (false, true, false);
    let mut kept = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.text.trim_start();
        let indent = line.text.len() - trimmed.len();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            after_blank = false;
            continue;
        }
        if fenced {
            continue;
        }
        if trimmed.is_empty() {
            after_blank = true;
            continue;
        }
        if indent >= CODE_BLOCK_INDENT && after_blank && !in_list {
            continue;
        }
        in_list = if after_blank && indent == 0 { is_item(trimmed) } else { in_list || is_item(trimmed) };
        if !trimmed.starts_with('>') && !REFERENCE.is_match(trimmed) {
            kept.push((index, without_code(&line.text)));
        }
        after_blank = false;
    }
    kept
}

fn is_item(line: &str) -> bool {
    ["- ", "* ", "+ "].iter().any(|marker| line.starts_with(marker)) || line.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())
}

/// The line with each inline code span replaced by a space.
fn without_code(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let ticks = rest[start..].chars().take_while(|c| *c == '`').count();
        let fence = "`".repeat(ticks);
        let after = &rest[start + ticks..];
        match closing(after, &fence) {
            Some(end) => {
                out.push_str(&rest[..start]);
                out.push(' ');
                rest = &after[end + ticks..];
            }
            None => {
                out.push_str(&rest[..start + ticks]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Where the first run of exactly the ticks of `fence` starts in `text`.
fn closing(text: &str, fence: &str) -> Option<usize> {
    let mut offset = 0;
    while let Some(at) = text[offset..].find(fence) {
        let start = offset + at;
        let run = text[start..].chars().take_while(|c| *c == '`').count();
        if run == fence.len() {
            return Some(start);
        }
        offset = start + run;
    }
    None
}

/// A link whose target starts on a line and goes on in the next one.
pub(super) fn doc_broken_link(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    for lines in runs(root) {
        let prose = prose(&lines);
        for pair in prose.windows(2) {
            let (index, line) = &pair[0];
            let next_follows = pair[1].0 == index + 1;
            if next_follows && OPEN_TARGET.is_match(line.trim_end()) {
                found.push(Found::sure(lines[*index].span));
            }
        }
    }
    found
}

/// A footnote reference `[^1]` of a doc comment that defines no footnote of that number.
pub(super) fn doc_suspicious_footnotes(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    for lines in runs(root) {
        let defined: BTreeSet<&str> = lines
            .iter()
            .filter_map(|line| DEFINITION.captures(&line.text).and_then(|c| c.get(1)).map(|m| m.as_str()))
            .collect();
        for (index, line) in prose(&lines) {
            let missing = FOOTNOTE.captures_iter(&line).any(|c| {
                let start = c.get(0).map_or(0, |whole| whole.start());
                let escaped = line[..start].ends_with('\\');
                !escaped && c[2].is_empty() && !defined.contains(&c[1])
            });
            if missing {
                found.push(Found::sure(lines[index].span));
            }
        }
    }
    found
}

/// A line with a word that names an item, or a bare URL, outside backticks.
pub(super) fn doc_markdown(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    for lines in runs(root) {
        for (index, line) in prose(&lines) {
            let plain = HTTP_LINK.replace_all(&line, " ");
            let plain = TARGET.replace_all(&plain, " ");
            if plain.split(|c: char| c.is_whitespace() || c == '\'').any(is_unquoted_name) {
                found.push(Found::unsure(lines[index].span));
            }
        }
    }
    found
}

/// Whether a word of plain text spells an item or a bare URL: a path, a name with an underscore, a call, a name in
/// camel case or a link written out.
fn is_unquoted_name(raw: &str) -> bool {
    let edge = |c: char| !c.is_alphanumeric() && c != ':';
    let mut word = raw.trim_end_matches(edge);
    if raw.get(..word.len() + 2).is_some_and(|with_call| with_call.ends_with("()")) {
        word = &raw[..word.len() + 2];
    }
    word = word.trim_start_matches(edge);
    if word.starts_with(':') && !word.starts_with("::") {
        word = word.trim_start_matches(':');
    }
    if word.ends_with(':') && !word.ends_with("::") {
        word = word.trim_end_matches(':');
    }
    if PLAIN_NAMES.contains(&word) || word.chars().all(|c| c == ':') {
        return false;
    }
    if word.starts_with("http://") || word.starts_with("https://") {
        return true;
    }
    let underscore = word != "_" && !word.contains("\\_") && word.contains('_');
    if underscore && word.contains('-') {
        return false;
    }
    underscore || word.contains("::") || is_camel_case(word) || word.ends_with("()")
}

/// Whether a word starts with an uppercase letter, has two uppercase letters and a lowercase one, without a plural
/// ending counting as a letter.
fn is_camel_case(word: &str) -> bool {
    if word.starts_with(|c: char| c.is_ascii_digit() || c.is_ascii_lowercase()) {
        return false;
    }
    let stem = word
        .strip_suffix("es")
        .filter(|prefix| prefix.chars().all(|c| c.is_ascii_uppercase()) && prefix.ends_with(['S', 'X']))
        .or_else(|| word.strip_suffix("ified").filter(|prefix| prefix.chars().all(|c| c.is_ascii_uppercase())))
        .unwrap_or_else(|| word.strip_suffix('s').unwrap_or(word));
    stem.chars().all(char::is_alphanumeric)
        && stem.chars().filter(|c| c.is_uppercase()).take(2).count() > 1
        && stem.chars().any(char::is_lowercase)
}

/// The byte ranges of the inline code spans of a line, from the first backtick to the last.
fn code_spans(line: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(found) = line[at..].find('`') {
        let start = at + found;
        let ticks = line[start..].chars().take_while(|c| *c == '`').count();
        let body = start + ticks;
        match closing(&line[body..], &"`".repeat(ticks)) {
            Some(end) => {
                spans.push((start, body + end + ticks));
                at = body + end + ticks;
            }
            None => at = body,
        }
    }
    spans
}

/// Where a link whose text is the code span `(start, stop)` ends: after its `]`, and after the `(target)` or `[label]`
/// that follows. `None` when the span is not the whole text of a link.
fn link_end(line: &str, (start, stop): (usize, usize)) -> Option<usize> {
    let opened = line[..start].ends_with('[') && !line[..start - 1].ends_with('\\');
    if !opened || !line[stop..].starts_with(']') {
        return None;
    }
    let after = stop + 1;
    let closer = match line[after..].chars().next() {
        Some('(') => ')',
        Some('[') => ']',
        _ => return Some(after),
    };
    Some(line[after..].find(closer).map_or(after, |at| after + at + 1))
}

/// A link whose text is code, written against another code span with no space between.
pub(super) fn doc_link_code(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    for lines in runs(root) {
        for (index, _) in prose(&lines) {
            let line = &lines[index].text;
            let spans = code_spans(line);
            let adjacent = spans.iter().any(|span| {
                link_end(line, *span).is_some_and(|end| {
                    spans.iter().any(|other| other.0 == end || other.1 + 1 == span.0)
                })
            });
            if adjacent {
                found.push(Found::sure(lines[index].span));
            }
        }
    }
    found
}
