package dev.ward.infrastructure.cli.gate;

import dev.ward.domain.gate.CheckReport;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.ScopeCounts;
import dev.ward.domain.gate.SeverityThreshold;

/** The text line that gives the findings of a report by scope: production apart from test. */
final class ScopeText {
  private ScopeText() {}

  /** Appends the line, or nothing when no gate has a finding at or above {@code threshold}. */
  static void append(
      final StringBuilder output,
      final CheckReport report,
      final SeverityThreshold threshold
  ) {
    ScopeCounts counts = new ScopeCounts(0, 0);
    for (final GateResult result : report.results()) {
      counts = counts.plus(count(result, threshold));
    }
    if (counts.total() == 0) {
      return;
    }
    output
        .append("Findings: ")
        .append(counts.production())
        .append(" production · ")
        .append(counts.test())
        .append(" test")
        .append(ReportText.NL);
  }

  private static ScopeCounts count(final GateResult result, final SeverityThreshold threshold) {
    return ScopeCounts.of(
        result.findings().items().stream()
            .filter(finding -> threshold.includes(finding.severity()))
            .toList()
    );
  }
}
