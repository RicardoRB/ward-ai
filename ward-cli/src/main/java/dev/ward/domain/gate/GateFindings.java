package dev.ward.domain.gate;

import dev.ward.domain.gate.SuppressedFinding;
import java.util.List;

/**
 * All findings extracted for one gate. Renderers apply the presentation cap and threshold.
 *
 * @param items the extracted findings
 * @param total the full finding count
 * @param limit the most findings a report lists; 0 lists all
 * @param suppressed the findings the project's own reviewed suppressions cover; they are not in
 *     {@code items} and do not fail the gate
 * @param vendoredSkipped how many vendored or minified source files the gate left out of the
 *     analysis; 0 when it left none
 */
public record GateFindings(
    List<Finding> items,
    int total,
    int limit,
    List<SuppressedFinding> suppressed,
    int vendoredSkipped
) {
  public static final int LIMIT = 50;
  public static final GateFindings NONE = new GateFindings(List.of(), 0);

  /** Creates findings with the default report limit. */
  public GateFindings(final List<Finding> items, final int total) {
    this(items, total, LIMIT);
  }

  /** Creates findings that no suppression covers. */
  public GateFindings(final List<Finding> items, final int total, final int limit) {
    this(items, total, limit, List.of());
  }

  /** Creates findings from a gate that skipped no vendored file. */
  public GateFindings(
      final List<Finding> items,
      final int total,
      final int limit,
      final List<SuppressedFinding> suppressed
  ) {
    this(items, total, limit, suppressed, 0);
  }

  /**
   * Copies the findings.
   *
   * @throws IllegalArgumentException if {@code total} is smaller than the kept findings or {@code
   *     limit} or {@code vendoredSkipped} is negative
   */
  public GateFindings {
    items = List.copyOf(items);
    suppressed = List.copyOf(suppressed);
    if (limit < 0) {
      throw new IllegalArgumentException("limit must not be negative");
    }
    if (vendoredSkipped < 0) {
      throw new IllegalArgumentException("vendoredSkipped must not be negative");
    }
    if (total < items.size()) {
      throw new IllegalArgumentException("total must not be smaller than the kept findings");
    }
  }

  /** Keeps all findings in report order. */
  public static GateFindings of(final List<Finding> findings) {
    if (findings.isEmpty()) {
      return NONE;
    }
    return new GateFindings(findings, findings.size());
  }

  /** Returns a copy whose report lists at most {@code max} findings; 0 lists all. */
  public GateFindings withLimit(final int max) {
    return new GateFindings(items, total, max, suppressed, vendoredSkipped);
  }

  /** Returns a copy that lists {@code covered} apart, as findings the project suppressed. */
  public GateFindings withSuppressed(final List<SuppressedFinding> covered) {
    return new GateFindings(items, total, limit, covered, vendoredSkipped);
  }

  /** Returns a copy that records {@code count} vendored files the gate left out. */
  public GateFindings withVendoredSkipped(final int count) {
    return new GateFindings(items, total, limit, suppressed, count);
  }

  /** Returns how many of the extracted findings lie in production and in test code. */
  public ScopeCounts scopeCounts() {
    return ScopeCounts.of(items);
  }

  /** Returns the findings at or above {@code threshold}, capped at the limit when it is set. */
  public Visible visible(final SeverityThreshold threshold) {
    final List<Finding> matching =
        items.stream().filter(f -> threshold.includes(f.severity())).toList();
    final int cap = limit == 0 ? matching.size() : Math.min(limit, matching.size());
    return new Visible(
        matching.subList(0, cap),
        total,
        total - matching.size(),
        matching.size() > cap
    );
  }

  /** Returns false: all extracted findings are kept, and only {@link #visible} caps them. */
  public boolean truncated() {
    return false;
  }

  /** Returns whether the gate reported no findings. */
  public boolean isEmpty() {
    return total == 0;
  }

  /**
   * The findings a report shows for one gate.
   *
   * @param items the shown findings
   * @param total findings at or above the threshold
   * @param hidden findings below the threshold
   * @param truncated whether {@code items} was capped
   */
  public record Visible(List<Finding> items, int total, int hidden, boolean truncated) {
    /** Copies the shown findings. */
    public Visible {
      items = List.copyOf(items);
    }
  }
}
