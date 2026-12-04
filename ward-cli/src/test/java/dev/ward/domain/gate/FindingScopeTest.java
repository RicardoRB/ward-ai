package dev.ward.domain.gate;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import java.util.List;
import org.junit.jupiter.api.Test;

class FindingScopeTest {
  private static final int NEGATIVE = -1;
  private static final int TOTAL = 5;

  private static Finding finding(final String file) {
    return new Finding(
        "ward",
        "ward",
        "ward:java/rule",
        FindingSeverity.WARNING,
        "m",
        file,
        null,
        null,
        null,
        List.of(),
        null,
        List.of()
    );
  }

  @Test
  void testPathsAndFixturesBesideThemAreTestCode() {
    assertThat(FindingScope.ofPath("src/test/java/a/AppTest.java")).isEqualTo(FindingScope.TEST);
    assertThat(FindingScope.ofPath("tests/fixtures/a.ts")).isEqualTo(FindingScope.TEST);
    assertThat(FindingScope.ofPath("src/a.spec.ts")).isEqualTo(FindingScope.TEST);
  }

  @Test
  void everythingElseIsProductionIncludingAFindingWithoutAFile() {
    assertThat(FindingScope.ofPath("src/main/java/a/App.java")).isEqualTo(FindingScope.PRODUCTION);
    assertThat(FindingScope.ofPath(null)).isEqualTo(FindingScope.PRODUCTION);
    assertThat(FindingScope.of(finding(null))).isEqualTo(FindingScope.PRODUCTION);
    assertThat(FindingScope.PRODUCTION.label()).isEqualTo("production");
    assertThat(FindingScope.TEST.label()).isEqualTo("test");
  }

  @Test
  void countsAddUpByScope() {
    final ScopeCounts counts =
        ScopeCounts.of(List.of(finding("src/a.ts"), finding("test/a.ts"), finding(null)));

    assertThat(counts).isEqualTo(new ScopeCounts(2, 1));
    assertThat(counts.plus(new ScopeCounts(1, 1)).total()).isEqualTo(TOTAL);
  }

  @Test
  void aGateFindingsSetKeepsItsVendoredCountThroughOtherChanges() {
    final GateFindings findings =
        GateFindings.of(List.of(finding("src/a.ts"))).withVendoredSkipped(2).withLimit(1);

    assertThat(findings.vendoredSkipped()).isEqualTo(2);
    assertThat(findings.withSuppressed(List.of()).vendoredSkipped()).isEqualTo(2);
    assertThat(GateFindings.NONE.vendoredSkipped()).isZero();
    assertThatThrownBy(() -> GateFindings.NONE.withVendoredSkipped(NEGATIVE))
        .isInstanceOf(IllegalArgumentException.class);
  }
}
