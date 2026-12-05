//! Reads the output of `git log -p -U0`: the added lines per commit and file.

use crate::domain::secrets::history::{AddedLine, HistoryPatch};

const FILE_MARK: &str = "+++ b/";
const NO_FILE: &str = "+++ /dev/null";
const DIFF: &str = "diff --git ";

/// How many commits `output` holds.
pub fn commits(output: &str, marker: &str) -> usize {
    output.matches(marker).count()
}

/// One patch per commit and file with added lines.
pub fn parse(output: &str, marker: &str, short_id: usize) -> Vec<HistoryPatch> {
    let mut parser = Parser { marker, short_id, patches: Vec::new(), lines: Vec::new(), commit: String::new(), path: String::new(), number: 0 };
    output.split('\n').for_each(|line| parser.read(line));
    parser.flush();
    parser.patches
}

struct Parser<'a> {
    marker: &'a str,
    short_id: usize,
    patches: Vec<HistoryPatch>,
    lines: Vec<AddedLine>,
    commit: String,
    path: String,
    number: u32,
}

impl Parser<'_> {
    fn read(&mut self, line: &str) {
        if let Some(id) = line.strip_prefix(self.marker) {
            self.flush();
            self.commit = id.chars().take(self.short_id).collect();
        } else if line.starts_with(DIFF) {
            self.flush();
        } else if let Some(path) = line.strip_prefix(FILE_MARK) {
            self.path = path.to_owned();
        } else if line.starts_with(NO_FILE) {
            self.path.clear();
        } else {
            self.content(line);
        }
    }

    fn content(&mut self, line: &str) {
        if let Some(start) = hunk_start(line) {
            self.number = start;
        } else if let (false, Some(text)) = (self.path.is_empty(), line.strip_prefix('+')) {
            self.lines.push(AddedLine { number: self.number, text: text.to_owned() });
            self.number += 1;
        }
    }

    /// Ends the patch of the current file and commit.
    fn flush(&mut self) {
        if !self.path.is_empty() && !self.lines.is_empty() {
            self.patches.push(HistoryPatch { commit: self.commit.clone(), path: self.path.clone(), lines: std::mem::take(&mut self.lines) });
        }
        self.path.clear();
        self.lines.clear();
    }
}

/// The first line of the new side of `@@ -a,b +c,d @@`.
fn hunk_start(line: &str) -> Option<u32> {
    let rest = line.strip_prefix("@@ -")?;
    let (_, new) = rest.split_once(" +")?;
    let digits: String = new.chars().take_while(char::is_ascii_digit).collect();
    let after = &new[digits.len()..];
    let closed = after.strip_prefix(',').map_or(after, |tail| tail.trim_start_matches(|c: char| c.is_ascii_digit())).starts_with(" @@");
    if closed { digits.parse().ok() } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: &str = "\u{1}ward-commit ";

    #[test]
    fn added_lines_carry_their_post_image_numbers_per_commit_and_file() {
        let output = format!(
            "{MARK}aaaaaaaa1111\ndiff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,0 +5,2 @@\n+one\n+two\n@@ -9 +20 @@\n+three\n{MARK}bbbbbbbb2222\ndiff --git a/gone b/gone\n+++ /dev/null\n@@ -1 +0,0 @@\n-old\n"
        );
        assert_eq!(commits(&output, MARK), 2);
        let patches = parse(&output, MARK, 8);
        assert_eq!(patches.len(), 1);
        assert_eq!((patches[0].commit.as_str(), patches[0].path.as_str()), ("aaaaaaaa", "x"));
        let numbers: Vec<u32> = patches[0].lines.iter().map(|line| line.number).collect();
        assert_eq!(numbers, [5, 6, 20]);
        assert_eq!(patches[0].lines[2].text, "three");
    }

    #[test]
    fn a_hunk_header_needs_the_closing_marks() {
        assert_eq!(hunk_start("@@ -1,2 +7,3 @@ fn x"), Some(7));
        assert_eq!(hunk_start("@@ -1 +4 @@"), Some(4));
        assert_eq!(hunk_start("@@ -1 +x @@"), None);
        assert_eq!(hunk_start("+@@ -1 +4 @@"), None);
    }
}
