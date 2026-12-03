package dev.ward.infrastructure.cli.gate;

import dev.ward.domain.gate.CheckReport;
import dev.ward.domain.gate.Finding;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.SuppressedFinding;
import java.util.List;

/**
 * The text block that lists the findings the project's own reviewed suppressions cover, apart from
 * the findings that fail a gate.
 */
final class SuppressedText {
  private SuppressedText() {}

  /** Appends the block, or nothing when no gate has a suppressed finding. */
  static void append(final StringBuilder output, final CheckReport report) {
    final int total =
        report.results().stream().mapToInt(result -> result.findings().suppressed().size()).sum();
    if (total == 0) {
      return;
    }
    output
        .append(ReportText.NL)
        .append("Suppressed by the project (")
        .append(total)
        .append("; they do not fail a gate)")
        .append(ReportText.NL);
    report.results().forEach(result -> appendGate(output, result));
  }

  private static void appendGate(final StringBuilder output, final GateResult result) {
    final List<SuppressedFinding> suppressed = result.findings().suppressed();
    suppressed.forEach(
        item ->
            output
                .append("  ")
                .append(ReportText.displayName(result.name()))
                .append(": ")
                .append(describe(item))
                .append(ReportText.NL)
    );
  }

  private static String describe(final SuppressedFinding item) {
    final Finding finding = item.finding();
    final String place =
        finding.file() == null
            ? ""
            : finding.file() + (finding.line() == null ? "" : ":" + finding.line()) + " ";
    final String reason = item.reason().isEmpty() ? "" : ", reason: " + item.reason();
    return place
        + finding.ruleId()
        + " "
        + finding.message()
        + " (suppressed by "
        + item.suppressedBy()
        + reason
        + ")";
  }
}
