package dev.ward.application.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.domain.config.GateConfiguration;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.GateStatus;
import dev.ward.domain.gate.ScopeCounts;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The {@code ward} gate skips vendored code and tells production findings from test ones. */
class ScopedFindingsGateTest {
  private static final String EQEQEQ = "ward:typescript/eqeqeq";
  private static final String LOOSE = "export const same = (a: unknown, b: unknown) => a == b;\n";
  private static final String APP = "src/app.ts";
  private static final String TEST = "tests/app.test.ts";
  private static final String FIXTURE = "src/__tests__/fixtures/sample.ts";
  private static final int VENDORED_COUNT = 3;

  @TempDir Path root;

  private void write(final String path, final String text) throws IOException {
    final Path file = root.resolve(path);
    Files.createDirectories(file.getParent());
    Files.writeString(file, text);
  }

  private GateResult run(final boolean productionOnly) {
    final GateConfiguration check =
        new GateConfiguration(
            "ward",
            "ward",
            true,
            List.of(),
            Set.of(),
            null,
            null,
            null,
            null,
            List.of(EQEQEQ),
            null,
            List.of(),
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            true,
            productionOnly
        );
    return AnalysisGates.create(check, SuppressionGates.ports())
        .execute(SuppressionGates.project(root));
  }

  @Test
  void bothScopesAreReportedAndCountedApartByDefault() throws IOException {
    write(APP, LOOSE);
    write(TEST, LOOSE);
    write(FIXTURE, LOOSE);

    final GateResult result = run(false);

    assertThat(result.status()).isEqualTo(GateStatus.FAILED);
    assertThat(result.findings().items()).extracting("file").containsExactlyInAnyOrder(
        APP,
        TEST,
        FIXTURE
    );
    assertThat(result.findings().scopeCounts()).isEqualTo(new ScopeCounts(1, 2));
    assertThat(result.summary()).doesNotContain("left out");
  }

  @Test
  void productionOnlyDropsTestFindingsAndNamesThemInTheSummary() throws IOException {
    write(APP, LOOSE);
    write(TEST, LOOSE);
    write(FIXTURE, LOOSE);

    final GateResult result = run(true);

    assertThat(result.status()).isEqualTo(GateStatus.FAILED);
    assertThat(result.findings().items()).extracting("file").containsExactly(APP);
    assertThat(result.summary()).contains("1 finding(s)", "2 test finding(s) left out");
  }

  @Test
  void aProjectWhoseOnlyFindingsAreInTestsPassesWhenProductionOnly() throws IOException {
    write(APP, "export const one = 1;\n");
    write(TEST, LOOSE);

    assertThat(run(false).status()).isEqualTo(GateStatus.FAILED);
    final GateResult result = run(true);

    assertThat(result.status()).isEqualTo(GateStatus.PASSED);
    assertThat(result.summary()).contains("0 finding(s)", "1 test finding(s) left out");
  }

  @Test
  void vendoredAndMinifiedFilesAreSkippedAndCounted() throws IOException {
    write(APP, LOOSE);
    write("vendor/lib.ts", LOOSE);
    write("web/third_party/other.ts", LOOSE);
    write("assets/bundle.min.js", "var a=1==2;\n");

    final GateResult result = run(false);

    assertThat(result.findings().items()).extracting("file").containsExactly(APP);
    assertThat(result.findings().vendoredSkipped()).isEqualTo(VENDORED_COUNT);
    assertThat(result.summary()).contains("3 vendored file(s) skipped");
  }

  @Test
  void aRunWithoutVendoredFilesSaysNothingAboutThem() throws IOException {
    write(APP, LOOSE);

    final GateResult result = run(false);

    assertThat(result.findings().vendoredSkipped()).isZero();
    assertThat(result.summary()).doesNotContain("vendored");
  }
}
