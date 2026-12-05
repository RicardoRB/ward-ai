//! Edits the `[select]` table of `ward-rules.toml` as text, so comments, order and layout of the
//! rest of the file stay as the user wrote them.

/// A file with an empty `[select]` table, for a project that has none.
const NEW_FILE: &str = "version = 1\n\n[select]\n";
const HEADER: &str = "[select]";
const INCLUDE: &str = "include";
const EXCLUDE: &str = "exclude";
const ELEMENT_INDENT: &str = "    ";

/// `text` with `ids` added to `include` and removed from `exclude`.
///
/// # Errors
/// Fails when an array of the table is not closed or a key is not an array.
pub fn enable(text: Option<&str>, ids: &[String]) -> Result<String, String> {
    change(text, ids, INCLUDE, EXCLUDE)
}

/// `text` with `ids` added to `exclude` and removed from `include`.
///
/// # Errors
/// As [`enable`].
pub fn disable(text: Option<&str>, ids: &[String]) -> Result<String, String> {
    change(text, ids, EXCLUDE, INCLUDE)
}

fn change(text: Option<&str>, ids: &[String], target: &str, source: &str) -> Result<String, String> {
    let start = match text {
        Some(text) if !text.trim().is_empty() => text,
        _ => NEW_FILE,
    };
    let mut lines: Vec<String> = start.split('\n').map(str::to_owned).collect();
    ensure_table(&mut lines);
    for id in ids {
        let name = id.split_once(':').map_or(id.as_str(), |(_, rest)| rest);
        let token = format!("\"{}\"", name.replace('/', "."));
        remove(&mut lines, source, &token)?;
        add(&mut lines, target, &token)?;
    }
    Ok(lines.join("\n"))
}

fn ensure_table(lines: &mut Vec<String>) {
    if header(lines).is_some() {
        return;
    }
    if lines.last().is_some_and(|line| !line.trim().is_empty()) {
        lines.push(String::new());
    }
    lines.push(HEADER.to_owned());
    lines.push(String::new());
}

fn header(lines: &[String]) -> Option<usize> {
    lines.iter().position(|line| line.trim() == HEADER)
}

/// The line of `key = [` inside the table, or none; a key that is not an array is an error.
fn key_line(lines: &[String], key: &str) -> Result<Option<usize>, String> {
    let from = header(lines).map_or(0, |at| at + 1);
    for (index, line) in lines.iter().enumerate().skip(from) {
        if line.trim().starts_with('[') {
            return Ok(None);
        }
        if assigns(line, key) {
            if !code_of(line).contains('[') {
                return Err(format!("[select] {key} must be an array of strings"));
            }
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn assigns(line: &str, key: &str) -> bool {
    line.trim_start().strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('='))
}

fn array_end(lines: &[String], start: usize) -> Result<usize, String> {
    let mut depth = 0;
    for (index, line) in lines.iter().enumerate().skip(start) {
        depth += depth_change(line);
        if depth <= 0 {
            return Ok(index);
        }
    }
    Err("[select] array is not closed".to_owned())
}

fn remove(lines: &mut Vec<String>, key: &str, token: &str) -> Result<(), String> {
    let Some(start) = key_line(lines, key)? else {
        return Ok(());
    };
    // Walk backwards so a deleted line does not shift the lines still to visit.
    for index in (start..=array_end(lines, start)?).rev() {
        remove_token(lines, index, token);
    }
    Ok(())
}

fn remove_token(lines: &mut Vec<String>, index: usize, token: &str) {
    let line = lines[index].clone();
    let comment = comment_start(&line);
    let code = &line[..comment];
    let Some(at) = code.find(token) else {
        return;
    };
    let mut end = at + token.len();
    end += code[end..].len() - code[end..].trim_start().len();
    let had_comma = code[end..].starts_with(',');
    if had_comma {
        end += 1;
        end += code[end..].len() - code[end..].trim_start().len();
    }
    let mut before = code[..at].to_owned();
    if !had_comma && before.trim_end().ends_with(',') {
        // The removed element was the last one, so the comma before it goes too.
        let stripped = before.trim_end();
        before = stripped[..stripped.len() - 1].to_owned();
    }
    let updated = format!("{before}{}{}", &code[end..], &line[comment..]);
    if updated.trim().is_empty() {
        lines.remove(index);
    } else {
        lines[index] = updated;
    }
}

fn add(lines: &mut Vec<String>, key: &str, token: &str) -> Result<(), String> {
    let Some(start) = key_line(lines, key)? else {
        let at = header(lines).map_or(0, |at| at + 1);
        lines.insert(at, format!("{key} = [{token}]"));
        return Ok(());
    };
    let end = array_end(lines, start)?;
    if (start..=end).any(|index| code_of(&lines[index]).contains(token)) {
        return Ok(());
    }
    if start == end {
        insert_inline(lines, start, token);
    } else {
        ensure_trailing_comma(lines, start, end);
        lines.insert(end, format!("{ELEMENT_INDENT}{token},"));
    }
    Ok(())
}

fn insert_inline(lines: &mut [String], index: usize, token: &str) {
    let line = lines[index].clone();
    let comment = comment_start(&line);
    let close = line[..(comment + 1).min(line.len())].rfind(']').unwrap_or(0);
    let open = line.find('[').unwrap_or(0);
    let inner = line[open + 1..close].trim();
    let separator = if inner.is_empty() {
        ""
    } else if inner.ends_with(',') {
        " "
    } else {
        ", "
    };
    lines[index] = format!("{}{separator}{token}{}", &line[..close], &line[close..]);
}

fn ensure_trailing_comma(lines: &mut [String], start: usize, end: usize) {
    let Some(last) = (start..end).rev().find(|index| !code_of(&lines[*index]).trim().is_empty()) else {
        return;
    };
    let line = lines[last].clone();
    let code = code_of(&line).trim_end();
    if !code.ends_with(',') && !code.ends_with('[') {
        lines[last] = format!("{code},{}", &line[code.len()..]);
    }
}

/// Where the comment of a TOML line starts: the first `#` outside a string.
fn comment_start(line: &str) -> usize {
    let (mut quoted, mut escaped) = (false, false);
    for (index, c) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if quoted && c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if !quoted && c == '#' {
            return index;
        }
    }
    line.len()
}

fn code_of(line: &str) -> &str {
    &line[..comment_start(line)]
}

/// How many arrays the code of a line opens, minus how many it closes.
fn depth_change(line: &str) -> i32 {
    let (mut change, mut quoted, mut escaped) = (0, false, false);
    for c in code_of(line).chars() {
        if escaped {
            escaped = false;
        } else if quoted && c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            change += match c {
                '[' => 1,
                ']' => -1,
                _ => 0,
            };
        }
    }
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_missing_file_gets_a_select_table() {
        assert_eq!(enable(None, &ids(&["ward:python/bare-except"])).unwrap(), "version = 1\n\n[select]\ninclude = [\"python.bare-except\"]\n");
        assert_eq!(disable(Some("  \n"), &ids(&["ward:java/a"])).unwrap(), "version = 1\n\n[select]\nexclude = [\"java.a\"]\n");
    }

    #[test]
    fn a_file_without_the_table_gets_one_at_the_end() {
        let edited = enable(Some("version = 1"), &ids(&["ward:java/a"])).unwrap();
        assert_eq!(edited, "version = 1\n\n[select]\ninclude = [\"java.a\"]\n");
    }

    #[test]
    fn enabling_moves_the_id_out_of_exclude_and_keeps_comments() {
        let text = "[select]\nexclude = [\"java.a\", \"java.b\"] # off\ninclude = [\"java.c\"]\n";
        let edited = enable(Some(text), &ids(&["ward:java/a"])).unwrap();
        assert_eq!(edited, "[select]\nexclude = [\"java.b\"] # off\ninclude = [\"java.c\", \"java.a\"]\n");
    }

    #[test]
    fn a_multi_line_array_gets_a_new_element_line_and_an_emptied_one_loses_its_lines() {
        let text = "[select]\ninclude = [\n    \"java.a\", # keep\n    \"java.b\"\n]\n";
        let edited = enable(Some(text), &ids(&["ward:java/c"])).unwrap();
        assert_eq!(edited, "[select]\ninclude = [\n    \"java.a\", # keep\n    \"java.b\",\n    \"java.c\",\n]\n");
        let removed = disable(Some(&edited), &ids(&["ward:java/a", "ward:java/b", "ward:java/c"])).unwrap();
        assert!(!removed.contains("include = [\n    \"java"), "{removed}");
        assert!(removed.contains("exclude = [\"java.a\", \"java.b\", \"java.c\"]"), "{removed}");
    }

    #[test]
    fn an_id_already_listed_is_not_added_twice() {
        let text = "[select]\ninclude = [\"java.a\"]\n";
        assert_eq!(enable(Some(text), &ids(&["ward:java/a"])).unwrap(), text);
    }

    #[test]
    fn a_key_that_is_not_an_array_or_an_array_never_closed_is_an_error() {
        let scalar = enable(Some("[select]\ninclude = \"java.a\"\n"), &ids(&["ward:java/b"]));
        assert_eq!(scalar, Err("[select] include must be an array of strings".to_owned()));
        let open = enable(Some("[select]\ninclude = [\n  \"java.a\"\n"), &ids(&["ward:java/b"]));
        assert_eq!(open, Err("[select] array is not closed".to_owned()));
    }

    #[test]
    fn a_hash_inside_a_string_is_not_a_comment() {
        let text = "[select]\ninclude = [\"java.a#1\"] # note\n";
        let edited = enable(Some(text), &ids(&["ward:java/b"])).unwrap();
        assert_eq!(edited, "[select]\ninclude = [\"java.a#1\", \"java.b\"] # note\n");
    }
}
