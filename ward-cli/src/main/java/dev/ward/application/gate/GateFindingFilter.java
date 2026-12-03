package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.suppression.SuppressionReader;
import java.util.List;

/**
 * Narrows the findings of a run before the gate reports them: to the changed files in the focus,
 * without the findings the rule set excludes, and apart from those a project's own suppression
 * comments cover.
 */
final class GateFindingFilter {
  private final List<String> focus;
  private final RuleSuppressions suppressions;

  GateFindingFilter(final List<String> focus, final RuleSuppressions suppressions) {
    this.focus = List.copyOf(focus);
    this.suppressions = suppressions;
  }

  /** Returns this filter with the suppression comments that {@code readers} read honored. */
  GateFindingFilter honoring(final List<SuppressionReader> readers) {
    return new GateFindingFilter(focus, new RuleSuppressions(readers));
  }

  /** Returns the gate result of {@code name} for the findings that remain of {@code cached}. */
  GateResult result(
      final String name,
      final UnitResultCache.CachedRun cached,
      final RuleSet set,
      final List<RuleDefinition> rules,
      final List<SourceUnit> units
  ) {
    final RuleSuppressions.Split split =
        suppressions.split(name, focused(ExcludedFindings.drop(cached, set), rules), units);
    return AnalysisGateResults.result(name, split.run(), rules, split.suppressed());
  }

  /**
   * Keeps the findings that touch the focus. Execution errors and rules that did not run stay, so
   * unanalyzed code is still never a pass, even when it lies outside the changed files.
   */
  private RuleRunResult focused(
      final UnitResultCache.CachedRun cached,
      final List<RuleDefinition> rules
  ) {
    final RuleRunResult run = cached.result();
    if (focus.isEmpty()) {
      return run;
    }
    final List<AnalysisFinding> kept =
        new AnalysisFocus(focus, rules, cached.graph()).keep(run.findings());
    return new RuleRunResult(kept, run.executionErrors(), run.notRun());
  }
}
