package dev.ward.domain.suppression;

import static org.assertj.core.api.Assertions.assertThat;

import java.time.LocalDate;
import java.util.List;
import java.util.Optional;
import org.junit.jupiter.api.Test;

class AdvisoryIgnoreTest {
  private static final LocalDate TODAY = LocalDate.of(2026, 12, 3);

  private static AdvisoryIgnore until(final LocalDate day) {
    return new AdvisoryIgnore("GHSA-1", "", Optional.ofNullable(day), "osv-scanner.toml");
  }

  @Test
  void anIgnoreWithoutAnEndAlwaysHolds() {
    assertThat(until(null).holdsOn(TODAY)).isTrue();
  }

  @Test
  void anIgnoreHoldsBeforeItsEndingDayAndNotFromThatDay() {
    assertThat(until(TODAY.plusDays(1)).holdsOn(TODAY)).isTrue();
    assertThat(until(TODAY).holdsOn(TODAY)).isFalse();
    assertThat(until(TODAY.minusDays(1)).holdsOn(TODAY)).isFalse();
  }

  @Test
  void anIgnoreNamesTheIdsItListsAndNoOther() {
    assertThat(until(null).names(List.of("CVE-1", "GHSA-1"))).isTrue();
    assertThat(until(null).names(List.of("CVE-1"))).isFalse();
  }
}
