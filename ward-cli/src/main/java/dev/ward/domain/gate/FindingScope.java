package dev.ward.domain.gate;

import dev.ward.analysis.domain.rule.check.Sources;

/**
 * Whether a finding lies in production code or in test code, by the same test-path recognition the
 * rules use to exempt tests. A finding without a file is production.
 */
public enum FindingScope {
  /** Code that ships. */
  PRODUCTION("production"),
  /** Test sources and the fixtures beside them. */
  TEST("test");

  private final String label;

  FindingScope(final String label) {
    this.label = label;
  }

  /** Returns the name used in reports. */
  public String label() {
    return label;
  }

  /** Returns the scope of a file at {@code path}, project-relative; {@code null} is production. */
  public static FindingScope ofPath(final String path) {
    return path != null && Sources.isTestPath(path) ? TEST : PRODUCTION;
  }

  /** Returns the scope of {@code finding}. */
  public static FindingScope of(final Finding finding) {
    return ofPath(finding.file());
  }
}
