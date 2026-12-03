package dev.ward.domain.gate;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.List;
import org.junit.jupiter.api.Test;

class GateSuppressedFindingsTest {
  private static Finding finding(final int line) {
    return new Finding(
        "checkstyle",
        "checkstyle",
        "LineLength",
        FindingSeverity.ERROR,
        "Line is longer than 100 characters.",
        "src/main/java/Foo.java",
        line,
        null,
        null,
        List.of(),
        null,
        List.of()
    );
  }

  @Test
  void suppressedFindingsAreKeptApartAndSurviveANewLimit() {
    final SuppressedFinding covered = new SuppressedFinding(finding(1), "osv-scanner.toml", "why");

    final GateFindings findings =
        GateFindings.of(List.of(finding(2))).withSuppressed(List.of(covered)).withLimit(0);

    assertThat(findings.items()).hasSize(1);
    assertThat(findings.total()).isEqualTo(1);
    assertThat(findings.suppressed()).containsExactly(covered);
    assertThat(GateFindings.NONE.suppressed()).isEmpty();
  }
}
