//! Runs one rule over one file, as `SecretScanCheck` does.

use super::allowlist::{Allowlist, Candidate};
use super::rule::{SecretMatch, SecretRule};
use super::{entropy, regions, TextFile};
use std::collections::HashSet;
use ward_analysis_engine::domain::regex::Captures;

/// The reason when a pattern could not finish on a file (the regex engine gave up).
pub const OVER_BUDGET: &str = "the rule exceeded its work budget";

impl SecretRule {
    /// The matches of the rule in `file`, under the allowlists of `global` and its own.
    pub fn matches(&self, file: &TextFile, global: &[Allowlist]) -> Vec<SecretMatch> {
        let skipped = |list: &Allowlist| list.skips_file(&file.path);
        if global.iter().chain(&self.allowlists).any(skipped) {
            return Vec::new();
        }
        if let Some(path) = &self.path {
            if file.path.is_empty() || (self.regex.is_none() && !path.is_match(&file.path)) {
                return Vec::new();
            }
            if self.regex.is_none() {
                return vec![SecretMatch { line: 0, column: 0 }];
            }
            if !path.is_match(&file.path) {
                return Vec::new();
            }
        }
        let lower = file.text.to_lowercase();
        if !self.keywords.is_empty() && !self.keywords.iter().any(|word| lower.contains(word.as_str())) {
            return Vec::new();
        }
        self.scan(file, &lower, global)
    }

    fn scan(&self, file: &TextFile, lower: &str, global: &[Allowlist]) -> Vec<SecretMatch> {
        let Some(regex) = &self.regex else { return Vec::new() };
        let starts = line_starts(&file.text);
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for (from, to) in regions::of(&file.text, lower, &self.keywords, self.multiline) {
            let slice = &file.text[from..to];
            for captures in regex.captures_all(slice) {
                let Some((start, end)) = captures.range(0) else { continue };
                let begin = from + byte_of(slice, start);
                if end > start && seen.insert(begin) && self.reported(file, (from, to), &captures, begin, global) {
                    found.push(position(&file.text, &starts, begin));
                }
            }
        }
        found
    }

    fn reported(&self, file: &TextFile, region: (usize, usize), captures: &Captures, begin: usize, global: &[Allowlist]) -> bool {
        let secret = secret_of(captures, self.secret_group);
        let enough = self.entropy.is_none_or(|limit| limit == 0.0 || entropy::of(&secret) > limit);
        if !enough {
            return false;
        }
        let line = line_of(&file.text, region, begin);
        let candidate = Candidate { path: &file.path, secret: &secret, matched: captures.text(0), line };
        !global.iter().chain(&self.allowlists).any(|list| list.allows(&candidate))
    }
}

fn byte_of(slice: &str, point: usize) -> usize {
    if slice.is_ascii() { point } else { slice.char_indices().nth(point).map_or(slice.len(), |(at, _)| at) }
}

fn secret_of(captures: &Captures, group: usize) -> String {
    let mut secret = captures.text(0);
    if group > 0 {
        secret = captures.text(group);
    } else if let Some(value) = (1..=captures.group_count()).map(|index| captures.text(index)).find(|value| !value.is_empty()) {
        secret = value;
    }
    secret.trim_matches('\n').to_owned()
}

fn line_of(text: &str, region: (usize, usize), at: usize) -> &str {
    let start = region.0.max(text[..at].rfind('\n').map_or(0, |newline| newline + 1));
    let end = text[at..].find('\n').map_or(region.1, |newline| region.1.min(at + newline));
    &text[start..end.max(start)]
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect()
}

fn position(text: &str, starts: &[usize], at: usize) -> SecretMatch {
    let index = starts.partition_point(|start| *start <= at) - 1;
    let column = text[starts[index]..at].chars().map(char::len_utf16).sum::<usize>() + 1;
    SecretMatch { line: u32::try_from(index + 1).unwrap_or(u32::MAX), column: u32::try_from(column).unwrap_or(u32::MAX) }
}

#[cfg(test)]
mod tests {
    use super::{line_starts, position};

    #[test]
    fn the_column_counts_utf16_units_so_an_astral_character_takes_two() {
        let text = "a😀b\nxy";
        let starts = line_starts(text);
        let at = text.find('b').expect("b is in the text");
        assert_eq!(position(text, &starts, at).column, 4);
        assert_eq!(position(text, &starts, text.find('y').expect("y")).column, 2);
    }
}
