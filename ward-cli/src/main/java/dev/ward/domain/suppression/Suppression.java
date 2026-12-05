package dev.ward.domain.suppression;

import java.util.Objects;

/**
 * One reviewed suppression a project carries in its sources, for one rule: the lines it covers and
 * the reason it gives.
 *
 * @param directive the suppression as the project wrote it, such as {@code
 *     eslint-disable-next-line}
 * @param line the 1-based line of the comment that holds it
 * @param fromLine the first line it covers
 * @param toLine the last line it covers
 * @param ruleId the Ward rule id it suppresses
 * @param reason the reason the comment gives, empty when it gives none
 */
public record Suppression(
    String directive,
    int line,
    int fromLine,
    int toLine,
    String ruleId,
    String reason
) {
  /**
   * Validates the fields.
   *
   * @throws NullPointerException if the directive, rule or reason is missing
   */
  public Suppression {
    Objects.requireNonNull(directive, "directive");
    Objects.requireNonNull(ruleId, "ruleId");
    Objects.requireNonNull(reason, "reason");
  }

  /** Returns whether this suppression covers a finding of {@code rule} on {@code findingLine}. */
  public boolean covers(final String rule, final Integer findingLine) {
    return ruleId.equals(rule)
        && findingLine != null
        && findingLine >= fromLine
        && findingLine <= toLine;
  }

  /** Returns where the suppression is, such as {@code eslint-disable-next-line at src/a.ts:3}. */
  public String origin(final String file) {
    return directive + " at " + file + ":" + line;
  }
}
