package dev.ward.domain.suppression.node;

import static dev.ward.domain.suppression.node.EslintReads.js;
import static dev.ward.domain.suppression.node.EslintReads.ts;
import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.domain.suppression.Suppression;
import java.util.List;
import org.junit.jupiter.api.Test;

class EslintSuppressionReaderTest {
  private static final String EQEQEQ = "ward:typescript/eqeqeq";
  private static final int THIRD_LINE = 3;

  @Test
  void readsOnlyJavaScriptAndTypeScriptFiles() {
    final EslintSuppressionReader reader = new EslintSuppressionReader();
    assertThat(reader.reads("a.ts")).isTrue();
    assertThat(reader.reads("dir/a.jsx")).isTrue();
    assertThat(reader.reads("a.mjs")).isTrue();
    assertThat(reader.reads("a.py")).isFalse();
    assertThat(reader.reads("Makefile")).isFalse();
    assertThat(reader.read("a.py", "// eslint-disable-next-line eqeqeq")).isEmpty();
  }

  @Test
  void nextLineSuppressesTheFollowingLineWithTheReason() {
    final List<Suppression> found =
        ts("// eslint-disable-next-line eqeqeq -- legacy API compares loosely", "a == b;");
    assertThat(found).containsExactly(
        new Suppression("eslint-disable-next-line", 1, 2, 2, EQEQEQ, "legacy API compares loosely")
    );
  }

  @Test
  void aSuppressionCoversOnlyItsRuleAndItsLines() {
    final Suppression found = ts("// eslint-disable-next-line eqeqeq", "a == b;").get(0);
    assertThat(found.covers(EQEQEQ, 2)).isTrue();
    assertThat(found.covers(EQEQEQ, 1)).isFalse();
    assertThat(found.covers(EQEQEQ, THIRD_LINE)).isFalse();
    assertThat(found.covers(EQEQEQ, null)).isFalse();
    assertThat(found.covers("ward:typescript/no-eval", 2)).isFalse();
    assertThat(found.covers("ward:javascript/eqeqeq", 2)).isFalse();
    assertThat(found.origin("src/app.ts")).isEqualTo("eslint-disable-next-line at src/app.ts:1");
  }

  @Test
  void aListOfRulesSuppressesEachOfThemAndNothingElse() {
    final List<Suppression> found = ts("// eslint-disable-next-line eqeqeq, no-eval", "eval(a);");
    assertThat(found)
        .extracting(Suppression::ruleId)
        .containsExactly(EQEQEQ, "ward:typescript/no-eval");
    assertThat(found).extracting(Suppression::reason).containsOnly("");
  }

  @Test
  void lineSuppressesTheSameLineInJavaScriptFilesWithJavaScriptRules() {
    assertThat(js("x == y; // eslint-disable-line eqeqeq -- tested in prod")).containsExactly(
        new Suppression("eslint-disable-line", 1, 1, 1, "ward:javascript/eqeqeq", "tested in prod")
    );
  }

  @Test
  void blockCommentsAreReadLikeLineComments() {
    final List<Suppression> found =
        ts(
            "/* eslint-disable-next-line no-eval */",
            "eval(a);",
            "eval(b); /* eslint-disable-line no-eval */"
        );
    assertThat(found).extracting(Suppression::fromLine).containsExactly(2, THIRD_LINE);
  }

  @Test
  void typescriptAndAngularPluginRulesMapToTypeScriptRules() {
    final List<Suppression> found =
        ts(
            "// eslint-disable-next-line @typescript-eslint/no-explicit-any,"
                + " @angular-eslint/no-empty-lifecycle-method",
            "x;"
        );
    assertThat(found)
        .extracting(Suppression::ruleId)
        .containsExactly(
            "ward:typescript/no-explicit-any",
            "ward:typescript/no-empty-lifecycle-method"
        );
  }
}
