package dev.ward.domain.gate;

import java.util.List;

/**
 * How many findings lie in production code and how many in test code.
 *
 * @param production the findings in production code
 * @param test the findings in test code
 */
public record ScopeCounts(int production, int test) {
  /** Counts {@code findings} by {@link FindingScope}. */
  public static ScopeCounts of(final List<Finding> findings) {
    final long test =
        findings.stream().filter(finding -> FindingScope.of(finding) == FindingScope.TEST).count();
    return new ScopeCounts(findings.size() - Math.toIntExact(test), Math.toIntExact(test));
  }

  /** Returns the sum of these counts and {@code other}. */
  public ScopeCounts plus(final ScopeCounts other) {
    return new ScopeCounts(production + other.production, test + other.test);
  }

  /** Returns the number of findings in both scopes. */
  public int total() {
    return production + test;
  }
}
