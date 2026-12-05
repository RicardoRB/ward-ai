package dev.ward.application.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.AnalysisSeverity;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.suppression.Suppression;
import dev.ward.domain.suppression.SuppressionReader;
import java.util.List;
import org.junit.jupiter.api.Test;

class RuleSuppressionsTest {
  private static final String RULE = "ward:typescript/eqeqeq";
  private static final String FILE = "src/a.ts";
  private static final int COVERED_LINE = 3;
  private static final int UNCOVERED_LINE = 4;
  private static final SourceUnit UNIT = new SourceUnit(FILE, AnalysisLanguage.TYPESCRIPT, "x");

  private static AnalysisFinding finding(final String file, final int line) {
    return new AnalysisFinding(
        RULE,
        AnalysisSeverity.ERROR,
        "m",
        file,
        line,
        1,
        null,
        List.of(),
        null,
        List.of()
    );
  }

  private static SuppressionReader reader(final boolean reads, final Suppression... found) {
    return new SuppressionReader() {
      @Override
      public boolean reads(final String file) {
        return reads;
      }

      @Override
      public List<Suppression> read(final String file, final String text) {
        return List.of(found);
      }
    };
  }

  private static RuleRunResult run(final AnalysisFinding... findings) {
    return new RuleRunResult(List.of(findings), List.of(), List.of());
  }

  @Test
  void aFindingOnACoveredLineMovesToTheSuppressedList() {
    final Suppression covering = new Suppression("fake-disable", 1, 3, 3, RULE, "why");
    final RuleSuppressions.Split split =
        new RuleSuppressions(List.of(reader(true, covering)))
            .split(
                "ward",
                run(finding(FILE, COVERED_LINE), finding(FILE, UNCOVERED_LINE)),
                List.of(UNIT)
            );

    assertThat(split.run().findings())
        .extracting(AnalysisFinding::line)
        .containsExactly(UNCOVERED_LINE);
    assertThat(split.suppressed()).singleElement().satisfies(
        suppressed -> {
          assertThat(suppressed.finding().line()).isEqualTo(COVERED_LINE);
          assertThat(suppressed.suppressedBy()).isEqualTo("fake-disable at src/a.ts:1");
          assertThat(suppressed.reason()).isEqualTo("why");
        }
    );
  }

  @Test
  void aReaderThatDoesNotReadTheFileSuppressesNothing() {
    final Suppression covering = new Suppression("fake-disable", 1, 3, 3, RULE, "");
    final RuleSuppressions.Split split =
        new RuleSuppressions(List.of(reader(false, covering)))
            .split("ward", run(finding(FILE, 3)), List.of(UNIT));

    assertThat(split.run().findings()).hasSize(1);
    assertThat(split.suppressed()).isEmpty();
  }

  @Test
  void aFindingInAFileWithoutASourceUnitIsKept() {
    final Suppression covering = new Suppression("fake-disable", 1, 3, 3, RULE, "");
    final RuleSuppressions.Split split =
        new RuleSuppressions(List.of(reader(true, covering)))
            .split("ward", run(finding("src/other.ts", 3)), List.of(UNIT));

    assertThat(split.run().findings()).hasSize(1);
    assertThat(split.suppressed()).isEmpty();
  }

  @Test
  void withoutReadersNothingIsSuppressedAndTheErrorsOfTheRunSurvive() {
    final RuleRunResult original = run(finding(FILE, 3));
    final RuleSuppressions.Split split =
        new RuleSuppressions(List.of()).split("ward", original, List.of(UNIT));

    assertThat(split.run()).isEqualTo(original);
    assertThat(split.suppressed()).isEmpty();
  }
}
