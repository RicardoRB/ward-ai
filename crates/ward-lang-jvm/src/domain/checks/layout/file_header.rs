//! Checks on the header lines at the top of a file: fixed text, or one pattern for each line.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_engine::domain::regex::JavaRegex;

/// The place of a line, 1-based, in the text; the last line when the file is shorter.
fn line_span(text: &str, wanted: usize, fallback: Span) -> Span {
    let mut offset = 0;
    let mut found = (1, 0, 0);
    for (index, line) in text.split('\n').enumerate() {
        let length = line.trim_end_matches('\r').chars().count();
        found = (index + 1, offset, length);
        if index + 1 == wanted {
            break;
        }
        offset += line.chars().count() + 1;
    }
    let (line, start, length) = found;
    Span::new(line, 1, line, length + 1, start, start + length).unwrap_or(fallback)
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split('\n').map(|line| line.trim_end_matches('\r')).collect()
}

/// The 1-based number of the first header line the file does not meet, if any.
fn mismatch(file: &[&str], header: &[Line], ignored: &[usize]) -> Option<usize> {
    header.iter().enumerate().find_map(|(index, wanted)| {
        if ignored.contains(&(index + 1)) {
            return None;
        }
        let met = file.get(index).is_some_and(|line| wanted.accepts(line));
        (!met).then_some(index + 1)
    })
}

/// One line of a header: its text, or a pattern.
pub enum Line {
    /// The line must be this text.
    Text(String),
    /// The line must match this pattern.
    Pattern(Box<JavaRegex>),
}

impl Line {
    fn accepts(&self, line: &str) -> bool {
        match self {
            Self::Text(text) => text == line,
            Self::Pattern(pattern) => pattern.is_match(line),
        }
    }
}

/// The header lines of a text, each as written or as a pattern.
///
/// # Errors
/// Names the line whose pattern does not compile.
pub fn header_lines(text: &str, patterns: bool) -> Result<Vec<Line>, String> {
    lines_of(text)
        .into_iter()
        .map(|line| {
            if patterns {
                JavaRegex::new(line).map(|p| Line::Pattern(Box::new(p))).map_err(|e| format!("{line}: {}", e.reason()))
            } else {
                Ok(Line::Text(line.to_owned()))
            }
        })
        .collect()
}

/// A file whose first lines differ from the header of one of the `headers`; it reports the line of
/// the header that got furthest. A file that meets one header is fine, and no header means no check.
pub fn file_header(headers: Vec<Vec<Line>>, ignored: Vec<usize>) -> FindBoxed {
    Box::new(move |root, unit| {
        let file = lines_of(unit.text());
        let mut furthest = None;
        for header in &headers {
            match mismatch(&file, header, &ignored) {
                None => return Vec::new(),
                Some(at) => furthest = furthest.max(Some(at)),
            }
        }
        furthest.map(|at| vec![Hit::with(line_span(unit.text(), at, root.span), at.to_string())]).unwrap_or_default()
    })
}
