//! The line of a manifest that names a package, found in its text and not by its grammar.

/// The 1-based first line with the quoted name (a JSON manifest), else with the name as a whole
/// word (a Python manifest), else with the last part of a Maven `group:artifact` or Swift
/// `host/owner/repository` name.
pub fn line_of(text: &str, name: &str) -> Option<u32> {
    let quoted = format!("\"{name}\"");
    let short = &name[name.rfind([':', '/']).map_or(0, |at| at + 1)..];
    let at = text
        .lines()
        .position(|line| line.contains(&quoted))
        .or_else(|| word_line(text, name))
        .or_else(|| word_line(text, short))?;
    u32::try_from(at + 1).ok()
}

fn word_line(text: &str, name: &str) -> Option<usize> {
    let word = normalize(name);
    text.lines().position(|line| has_word(&normalize(line), &word))
}

fn has_word(line: &str, word: &str) -> bool {
    let inside = |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-');
    let bytes = line.as_bytes();
    line.match_indices(word).any(|(at, _)| !inside(at.checked_sub(1).and_then(|before| bytes.get(before))) && !inside(bytes.get(at + word.len())))
}

/// Case and separators as PEP 503 reads them, without the `.git` that ends a repository URL.
fn normalize(text: &str) -> String {
    text.to_lowercase().replace(".git\"", "\"").trim_end_matches(".git").replace(['_', '.'], "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_name_wins_over_a_longer_name_that_holds_it() {
        let manifest = "{\n  \"dependencies\": {\n    \"left-pad-extra\": \"1\",\n    \"left-pad\": \"1.3.0\"\n  }\n}";
        assert_eq!(line_of(manifest, "left-pad"), Some(4));
        assert_eq!(line_of(manifest, "left"), None);
    }

    #[test]
    fn a_python_name_is_found_whatever_its_case_and_separators() {
        assert_eq!(line_of("requests==2.0\nDjango_Invented.Pkg>=1.0\n", "django-invented-pkg"), Some(2));
    }

    #[test]
    fn a_maven_artifact_and_a_swift_repository_are_found_by_their_last_part() {
        assert_eq!(line_of("<dependency>\n<groupId>org.acme</groupId>\n<artifactId>lib</artifactId>", "org.acme:lib"), Some(3));
        assert_eq!(line_of("implementation(\"org.acme:lib:1.0\")", "org.acme:lib"), Some(1));
        assert_eq!(line_of("x\n.package(url: \"https://github.com/Apple/swift-log.git\", from: \"1.0.0\")", "github.com/apple/swift-log"), Some(2));
    }
}
