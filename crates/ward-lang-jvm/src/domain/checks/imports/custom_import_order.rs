//! Imports checked against an ordered list of groups. A group is a list of tokens, and an import
//! belongs to the first group that holds a token matching it: `STATIC` for a static import,
//! `SPECIAL_IMPORTS`, `STANDARD_JAVA_PACKAGE` or `THIRD_PARTY_PACKAGE` for a name matching the
//! matching regular expression. Groups are written separated by `###`, and the tokens of one
//! group by `####`.
use crate::domain::checks::imports::import_order::{blank_between, lines_of};
use crate::domain::checks::imports::import_declarations::{Import, declarations};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The text that separates the groups of an import order.
const GROUP_SEPARATOR: &[u8] = b"###";

const TOKENS: [&str; 4] = [
    "STATIC",
    "SPECIAL_IMPORTS",
    "STANDARD_JAVA_PACKAGE",
    "THIRD_PARTY_PACKAGE",
];

/// What a rule body configures.
pub struct Rules {
    /// The groups, as written in the rule option.
    pub order: String,
    /// The pattern of `SPECIAL_IMPORTS`.
    pub special: String,
    /// The pattern of `STANDARD_JAVA_PACKAGE`.
    pub standard: String,
    /// The pattern of `THIRD_PARTY_PACKAGE`.
    pub third_party: String,
    /// Whether the imports of a group are sorted.
    pub sort_alphabetically: bool,
    /// Whether a blank line must separate groups.
    pub separate_lines: bool,
}

struct Patterns {
    special: JavaRegex,
    standard: JavaRegex,
    third_party: JavaRegex,
}

fn compile(source: &str) -> Result<JavaRegex, String> {
    JavaRegex::new(source).map_err(|error| error.reason().to_owned())
}

/// Drops trailing empty parts, as `String#split` does.
fn split_trimmed(parts: Vec<&str>) -> Vec<&str> {
    let mut parts = parts;
    while parts.last().is_some_and(|last| last.is_empty()) {
        parts.pop();
    }
    parts
}

/// Splits on `###` that is not part of a longer run of `#`.
fn split_groups(order: &str) -> Vec<&str> {
    let bytes = order.as_bytes();
    let mut parts = Vec::new();
    let (mut start, mut at) = (0, 0);
    while at + GROUP_SEPARATOR.len() <= bytes.len() {
        let alone = &bytes[at..at + GROUP_SEPARATOR.len()] == GROUP_SEPARATOR
            && (at == 0 || bytes[at - 1] != b'#')
            && bytes.get(at + GROUP_SEPARATOR.len()) != Some(&b'#');
        if alone {
            parts.push(&order[start..at]);
            at += GROUP_SEPARATOR.len();
            start = at;
        } else {
            at += 1;
        }
    }
    parts.push(&order[start..]);
    split_trimmed(parts)
}

fn parse_groups(order: &str) -> Result<Vec<Vec<String>>, String> {
    if order.trim().is_empty() {
        return Ok(Vec::new());
    }
    split_groups(order)
        .into_iter()
        .map(|group| {
            split_trimmed(group.split("####").collect())
                .into_iter()
                .map(|token| {
                    let token = token.trim();
                    TOKENS
                        .contains(&token)
                        .then(|| token.to_owned())
                        .ok_or_else(|| format!("unknown import group token '{token}'"))
                })
                .collect()
        })
        .collect()
}

fn token_matches(token: &str, import: &Import, patterns: &Patterns) -> bool {
    if token == "STATIC" {
        return import.is_static;
    }
    if import.is_static {
        return false;
    }
    match token {
        "SPECIAL_IMPORTS" => patterns.special.is_match(&import.name),
        "STANDARD_JAVA_PACKAGE" => patterns.standard.is_match(&import.name),
        "THIRD_PARTY_PACKAGE" => patterns.third_party.is_match(&import.name),
        _ => false,
    }
}

/// The index of the first group holding a matching token.
fn group_of(groups: &[Vec<String>], import: &Import, patterns: &Patterns) -> Option<usize> {
    groups
        .iter()
        .position(|group| group.iter().any(|t| token_matches(t, import, patterns)))
}

/// The finder of the `custom-import-order` check; `{value}` is the imported name.
pub fn custom_import_order(rules: &Rules) -> Result<FindBoxed, String> {
    let patterns = Patterns {
        special: compile(&rules.special)?,
        standard: compile(&rules.standard)?,
        third_party: compile(&rules.third_party)?,
    };
    let groups = parse_groups(&rules.order)?;
    let (sort, separate) = (rules.sort_alphabetically, rules.separate_lines);
    Ok(Box::new(move |root, unit| {
        let lines = lines_of(unit);
        let mut hits = Vec::new();
        let mut previous: Option<(Import, usize)> = None;
        for declaration in declarations(root) {
            let Some(group) = group_of(&groups, &declaration, &patterns) else {
                hits.push(Hit::with(declaration.span, declaration.full_name()));
                continue;
            };
            let flagged = previous.as_ref().is_some_and(|(before, at)| {
                let blank =
                    (!lines.is_empty()).then(|| blank_between(&lines, before, &declaration));
                misplaced(
                    (before, *at),
                    (&declaration, group),
                    blank,
                    (sort, separate),
                )
            });
            if flagged {
                hits.push(Hit::with(declaration.span, declaration.full_name()));
            }
            previous = Some((declaration, group));
        }
        hits
    }))
}

fn misplaced(
    before: (&Import, usize),
    current: (&Import, usize),
    blank: Option<usize>,
    (sort, separate): (bool, bool),
) -> bool {
    if before.1 != current.1 {
        return current.1 < before.1 || (separate && blank == Some(0));
    }
    (separate && blank.is_some_and(|count| count > 0))
        || (sort && before.0.full_name() > current.0.full_name())
}
