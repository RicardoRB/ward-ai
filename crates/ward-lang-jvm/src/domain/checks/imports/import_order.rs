//! The order of the imports: the groups come in their listed order, each import sits in the group
//! it best matches, imports inside a group are sorted, and groups are separated by a blank line.
//! A group is a name prefix, or a regular expression between slashes.
use crate::domain::checks::imports::import_declarations::{Import, declarations};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_engine::domain::regex::JavaRegex;

/// What a rule body configures.
#[derive(Clone)]
pub struct Order {
    /// The groups, first to last; empty for one group.
    pub groups: Vec<String>,
    /// Whether the imports of a group are sorted.
    pub ordered: bool,
    /// Whether groups are separated by a blank line.
    pub separated: bool,
    /// Whether sorting is case-sensitive.
    pub case_sensitive: bool,
}

/// A group: a name prefix or a regular expression.
enum Group {
    Prefix(String),
    Regex(Box<JavaRegex>),
}

impl Group {
    fn parse(written: &str) -> Result<Self, String> {
        if written.len() >= 2 && written.starts_with('/') && written.ends_with('/') {
            let source = &written[1..written.len() - 1];
            return JavaRegex::new(&format!("\\A(?:{source})"))
                .map(|regex| Self::Regex(Box::new(regex)))
                .map_err(|error| error.reason().to_owned());
        }
        Ok(Self::Prefix(written.to_owned()))
    }

    /// How well the group matches a name, or none.
    fn score(&self, name: &str) -> Option<usize> {
        match self {
            Self::Prefix(prefix) => name.starts_with(prefix.as_str()).then_some(prefix.len()),
            Self::Regex(regex) => regex.captures(name).and_then(|c| c.range(0)).map(|r| r.1),
        }
    }
}

/// The finder of the `import-order` check; `{value}` is the imported name.
pub fn import_order(order: &Order) -> Result<FindBoxed, String> {
    let groups = order
        .groups
        .iter()
        .map(|written| Group::parse(written))
        .collect::<Result<Vec<_>, _>>()?;
    let order = Order {
        groups: Vec::new(),
        ..order.clone()
    };
    Ok(Box::new(move |root, unit| {
        let lines = lines_of(unit);
        let mut hits = Vec::new();
        let mut previous: Option<(Import, usize)> = None;
        for declaration in declarations(root) {
            let group = group_of(&groups, &declaration.name);
            let flagged = previous.as_ref().is_some_and(|(before, at)| {
                misplaced(&order, (before, *at), (&declaration, group), &lines)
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
    order: &Order,
    before: (&Import, usize),
    current: (&Import, usize),
    lines: &[String],
) -> bool {
    if before.1 != current.1 {
        return current.1 < before.1
            || (order.separated && unseparated(before.0, current.0, lines));
    }
    let (left, right) = (before.0.full_name(), current.0.full_name());
    order.ordered && compare(&left, &right, order.case_sensitive).is_gt()
}

/// The lines of a unit, empty when its text is missing.
pub(super) fn lines_of(unit: &SourceUnit) -> Vec<String> {
    if unit.text().is_empty() {
        return Vec::new();
    }
    unit.text()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_owned)
        .collect()
}

fn unseparated(previous: &Import, current: &Import, lines: &[String]) -> bool {
    !lines.is_empty() && blank_between(lines, previous, current) == 0
}

/// The blank lines strictly between the end of `previous` and the start of `current`.
pub(super) fn blank_between(lines: &[String], previous: &Import, current: &Import) -> usize {
    let (after, before) = (previous.span.end_line(), current.span.start_line());
    ((after + 1)..before)
        .filter(|line| lines.get(line - 1).is_some_and(|l| l.trim().is_empty()))
        .count()
}

fn compare(left: &str, right: &str, case_sensitive: bool) -> std::cmp::Ordering {
    if case_sensitive {
        left.cmp(right)
    } else {
        left.to_lowercase().cmp(&right.to_lowercase())
    }
}

/// The index of the best matching group: the longest prefix, or the earliest match.
fn group_of(groups: &[Group], name: &str) -> usize {
    let mut best = groups.len();
    let mut best_score: Option<usize> = None;
    for (index, group) in groups.iter().enumerate() {
        let score = group.score(name);
        if score > best_score {
            best = index;
            best_score = score;
        }
    }
    best
}
