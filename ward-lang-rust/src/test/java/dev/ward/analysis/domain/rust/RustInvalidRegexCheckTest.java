package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class RustInvalidRegexCheckTest {
  private static List<RuleMatch> found(final String source) {
    return new RustInvalidRegexCheck("m").matches(RustScopeFixtures.tree(source));
  }

  private static List<String> positions(final String source) {
    return found(source).stream()
        .map(match -> match.span().startLine() + ":" + match.span().startColumn())
        .toList();
  }

  @ParameterizedTest
  @CsvSource(
      delimiter = '|',
      value = {
          "fn f() { Regex::new(\"(a\"); }|1:21",
          "fn f() { regex::Regex::new(r\"[a-\"); }|1:28",
          "fn f() { regex::bytes::Regex::new(r#\"*a\"#); }|1:35",
          "fn f() { RegexBuilder::new(\"a{3,2}\"); }|1:28",
          "fn f() { RegexSetBuilder::new([\"ok\", \")\"]); }|1:38",
          "fn f() { Regex::new(\"a\\\\\\\\q(\"); }|1:21",
          "fn f() { Regex::new(\"\\u{28}\\x28\"); }|1:21"
      }
  )
  void anInvalidLiteralIsReportedAtTheLiteral(final String source, final String position) {
    assertThat(positions(source)).containsExactly(position);
  }

  @Test
  void everyInvalidPatternOfASetIsReported() {
    assertThat(found("fn f() { RegexSet::new(&[\"(\", \"ok\", \")\"]); }")).hasSize(2);
  }

  @Test
  void aValidLiteralAnArgumentAndAnythingElseInTheCallAreNotReported() {
    final String source = "fn f(p: &str) {\n"
        + "  Regex::new(\"(a)\");\n  Regex::new(p);\n  Regex::new(&format!(\"({}\", p));\n"
        + "  Regex::new(\"(\".to_string());\n  Other::new(\"(\");\n  Regex::new(\"\\u{110000}\");\n"
        + "}\n";

    assertThat(found(source)).isEmpty();
  }

  @Test
  void lookAroundIsLeftAloneWhereTheFileNamesACrateThatSupportsIt() {
    final String source = "use fancy_regex::Regex;\nfn f() { Regex::new(\"a(?=b)\"); Regex::new(\"(\"); }";

    assertThat(positions(source)).containsExactly("2:43");
  }
}
