package dev.ward.application.gate;

import dev.ward.domain.gate.GateResult;

/** Adds notes to the summary of a {@code ward} gate result without changing its status. */
final class AnalysisGateNotes {
  private AnalysisGateNotes() {}

  /**
   * Returns {@code result} that names the {@code vendored} vendored or minified files the gate
   * skipped, in its summary and in its findings; {@code result} itself when there are none.
   */
  static GateResult withVendored(final GateResult result, final int vendored) {
    if (vendored == 0) {
      return result;
    }
    return append(result, ", " + vendored + " vendored file(s) skipped")
        .withSections(result.sections())
        .withFindings(result.findings().withVendoredSkipped(vendored));
  }

  /** Returns {@code result} with {@code note} added to its summary; its findings are kept. */
  static GateResult append(final GateResult result, final String note) {
    if (note.isEmpty()) {
      return result;
    }
    return GateResult.builder(result.name(), result.status())
        .summary(result.summary() + note)
        .stderr(result.stderr())
        .errors(result.errors())
        .warnings(result.warnings())
        .build()
        .withFindings(result.findings());
  }
}
