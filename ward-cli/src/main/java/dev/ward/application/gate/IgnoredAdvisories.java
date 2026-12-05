package dev.ward.application.gate;

import dev.ward.application.vulnerability.ScanResult;
import dev.ward.domain.project.Project;
import dev.ward.domain.suppression.AdvisoryIgnore;
import dev.ward.domain.suppression.AdvisoryIgnores;
import java.time.Clock;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * Sets apart the vulnerabilities that the project's own configuration ignores. An ignore covers a
 * finding when it names one of the finding's ids and has not expired; it never covers an advisory
 * it does not name.
 */
final class IgnoredAdvisories {
  private final AdvisoryIgnores ignores;
  private final Clock clock;

  /**
   * What is left after the ignores.
   *
   * @param kept the findings no ignore covers
   * @param covered the findings an ignore covers, with the ignore
   */
  record Split(List<ScanResult.Located> kept, List<Covered> covered) {}

  /**
   * A finding and the ignore that covers it.
   *
   * @param located the finding
   * @param ignore the ignore
   */
  record Covered(ScanResult.Located located, AdvisoryIgnore ignore) {
    static Covered of(final ScanResult.Located located, final AdvisoryIgnore ignore) {
      return new Covered(located, ignore);
    }
  }

  IgnoredAdvisories(final AdvisoryIgnores ignores, final Clock clock) {
    this.ignores = ignores;
    this.clock = clock;
  }

  /** Ignores that honor nothing: every finding is kept. */
  static IgnoredAdvisories off() {
    return new IgnoredAdvisories((root, directory) -> List.of(), Clock.systemUTC());
  }

  /** Splits {@code findings} of {@code project} by the ignores of its configuration files. */
  Split split(final Project project, final List<ScanResult.Located> findings) {
    final LocalDate today = LocalDate.now(clock);
    final Map<String, List<AdvisoryIgnore>> byDirectory = new HashMap<>();
    final List<ScanResult.Located> kept = new ArrayList<>();
    final List<Covered> covered = new ArrayList<>();
    for (final ScanResult.Located located : findings) {
      final List<AdvisoryIgnore> read =
          byDirectory.computeIfAbsent(
              directory(located.source()),
              directory -> ignores.read(project.root(), directory)
          );
      match(read, located, today)
          .ifPresentOrElse(
              ignore -> covered.add(Covered.of(located, ignore)),
              () -> kept.add(located)
          );
    }
    return new Split(kept, covered);
  }

  private static Optional<AdvisoryIgnore> match(
      final List<AdvisoryIgnore> read,
      final ScanResult.Located located,
      final LocalDate today
  ) {
    return read.stream()
        .filter(ignore -> ignore.holdsOn(today) && ignore.names(located.finding().ids()))
        .findFirst();
  }

  private static String directory(final String source) {
    final int slash = source.lastIndexOf('/');
    return slash < 0 ? "" : source.substring(0, slash);
  }
}
