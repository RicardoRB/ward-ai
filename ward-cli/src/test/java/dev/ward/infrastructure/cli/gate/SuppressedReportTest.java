package dev.ward.infrastructure.cli.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.JsonTree;
import dev.ward.ProjectFixtures;
import dev.ward.domain.gate.CheckReport;
import dev.ward.domain.gate.Finding;
import dev.ward.domain.gate.FindingSeverity;
import dev.ward.domain.gate.GateFindings;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.GateStatus;
import dev.ward.domain.gate.SuppressedFinding;
import dev.ward.infrastructure.json.ForyJsonCodec;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The findings a project's own suppressions cover are listed apart, in text and in JSON. */
class SuppressedReportTest {
  private static final Finding FINDING =
      new Finding(
          "vulnerabilities",
          "ward",
          "GHSA-1",
          FindingSeverity.ERROR,
          "lodash 4.17.20 is affected by GHSA-1",
          "package-lock.json",
          null,
          null,
          null,
          List.of(),
          null,
          List.of()
      );

  private static CheckReport report(final String reason) {
    final GateResult result =
        GateResult.builder("vulnerabilities", GateStatus.PASSED)
            .summary("1 packages scanned, no known vulnerabilities, 1 suppressed by the project")
            .build()
            .withFindings(
                GateFindings.NONE.withSuppressed(
                    List.of(new SuppressedFinding(FINDING, "osv-scanner.toml", reason))
                )
            );
    return new CheckReport(
        ProjectFixtures.maven(Path.of("/p")),
        List.of(result.withType("vulnerabilities"))
    );
  }

  @Test
  void theJsonReportListsTheSuppressedFindingWithItsReason() {
    final JsonTree check =
        JsonTree.parse(
            new JsonReportRenderer(new ForyJsonCodec()).render(report("reviewed 2026-11"))
        ).get("checks").get(0);

    assertThat(check.get("status").asString()).isEqualTo("PASSED");
    assertThat(check.get("findings").size()).isZero();
    final JsonTree suppressed = check.get("suppressed").get(0);
    assertThat(suppressed.get("rule").asString()).isEqualTo("GHSA-1");
    assertThat(suppressed.get("file").asString()).isEqualTo("package-lock.json");
    assertThat(suppressed.get("suppressedBy").asString()).isEqualTo("osv-scanner.toml");
    assertThat(suppressed.get("reason").asString()).isEqualTo("reviewed 2026-11");
  }

  @Test
  void theJsonReportOmitsTheReasonWhenThereIsNoneAndTheListWhenNothingIsSuppressed() {
    final String json = new JsonReportRenderer(new ForyJsonCodec()).render(report(""));
    final JsonTree suppressed = JsonTree.parse(json).get("checks").get(0).get("suppressed").get(0);

    assertThat(suppressed.has("reason")).isFalse();

    final GateResult plain = GateResult.builder("tests", GateStatus.PASSED).build();
    final String plainJson =
        new JsonReportRenderer(new ForyJsonCodec())
            .render(new CheckReport(ProjectFixtures.maven(Path.of("/p")), List.of(plain)));
    assertThat(plainJson).doesNotContain("suppressed");
  }

  @Test
  void theTextReportListsTheSuppressedFindingApartWithItsReason() {
    final String text = new TextReportRenderer().render(report("reviewed 2026-11"));

    assertThat(text)
        .contains(
            "Suppressed by the project (1; they do not fail a gate)",
            "package-lock.json GHSA-1 lodash 4.17.20 is affected by GHSA-1"
                + " (suppressed by osv-scanner.toml, reason: reviewed 2026-11)"
        );
  }

  @Test
  void theTextReportShowsNoBlockWhenNothingIsSuppressed() {
    final GateResult plain = GateResult.builder("tests", GateStatus.PASSED).build();

    assertThat(
        new TextReportRenderer()
            .render(new CheckReport(ProjectFixtures.maven(Path.of("/p")), List.of(plain)))
    ).doesNotContain("Suppressed by the project");
  }
}
