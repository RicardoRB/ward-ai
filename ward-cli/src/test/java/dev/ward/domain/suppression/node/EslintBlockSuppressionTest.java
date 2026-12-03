package dev.ward.domain.suppression.node;

import static dev.ward.domain.suppression.node.EslintReads.ts;
import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.tuple;

import dev.ward.domain.suppression.Suppression;
import java.util.List;
import org.junit.jupiter.api.Test;

class EslintBlockSuppressionTest {
  private static final int ENABLE_LINE = 3;
  private static final int LAST_LINE = 5;

  @Test
  void aDisableBlockEndsAtTheMatchingEnableForTheNamedRule() {
    final List<Suppression> found =
        ts(
            "/* eslint-disable eqeqeq, no-eval -- generated code */",
            "a == b;",
            "/* eslint-enable eqeqeq */",
            "c == d;",
            "eval(e);"
        );
    assertThat(found)
        .extracting(Suppression::ruleId, Suppression::fromLine, Suppression::toLine)
        .containsExactlyInAnyOrder(
            tuple("ward:typescript/eqeqeq", 1, ENABLE_LINE),
            tuple("ward:typescript/no-eval", 1, LAST_LINE)
        );
    assertThat(found).extracting(Suppression::reason).containsOnly("generated code");
  }

  @Test
  void anEnableWithoutRulesClosesEveryOpenBlock() {
    final List<Suppression> found =
        ts("/* eslint-disable eqeqeq */", "a == b;", "/* eslint-enable */", "c == d;");
    assertThat(found).hasSize(1);
    assertThat(found.get(0).toLine()).isEqualTo(ENABLE_LINE);
  }

  @Test
  void anEnableOfARuleThatIsNotOpenChangesNothing() {
    assertThat(ts("/* eslint-enable eqeqeq */", "a == b;")).isEmpty();
  }

  @Test
  void aSecondDisableOfAnOpenRuleKeepsTheFirst() {
    final List<Suppression> found =
        ts("/* eslint-disable eqeqeq */", "/* eslint-disable eqeqeq */", "a == b;");
    assertThat(found).hasSize(1);
    assertThat(found.get(0).fromLine()).isEqualTo(1);
  }
}
