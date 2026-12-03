package dev.ward.domain.gate;

import java.util.Objects;

/**
 * A finding that the project's own reviewed suppression covers, so it does not fail the gate.
 *
 * @param finding the finding
 * @param suppressedBy where the project suppressed it, such as {@code osv-scanner.toml}
 * @param reason the reason the suppression gives, empty when it gives none
 */
public record SuppressedFinding(Finding finding, String suppressedBy, String reason) {
  /**
   * Validates the fields.
   *
   * @throws NullPointerException if a field is missing
   */
  public SuppressedFinding {
    Objects.requireNonNull(finding, "finding");
    Objects.requireNonNull(suppressedBy, "suppressedBy");
    Objects.requireNonNull(reason, "reason");
  }
}
