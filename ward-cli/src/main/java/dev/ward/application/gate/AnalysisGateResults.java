package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleExecutionError;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.gate.Finding;
import dev.ward.domain.gate.FindingSeverity;
import dev.ward.domain.gate.GateFindings;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.GateStatus;
import dev.ward.domain.gate.SuppressedFinding;
import java.util.List;
import java.util.stream.Collectors;

/** Turns a {@code ward} gate run into its gate result: status, summary, details and findings. */
final class AnalysisGateResults {
  private static final String TOOL = "ward";

  /** The rule id of a syntax error, which the frontends report for a file they cannot parse. */
  private static final String SYNTAX_RULE_ID = "syntax";

  private AnalysisGateResults() {}

  /** The execution error of a rule set whose configuration has {@code problems}. */
  static GateResult configurationError(final String name, final List<String> problems) {
    return GateResult.builder(name, GateStatus.EXECUTION_ERROR)
        .summary(problems.size() + " rule configuration error(s)")
        .stderr(String.join("\n", problems))
        .build();
  }

  /**
   * The gate result of {@code run}, the run of {@code rules} by the gate called {@code name}, with
   * one section per rule category.
   */
  static GateResult result(
      final String name,
      final RuleRunResult run,
      final List<RuleDefinition> rules
  ) {
    return result(name, run, rules, List.of(), 0);
  }

  /**
   * Like {@link #result(String, RuleRunResult, List)}, with the findings that the project's own
   * suppressions {@code covered}: they are listed apart, counted in the summary, and never fail the
   * gate. {@code testLeftOut} is the number of findings in test paths that a production-only run
   * dropped; the summary names it.
   */
  static GateResult result(
      final String name,
      final RuleRunResult run,
      final List<RuleDefinition> rules,
      final List<SuppressedFinding> covered,
      final int testLeftOut
  ) {
    final String suppressedNote =
        covered.isEmpty() ? "" : ", " + covered.size() + " suppressed by the project";
    final String leftOutNote =
        testLeftOut == 0 ? "" : ", " + testLeftOut + " test finding(s) left out (production-only)";
    final GateResult noted =
        AnalysisGateNotes.append(result(name, TOOL, run, rules), suppressedNote + leftOutNote);
    final GateResult listed =
        covered.isEmpty() ? noted : noted.withFindings(noted.findings().withSuppressed(covered));
    return listed.withSections(AnalysisGateSections.of(run.findings(), rules));
  }

  /** Like {@link #result(String, RuleRunResult, List)}, naming {@code tool} as the finding tool. */
  static GateResult result(
      final String name,
      final String tool,
      final RuleRunResult run,
      final List<RuleDefinition> rules
  ) {
    return result(name, tool, run, rules, List.of());
  }

  /**
   * Like {@link #result(String, String, RuleRunResult, List)}, with the files and rules that were
   * {@code notScanned}: each is a warning that does not change the status, and is named in the
   * details.
   */
  static GateResult result(
      final String name,
      final String tool,
      final RuleRunResult run,
      final List<RuleDefinition> rules,
      final List<RuleExecutionError> notScanned
  ) {
    final List<Finding> findings =
        run.findings().stream()
            .map(finding -> AnalysisFindingMapper.toFinding(name, tool, finding))
            .toList();
    final int errors = countOf(findings, FindingSeverity.ERROR);
    final int warnings = countOf(findings, FindingSeverity.WARNING);
    final String skipped =
        notScanned.stream()
            .map(error -> "warning: " + AnalysisGateDetails.errorLine(error))
            .collect(Collectors.joining("\n"));
    final String notice = notScanned.isEmpty() ? "" : ", " + notScanned.size() + " not scanned";
    final String details = AnalysisGateDetails.of(run, rules);
    return GateResult.builder(name, status(run, errors))
        .summary(summary(run, findings, rules) + notice)
        .stderr(
            details.isEmpty() ? skipped : skipped.isEmpty() ? details : details + "\n" + skipped
        )
        .errors(errors)
        .warnings(warnings + notScanned.size())
        .build()
        .withFindings(GateFindings.of(findings));
  }

  /** Unanalyzed code is never a pass: errors, then rules that cannot run, then the findings. */
  private static GateStatus status(final RuleRunResult run, final int errors) {
    if (!run.executionErrors().isEmpty()) {
      return GateStatus.EXECUTION_ERROR;
    }
    if (!run.notRun().isEmpty()) {
      return GateStatus.UNAVAILABLE;
    }
    return errors > 0 ? GateStatus.FAILED : GateStatus.PASSED;
  }

  private static String summary(
      final RuleRunResult run,
      final List<Finding> findings,
      final List<RuleDefinition> rules
  ) {
    if (!run.executionErrors().isEmpty()) {
      return run.executionErrors().size() + " analysis error(s)";
    }
    if (!run.notRun().isEmpty()) {
      return run.notRun().size() + " rule(s) not run";
    }
    final List<AnalysisFinding> syntax =
        run.findings().stream().filter(AnalysisGateResults::isSyntax).toList();
    final long unparsed = syntax.stream().map(AnalysisFinding::file).distinct().count();
    final String counted =
        rules.size() + " rule(s), " + (findings.size() - syntax.size()) + " finding(s)";
    return unparsed == 0 ? counted : counted + ", " + unparsed + " file(s) without analysis";
  }

  /** A syntax error: the file could not be parsed, so no rule ran on it. */
  private static boolean isSyntax(final AnalysisFinding finding) {
    return SYNTAX_RULE_ID.equals(finding.ruleId());
  }

  private static int countOf(final List<Finding> findings, final FindingSeverity severity) {
    return Math.toIntExact(
        findings.stream().filter(finding -> finding.severity() == severity).count()
    );
  }
}
