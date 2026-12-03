package dev.ward.application.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.GateStatus;
import dev.ward.domain.gate.SuppressedFinding;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The {@code ward} gate honors ESLint comments of the project, for the rules they name. */
class NodeSuppressedFindingsGateTest {
  private static final String EQEQEQ = "ward:typescript/eqeqeq";
  private static final String APP = "src/app.ts";
  private static final int LINE_AFTER_ENABLE = 4;

  @TempDir Path root;

  private GateResult run(final boolean honor, final String... lines) throws IOException {
    Files.createDirectories(root.resolve("src"));
    Files.writeString(root.resolve(APP), String.join("\n", lines) + "\n");
    return SuppressionGates.gate(List.of(EQEQEQ), honor).execute(SuppressionGates.project(root));
  }

  @Test
  void aSuppressedFindingDoesNotFailTheGateAndIsListedWithItsReason() throws IOException {
    final GateResult result =
        run(
            true,
            "// eslint-disable-next-line eqeqeq -- legacy API compares loosely",
            "export const same = (a: unknown, b: unknown) => a == b;"
        );

    assertThat(result.status()).isEqualTo(GateStatus.PASSED);
    assertThat(result.findings().items()).isEmpty();
    assertThat(result.summary()).contains("0 finding(s)", "1 suppressed by the project");
    assertThat(result.findings().suppressed()).singleElement().satisfies(this::isTheEqualityOne);
  }

  private void isTheEqualityOne(final SuppressedFinding suppressed) {
    assertThat(suppressed.finding().ruleId()).isEqualTo(EQEQEQ);
    assertThat(suppressed.finding().file()).isEqualTo(APP);
    assertThat(suppressed.finding().line()).isEqualTo(2);
    assertThat(suppressed.suppressedBy()).isEqualTo("eslint-disable-next-line at src/app.ts:1");
    assertThat(suppressed.reason()).isEqualTo("legacy API compares loosely");
  }

  @Test
  void theSwitchOffReportsTheSameFindingAsAnyOther() throws IOException {
    final GateResult result =
        run(
            false,
            "// eslint-disable-next-line eqeqeq -- legacy API compares loosely",
            "export const same = (a: unknown, b: unknown) => a == b;"
        );

    assertThat(result.status()).isEqualTo(GateStatus.FAILED);
    assertThat(result.findings().items()).extracting("ruleId").containsExactly(EQEQEQ);
    assertThat(result.findings().suppressed()).isEmpty();
  }

  @Test
  void aSuppressionThatNamesAnotherRuleSuppressesNothing() throws IOException {
    final GateResult result =
        run(
            true,
            "// eslint-disable-next-line no-eval",
            "export const same = (a: unknown, b: unknown) => a == b;"
        );

    assertThat(result.status()).isEqualTo(GateStatus.FAILED);
    assertThat(result.findings().suppressed()).isEmpty();
  }

  @Test
  void aBlanketDisableIsNotHonored() throws IOException {
    final GateResult result =
        run(
            true,
            "/* eslint-disable */",
            "// eslint-disable-next-line",
            "export const same = (a: unknown, b: unknown) => a == b;"
        );

    assertThat(result.status()).isEqualTo(GateStatus.FAILED);
    assertThat(result.findings().suppressed()).isEmpty();
  }

  @Test
  void onlyTheCoveredLineIsSuppressedAndTheOtherStillFails() throws IOException {
    final GateResult result =
        run(
            true,
            "export const a = (x: unknown, y: unknown) => x == y; // eslint-disable-line eqeqeq",
            "export const b = (x: unknown, y: unknown) => x != y;"
        );

    assertThat(result.status()).isEqualTo(GateStatus.FAILED);
    assertThat(result.findings().items()).singleElement().extracting("line").isEqualTo(2);
    assertThat(result.findings().suppressed()).singleElement().extracting("reason").isEqualTo("");
  }

  @Test
  void aDisableBlockCoversItsLinesUntilTheMatchingEnable() throws IOException {
    final GateResult result =
        run(
            true,
            "/* eslint-disable eqeqeq -- generated */",
            "export const a = (x: unknown, y: unknown) => x == y;",
            "/* eslint-enable eqeqeq */",
            "export const b = (x: unknown, y: unknown) => x == y;"
        );

    assertThat(result.findings().items()).singleElement().extracting("line").isEqualTo(
        LINE_AFTER_ENABLE
    );
    assertThat(result.findings().suppressed()).hasSize(1);
  }
}
