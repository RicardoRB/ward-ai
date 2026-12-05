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
import dev.ward.infrastructure.json.ForyJsonCodec;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;

/** A report gives findings by scope, in text and in JSON, and names the vendored files skipped. */
class ScopedReportTest {
  private static final String APP = "src/app.ts";
  private static final String TEST = "tests/app.test.ts";
  private static final int VENDORED_COUNT = 4;

  private static Finding finding(final String file) {
    return new Finding(
        "ward",
        "ward",
        "ward:typescript/eqeqeq",
        FindingSeverity.ERROR,
        "Use ===",
        file,
        1,
        1,
        null,
        List.of(),
        null,
        List.of()
    );
  }

  private static CheckReport report(final int vendored) {
    final GateResult result =
        GateResult.builder("ward", GateStatus.FAILED)
            .summary("1 rule(s), 3 finding(s)")
            .build()
            .withFindings(
                GateFindings.of(List.of(finding(APP), finding(TEST), finding(TEST)))
                    .withVendoredSkipped(vendored)
            );
    return new CheckReport(ProjectFixtures.maven(Path.of("/p")), List.of(result.withType("ward")));
  }

  @Test
  void everyJsonFindingCarriesItsScope() {
    final JsonTree findings =
        JsonTree.parse(new JsonReportRenderer(new ForyJsonCodec()).render(report(0)))
            .get("checks")
            .get(0)
            .get("findings");

    assertThat(findings.get(0).get("scope").asString()).isEqualTo("production");
    assertThat(findings.get(1).get("scope").asString()).isEqualTo("test");
  }

  @Test
  void theJsonCheckCountsFindingsByScopeAndNamesTheVendoredFiles() {
    final JsonTree check =
        JsonTree.parse(new JsonReportRenderer(new ForyJsonCodec()).render(report(VENDORED_COUNT)))
            .get("checks")
            .get(0);

    assertThat(check.get("findingsByScope").get("production").asInt()).isEqualTo(1);
    assertThat(check.get("findingsByScope").get("test").asInt()).isEqualTo(2);
    assertThat(check.get("vendoredSkipped").asInt()).isEqualTo(VENDORED_COUNT);
  }

  @Test
  void theJsonCheckOmitsTheCountsWhenThereIsNothingToCount() {
    final GateResult plain = GateResult.builder("tests", GateStatus.PASSED).build();
    final String json =
        new JsonReportRenderer(new ForyJsonCodec())
            .render(new CheckReport(ProjectFixtures.maven(Path.of("/p")), List.of(plain)));

    assertThat(json).doesNotContain("findingsByScope").doesNotContain("vendoredSkipped");
    assertThat(new JsonReportRenderer(new ForyJsonCodec()).render(report(0))).doesNotContain(
        "vendoredSkipped"
    );
  }

  @Test
  void theTextSummaryGivesProductionAndTestCountsApart() {
    final String text = new TextReportRenderer().render(report(0));

    assertThat(text).contains("Findings: 1 production · 2 test");
  }

  @Test
  void theTextSummaryHasNoScopeLineWithoutFindings() {
    final GateResult plain = GateResult.builder("tests", GateStatus.PASSED).build();

    assertThat(
        new TextReportRenderer()
            .render(new CheckReport(ProjectFixtures.maven(Path.of("/p")), List.of(plain)))
    ).doesNotContain("Findings:");
  }
}
