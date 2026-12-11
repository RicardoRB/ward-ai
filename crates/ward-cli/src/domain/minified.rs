//! Tells a minified JavaScript or TypeScript file from source code: a bundle or a vendored library
//! that nobody in the project writes by hand, and that the `ward` gate leaves out (#1197).
//!
//! A file is minified when its name ends in `.min.js`, `.min.mjs` or `.min.cjs`, or when its text
//! is mostly long lines of code: the lines of at least [`LONG_LINE`] characters hold at least half
//! of the file, and those lines have at least [`CODE_WORDS_PER_THOUSAND`] code words (`function`,
//! `return`, `=>`, `var`, `let`, `const`, `this.`) per thousand characters. A hand-written file with
//! one long string or data line has the long bytes but almost no code words in them, so it stays.
//! Two more signals mark a script as build output (#1199): its last line is a source map comment
//! (`//# sourceMappingURL=...`), which only a build tool writes, or its lines average at least
//! [`AVERAGE_LINE`] characters with the same density of code words, which catches a bundle wrapped
//! at a few hundred characters. A file of at least [`AVERAGE_MIN_BYTES`] bytes is needed for the
//! average, so a short file with one long line is never judged by it.
//! Measured on the corpora: every built bundle has at least 5.8 code words per thousand characters
//! in its long lines, while a long string or data table has none.

/// The names of minified scripts, whatever their content.
const MINIFIED_SUFFIXES: [&str; 3] = [".min.js", ".min.mjs", ".min.cjs"];

/// The length from which a line is longer than source code is written.
pub const LONG_LINE: usize = 1_000;

/// The code words per thousand characters of the long lines from which they are minified code.
pub const CODE_WORDS_PER_THOUSAND: usize = 3;

/// The average line length, in characters, from which a script of code is a bundle.
pub const AVERAGE_LINE: usize = 200;

/// The size below which the average line length says nothing.
pub const AVERAGE_MIN_BYTES: usize = 2_000;

const CODE_WORDS: [&str; 7] = ["function", "return", "=>", "var ", "let ", "const ", "this."];

/// The reason a skipped file gets in the reports.
pub const MINIFIED: &str = "minified";

/// The reason a file under a vendored folder gets in the reports (#973).
pub const VENDORED: &str = "vendored";

/// The folders that hold code copied from elsewhere, which nobody in the project maintains.
const VENDORED_FOLDERS: [&str; 2] = ["vendor", "third_party"];

/// Whether a folder of the path (not the file name) is a vendored one.
#[must_use]
pub fn vendored_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    parts.split_last().is_some_and(|(_, folders)| folders.iter().any(|folder| VENDORED_FOLDERS.contains(folder)))
}

/// Whether the file name alone marks a minified script.
#[must_use]
pub fn minified_name(name: &str) -> bool {
    MINIFIED_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

/// Whether the text is minified: a trailing source map comment, a high average line length, or
/// mostly long lines of code.
#[must_use]
pub fn minified_text(text: &str) -> bool {
    source_map_comment(text) || long_average_line(text) || long_code_lines(text)
}

const SOURCE_MAP_COMMENTS: [&str; 3] = ["//# sourceMappingURL=", "//@ sourceMappingURL=", "/*# sourceMappingURL="];

/// Whether the last non-blank line is a source map comment.
fn source_map_comment(text: &str) -> bool {
    let last = text.lines().rev().map(str::trim).find(|line| !line.is_empty());
    last.is_some_and(|line| SOURCE_MAP_COMMENTS.iter().any(|comment| line.starts_with(comment)))
}

fn code_words(text: &str) -> usize {
    CODE_WORDS.iter().map(|word| text.matches(word).count()).sum()
}

/// Whether the lines of a file of some size average [`AVERAGE_LINE`] characters or more and are
/// code: one long string among short lines raises the average but adds no code words.
fn long_average_line(text: &str) -> bool {
    let lines = text.lines().count();
    text.len() >= AVERAGE_MIN_BYTES && lines > 0 && text.len() >= AVERAGE_LINE * lines && code_words(text) * 1_000 >= CODE_WORDS_PER_THOUSAND * text.len()
}

/// Whether the text is mostly long lines of code.
fn long_code_lines(text: &str) -> bool {
    let long: Vec<&str> = text.lines().filter(|line| line.len() >= LONG_LINE).collect();
    let long_bytes: usize = long.iter().map(|line| line.len()).sum();
    if long_bytes == 0 || long_bytes * 2 < text.len() {
        return false;
    }
    let words: usize = long.iter().map(|line| code_words(line)).sum();
    words * 1_000 >= CODE_WORDS_PER_THOUSAND * long_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(statements: usize) -> String {
        (0..statements).map(|i| format!("var a{i}=function(e,t){{return e+t}};")).collect()
    }

    #[test]
    fn a_min_name_marks_a_minified_script() {
        assert!(minified_name("vendor.min.js") && minified_name("a.min.mjs") && minified_name("a.min.cjs"));
        assert!(!minified_name("admin.js") && !minified_name("min.js") && !minified_name("a.min.ts"));
    }

    #[test]
    fn a_vendored_folder_marks_every_file_below_it() {
        assert!(vendored_path("vendor/x.go") && vendored_path("a/third_party/b/c.py") && vendored_path("a\\vendor\\x.js"));
        assert!(!vendored_path("src/vendor.js") && !vendored_path("vendor") && !vendored_path("vendors/x.js") && !vendored_path("src/a.js"));
    }

    #[test]
    fn a_file_of_long_code_lines_is_minified_without_the_name() {
        assert!(minified_text(&bundle(200)));
        assert!(minified_text(&format!("/*! license */\n{}\n//# sourceMappingURL=a.js.map\n", bundle(400))));
    }

    #[test]
    fn a_trailing_source_map_comment_marks_build_output_even_in_short_lines() {
        let code = "function add(a, b) {\n  return a + b;\n}\n";
        for comment in ["//# sourceMappingURL=app.js.map", "//@ sourceMappingURL=app.js.map", "/*# sourceMappingURL=app.css.map */", "//# sourceMappingURL=data:application/json;base64,e30="] {
            assert!(minified_text(&format!("{code}{comment}\n\n")), "{comment}");
        }
        assert!(!minified_text(&format!("// see //# sourceMappingURL=a.map\n{code}")));
        assert!(!minified_text(&format!("{code}//# sourceMappingURL=a.map\n{code}")), "only the last line counts");
        assert!(!minified_text(&format!("const NOTE = \"//# sourceMappingURL=a.map\";\n{code}")));
    }

    #[test]
    fn lines_that_average_two_hundred_characters_of_code_are_a_bundle_without_one_long_line() {
        let wrapped: String = (0..60).map(|row| format!("{}\n", (0..6).map(|i| format!("var a{row}_{i}=function(e,t){{return e+t}};")).collect::<String>())).collect();
        assert!(wrapped.lines().all(|line| line.len() < LONG_LINE) && wrapped.len() > AVERAGE_MIN_BYTES);
        assert!(minified_text(&wrapped));
    }

    #[test]
    fn a_long_string_among_short_lines_or_a_short_file_is_not_judged_by_the_average() {
        let code = "export function add(a, b) {\n  return a + b;\n}\n";
        let string = format!("{}export const LOGO = \"{}\";\n", code.repeat(3), "QUJD".repeat(800));
        assert!(!minified_text(&string));
        let table = format!("{}export const TABLE = [{}];\n", code, (0..900).map(|i| i.to_string()).collect::<Vec<_>>().join(", "));
        assert!(!minified_text(&table));
        let short = "var a=function(e,t){return e+t};".repeat(5);
        assert!(short.len() < AVERAGE_MIN_BYTES && !minified_text(&short));
    }

    #[test]
    fn source_with_one_long_string_or_data_line_is_not_minified() {
        let string = format!("export const LOGO = \"data:image/png;base64,{}\";\n", "QUJD".repeat(5_000));
        assert!(!minified_text(&string));
        let table = format!("export const TABLE = [{}];\n", (0..3_000).map(|i| i.to_string()).collect::<Vec<_>>().join(", "));
        assert!(!minified_text(&table));
        let code = "export function add(a, b) {\n  return a + b;\n}\n".repeat(20);
        assert!(!minified_text(&format!("{code}const SHORT = \"{}\";\n", "x".repeat(LONG_LINE))));
        assert!(!minified_text(""));
    }
}
