//! Runs a formatter and accepts its result only when the output keeps the meaning of the input.

use ward_analysis_api::domain::format::{
    FormatOptions, FormatResult, FormatSyntax, FormatSyntaxTree, SourceFormatter,
};

const FIRST_LINE: usize = 1;

/// Runs a formatter and accepts its result only when the output keeps the meaning of the input: it
/// parses without syntax errors, keeps every non-whitespace token (comments included) and the
/// parse-tree rule kinds in order, and formats to itself again. Any failure yields
/// [`FormatResult::Refused`], so the caller never writes the file.
pub struct FormatSafety<'a> {
    syntax: &'a dyn FormatSyntax,
}

impl<'a> FormatSafety<'a> {
    /// The checks for one language's parser.
    #[must_use]
    pub const fn new(syntax: &'a dyn FormatSyntax) -> Self {
        Self { syntax }
    }

    /// Formats a source text with `\n` line endings and checks the result: formatted when the
    /// output passes every check, unchanged when the source is already formatted, and refused with
    /// the first differing line otherwise.
    #[must_use]
    pub fn format_safely(
        &self,
        formatter: &dyn SourceFormatter,
        options: &FormatOptions,
        source: &str,
    ) -> FormatResult {
        let input = self.syntax.parse(source);
        if let Some(refused) = syntax_refusal(&input, "input has a syntax error") {
            return refused;
        }
        match formatter.format(source, options) {
            FormatResult::Formatted(output) => self.accept(formatter, options, &input, source, output),
            other => other,
        }
    }

    /// Parses a text with the language's parser, for callers that compare comments or tokens.
    #[must_use]
    pub fn parse(&self, source: &str) -> FormatSyntaxTree {
        self.syntax.parse(source)
    }

    fn accept(
        &self,
        formatter: &dyn SourceFormatter,
        options: &FormatOptions,
        input: &FormatSyntaxTree,
        source: &str,
        output: String,
    ) -> FormatResult {
        if output == source {
            return FormatResult::Unchanged;
        }
        self.verify(formatter, options, input, &output)
            .unwrap_or(FormatResult::Formatted(output))
    }

    /// The refusal of the first check the output fails, if any.
    fn verify(
        &self,
        formatter: &dyn SourceFormatter,
        options: &FormatOptions,
        input: &FormatSyntaxTree,
        output: &str,
    ) -> Option<FormatResult> {
        let parsed = self.syntax.parse(output);
        syntax_refusal(&parsed, "formatted output has a syntax error")
            .or_else(|| token_refusal(input, &parsed))
            .or_else(|| rule_refusal(input, &parsed))
            .or_else(|| unstable(formatter, options, output))
    }
}

fn refused(reason: &str, line: usize) -> FormatResult {
    FormatResult::Refused {
        reason: reason.to_owned(),
        line,
    }
}

fn syntax_refusal(tree: &FormatSyntaxTree, reason: &str) -> Option<FormatResult> {
    tree.error_line.map(|line| refused(reason, line))
}

fn token_refusal(input: &FormatSyntaxTree, parsed: &FormatSyntaxTree) -> Option<FormatResult> {
    let key = |token: &ward_analysis_api::domain::format::FormatToken| {
        (token.token_type.clone(), token.text.replace("\r\n", "\n"))
    };
    mismatch(&input.tokens, &parsed.tokens, |a, b| key(a) == key(b), |t| t.line)
        .map(|line| refused("formatting changed a token", line))
}

fn rule_refusal(input: &FormatSyntaxTree, parsed: &FormatSyntaxTree) -> Option<FormatResult> {
    mismatch(&input.rules, &parsed.rules, |a, b| a.kind == b.kind, |r| r.line)
        .map(|line| refused("formatting changed the syntax tree", line))
}

/// The line in `actual` of the first item that differs from `expected`, if any.
fn mismatch<T>(
    expected: &[T],
    actual: &[T],
    same: impl Fn(&T, &T) -> bool,
    line: impl Fn(&T) -> usize,
) -> Option<usize> {
    let differing = expected.iter().zip(actual).find(|(a, b)| !same(a, b));
    if let Some((_, found)) = differing {
        return Some(line(found));
    }
    if expected.len() == actual.len() {
        return None;
    }
    Some(actual.last().map_or(FIRST_LINE, line))
}

fn unstable(formatter: &dyn SourceFormatter, options: &FormatOptions, output: &str) -> Option<FormatResult> {
    match formatter.format(output, options) {
        FormatResult::Unchanged => None,
        FormatResult::Formatted(again) => Some(refused(
            "formatting is not stable",
            first_different_line(output, &again),
        )),
        FormatResult::Refused { reason, line } => Some(refused(
            &format!("formatted output cannot be formatted again: {reason}"),
            line,
        )),
    }
}

fn first_different_line(first: &str, second: &str) -> usize {
    let before: Vec<&str> = first.split('\n').collect();
    let after: Vec<&str> = second.split('\n').collect();
    let shared = before.len().min(after.len());
    (0..shared)
        .find(|&i| before[i] != after[i])
        .map_or(shared + FIRST_LINE, |i| i + FIRST_LINE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::format::{FormatOption, FormatRule, FormatToken};
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    /// Words are tokens, lines are rules; `!` anywhere is a syntax error on its line.
    struct Words;

    impl FormatSyntax for Words {
        fn parse(&self, source: &str) -> FormatSyntaxTree {
            let mut tree = FormatSyntaxTree::default();
            for (index, line) in source.split('\n').enumerate() {
                if line.contains('!') && tree.error_line.is_none() {
                    tree.error_line = Some(index + 1);
                }
                for word in line.split_whitespace() {
                    tree.tokens.push(FormatToken { token_type: "W".to_owned(), text: word.to_owned(), line: index + 1 });
                }
                tree.rules.push(FormatRule { kind: "line".to_owned(), line: index + 1 });
            }
            tree
        }
    }

    /// Answers each call with the next result.
    struct Script(std::cell::RefCell<Vec<FormatResult>>);

    impl SourceFormatter for Script {
        fn language(&self) -> AnalysisLanguage {
            AnalysisLanguage::Python
        }
        fn options(&self) -> Vec<FormatOption> {
            Vec::new()
        }
        fn format(&self, _: &str, _: &FormatOptions) -> FormatResult {
            self.0.borrow_mut().remove(0)
        }
    }

    fn run(source: &str, results: Vec<FormatResult>) -> FormatResult {
        let script = Script(std::cell::RefCell::new(results));
        FormatSafety::new(&Words).format_safely(&script, &FormatOptions::default(), source)
    }

    fn refused(reason: &str, line: usize) -> FormatResult {
        FormatResult::Refused { reason: reason.to_owned(), line }
    }

    #[test]
    fn a_formatted_output_that_keeps_tokens_and_formats_to_itself_is_accepted() {
        let result = run("a  b\nc", vec![FormatResult::Formatted("a b\nc".into()), FormatResult::Unchanged]);
        assert_eq!(result, FormatResult::Formatted("a b\nc".into()));
    }

    #[test]
    fn an_output_equal_to_the_source_is_unchanged() {
        assert_eq!(run("a b", vec![FormatResult::Formatted("a b".into())]), FormatResult::Unchanged);
        assert_eq!(run("a b", vec![FormatResult::Unchanged]), FormatResult::Unchanged);
    }

    #[test]
    fn a_source_with_a_syntax_error_is_refused_before_formatting() {
        assert_eq!(run("a\nb !", Vec::new()), refused("input has a syntax error", 2));
    }

    #[test]
    fn the_formatters_own_refusal_passes_through() {
        assert_eq!(run("a", vec![refused("no", 7)]), refused("no", 7));
    }

    #[test]
    fn an_output_with_a_syntax_error_is_refused() {
        let result = run("a", vec![FormatResult::Formatted("a\n!".into())]);
        assert_eq!(result, refused("formatted output has a syntax error", 2));
    }

    #[test]
    fn a_changed_or_missing_token_is_refused_at_its_line() {
        assert_eq!(run("a b", vec![FormatResult::Formatted("a c".into())]), refused("formatting changed a token", 1));
        assert_eq!(run("a b c", vec![FormatResult::Formatted("a b".into())]), refused("formatting changed a token", 1));
        assert_eq!(run("a b", vec![FormatResult::Formatted("a\nb\nc".into())]), refused("formatting changed a token", 3));
    }

    #[test]
    fn a_token_that_differs_only_by_line_ending_is_the_same_token() {
        let result = run("a\nb", vec![FormatResult::Formatted("a\nb \n".into()), FormatResult::Unchanged]);
        assert_eq!(result, refused("formatting changed the syntax tree", 3));
    }

    #[test]
    fn a_changed_tree_is_refused() {
        let result = run("a b", vec![FormatResult::Formatted("a\nb".into())]);
        assert_eq!(result, refused("formatting changed the syntax tree", 2));
    }

    #[test]
    fn an_output_that_formats_differently_again_is_not_stable() {
        let again = FormatResult::Formatted("a  b".into());
        assert_eq!(run("a b", vec![FormatResult::Formatted("a   b".into()), again]), refused("formatting is not stable", 1));
    }

    #[test]
    fn an_output_the_formatter_then_refuses_is_reported_with_its_reason() {
        let result = run("a b", vec![FormatResult::Formatted("a  b".into()), refused("odd", 4)]);
        assert_eq!(result, refused("formatted output cannot be formatted again: odd", 4));
    }

    #[test]
    fn parse_exposes_the_languages_parser() {
        assert_eq!(FormatSafety::new(&Words).parse("a b").tokens.len(), 2);
    }

    #[test]
    fn the_first_different_line_counts_a_longer_text_as_different_after_the_shared_lines() {
        assert_eq!(first_different_line("a\nb", "a\nb\nc"), 3);
        assert_eq!(first_different_line("a\nb", "a\nx"), 2);
    }
}
