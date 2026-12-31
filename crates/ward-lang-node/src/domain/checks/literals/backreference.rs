//! The check of backreferences that can never take a value.

use super::{last_index, leaf_text, nodes_of};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const REGEX: &str = "RegularExpressionLiteral";
const NAME_OFFSET: usize = 3;

/// Reports a backreference that can never take a value, like ESLint `no-useless-backreference`:
/// a reference to a group that comes later in the pattern, to a group it is inside, or to a group
/// in another alternative. Each is reported at the start of its regular expression literal.
#[derive(Debug, Clone)]
pub struct UselessBackreferenceCheck {
    message: String,
}

impl UselessBackreferenceCheck {
    /// The check; `message` names the backreference as `{value}`.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for UselessBackreferenceCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        for node in nodes_of(root, &[REGEX]) {
            let literal: Vec<char> = leaf_text(node).chars().collect();
            let end = last_index(&literal, '/').unwrap_or(0);
            if end == 0 {
                continue;
            }
            for reference in useless_references(&literal[1..end]) {
                matches.push(RuleMatch::at(
                    node.span,
                    self.message.replace("{value}", &reference),
                ));
            }
        }
        matches
    }
}

/// One level of the path of enclosing alternatives: the parenthesis index and the alternative.
type Level = (Option<usize>, usize);

/// A capturing group: the index of its parenthesis, of its closing one, and its path.
#[derive(Debug, Clone)]
struct Group {
    open: usize,
    close: Option<usize>,
    path: Vec<Level>,
}

/// A backreference: its number, its text, its index and its path.
#[derive(Debug, Clone)]
struct Reference {
    number: u64,
    text: String,
    index: usize,
    path: Vec<Level>,
}

/// The backreferences of a pattern that can never take a value, as their text.
fn useless_references(pattern: &[char]) -> Vec<String> {
    let mut scan = ReferenceScan {
        pattern,
        groups: BTreeMap::new(),
        references: Vec::new(),
        frames: vec![Frame {
            index: None,
            group: None,
            alternative: 0,
        }],
        count: 0,
    };
    scan.run();
    scan.references
        .iter()
        .filter(|reference| {
            scan.groups
                .get(&reference.number)
                .is_some_and(|group| useless(group, reference, reads_backwards(pattern, group, reference)))
        })
        .map(|reference| reference.text.clone())
        .collect()
}

/// Whether the innermost assertion that holds both the group and the reference is a lookbehind,
/// which matches from right to left, so that a group written after its reference has a value.
fn reads_backwards(pattern: &[char], group: &Group, reference: &Reference) -> bool {
    let shared = group.path.iter().zip(&reference.path).take_while(|(left, right)| left.0 == right.0);
    shared
        .filter_map(|(level, _)| level.0)
        .filter_map(|open| assertion_direction(pattern.get(open + 1..)?))
        .last()
        .unwrap_or(false)
}

/// Whether the parenthesis that `after` follows opens a lookbehind (true) or a lookahead (false).
fn assertion_direction(after: &[char]) -> Option<bool> {
    match after {
        ['?', '=' | '!', ..] => Some(false),
        ['?', '<', '=' | '!', ..] => Some(true),
        _ => None,
    }
}

fn useless(group: &Group, reference: &Reference, backwards: bool) -> bool {
    !backwards && group.open > reference.index
        || group.close.is_some_and(|close| close > reference.index) && group.open < reference.index
        || divergent(&group.path, &reference.path)
}

/// Whether two paths split inside a common group, one reference in another alternative.
fn divergent(group: &[Level], reference: &[Level]) -> bool {
    for (left, right) in group.iter().zip(reference) {
        if left.0 != right.0 {
            return false;
        }
        if left.1 != right.1 {
            return true;
        }
    }
    false
}

/// A parenthesis frame: its index, its group number, and the alternative currently open.
#[derive(Debug, Clone, Copy)]
struct Frame {
    index: Option<usize>,
    group: Option<u64>,
    alternative: usize,
}

/// A single pass over a pattern: its groups, and the backreferences with their paths.
struct ReferenceScan<'p> {
    pattern: &'p [char],
    groups: BTreeMap<u64, Group>,
    references: Vec<Reference>,
    frames: Vec<Frame>,
    count: u64,
}

impl ReferenceScan<'_> {
    fn run(&mut self) {
        let mut index = 0;
        while index < self.pattern.len() {
            index = match self.pattern[index] {
                '\\' => self.escape(index),
                '[' => self.skip_class(index),
                '(' => self.open(index),
                ')' => {
                    self.close(index);
                    index + 1
                }
                c => {
                    if c == '|' {
                        self.alternate();
                    }
                    index + 1
                }
            };
        }
    }

    fn escape(&mut self, start: usize) -> usize {
        let mut end = start + 1;
        if !self
            .pattern
            .get(end)
            .is_some_and(|c| ('1'..='9').contains(c))
        {
            return start + 2;
        }
        while self.pattern.get(end).is_some_and(char::is_ascii_digit) {
            end += 1;
        }
        let digits: String = self.pattern[start + 1..end].iter().collect();
        self.references.push(Reference {
            number: digits.parse().unwrap_or(u64::MAX),
            text: self.pattern[start..end].iter().collect(),
            index: start,
            path: self.path(),
        });
        end
    }

    fn skip_class(&self, start: usize) -> usize {
        let mut index = start + 1;
        while index < self.pattern.len() && self.pattern[index] != ']' {
            index += if self.pattern[index] == '\\' { 2 } else { 1 };
        }
        index + 1
    }

    fn capturing(&self, index: usize) -> bool {
        let at = |offset: usize| self.pattern.get(index + offset).copied();
        at(1) != Some('?')
            || at(2) == Some('<') && at(NAME_OFFSET).is_some_and(|c| c != '=' && c != '!')
    }

    fn open(&mut self, index: usize) -> usize {
        let group = if self.capturing(index) {
            self.count += 1;
            let path = self.path();
            self.groups.insert(
                self.count,
                Group {
                    open: index,
                    close: None,
                    path,
                },
            );
            Some(self.count)
        } else {
            None
        };
        self.frames.push(Frame {
            index: Some(index),
            group,
            alternative: 0,
        });
        index + 1
    }

    fn close(&mut self, index: usize) {
        if self.frames.len() <= 1 {
            return;
        }
        let frame = self.frames.pop();
        if let Some(group) = frame
            .and_then(|frame| frame.group)
            .and_then(|number| self.groups.get_mut(&number))
        {
            group.close = Some(index);
        }
    }

    fn alternate(&mut self) {
        if let Some(top) = self.frames.last_mut() {
            top.alternative += 1;
        }
    }

    /// The enclosing frames with their alternatives, outermost first.
    fn path(&self) -> Vec<Level> {
        self.frames
            .iter()
            .map(|frame| (frame.index, frame.alternative))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn useless(pattern: &str) -> Vec<String> {
        useless_references(&pattern.chars().collect::<Vec<_>>())
    }

    #[test]
    fn references_that_never_take_a_value_are_found() {
        assert_eq!(useless("(a)\\1"), Vec::<String>::new());
        assert_eq!(useless("\\1(a)"), vec!["\\1"]);
        assert_eq!(useless("(a\\1)"), vec!["\\1"]);
        assert_eq!(useless("(a)|\\1"), vec!["\\1"]);
        assert_eq!(useless("(?:a)\\1"), Vec::<String>::new());
        assert_eq!(useless("[(]\\1"), Vec::<String>::new());
    }
}
