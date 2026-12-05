package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.gate.FindingScope;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.suppression.SuppressionReader;
import java.util.List;
import java.util.logging.Level;
import java.util.logging.Logger;

/**
 * Narrows the findings of a run before the gate reports them: to the changed files in the focus,
 * without the findings the rule set excludes, to production code when asked, and apart from those a
 * project's own suppression comments cover.
 */
final class GateFindingFilter {
  private static final Logger LOGGER = Logger.getLogger(GateFindingFilter.class.getName());
  private static final String SYNTAX_RULE_ID = "syntax";

  private final List<String> focus;
  private final RuleSuppressions suppressions;
  private final boolean productionOnly;

  GateFindingFilter(final List<String> focus, final RuleSuppressions suppressions) {
    this(focus, suppressions, false);
  }

  private GateFindingFilter(
      final List<String> focus,
      final RuleSuppressions suppressions,
      final boolean productionOnly
  ) {
    this.focus = List.copyOf(focus);
    this.suppressions = suppressions;
    this.productionOnly = productionOnly;
  }

  /** Returns this filter with the suppression comments that {@code readers} read honored. */
  GateFindingFilter honoring(final List<SuppressionReader> readers) {
    return new GateFindingFilter(focus, new RuleSuppressions(readers), productionOnly);
  }

  /** Returns this filter that drops the findings in test paths. */
  GateFindingFilter productionOnly() {
    return new GateFindingFilter(focus, suppressions, true);
  }

  /** Returns the gate result of {@code name} for the findings that remain of {@code cached}. */
  GateResult result(
      final String name,
      final UnitResultCache.CachedRun cached,
      final RuleSet set,
      final List<RuleDefinition> rules,
      final VendoredSources.Split read
  ) {
    final RuleRunResult focused = focused(ExcludedFindings.drop(cached, set), rules);
    final RuleRunResult kept = productionOnly ? withoutTests(focused) : focused;
    final int leftOut = focused.findings().size() - kept.findings().size();
    final RuleSuppressions.Split split = suppressions.split(name, kept, read.kept());
    return AnalysisGateNotes.withVendored(
        AnalysisGateResults.result(name, split.run(), rules, split.suppressed(), leftOut),
        read.skipped()
    );
  }

  /**
   * Keeps the findings outside test paths. A syntax error stays wherever it is, because the file
   * was not analyzed.
   */
  private static RuleRunResult withoutTests(final RuleRunResult run) {
    final List<AnalysisFinding> production =
        run.findings().stream()
            .filter(
                finding ->
                    SYNTAX_RULE_ID.equals(finding.ruleId())
                        || FindingScope.ofPath(finding.file()) == FindingScope.PRODUCTION
            )
            .toList();
    if (LOGGER.isLoggable(Level.FINE)) {
      LOGGER.fine("event=production-only dropped=" + (run.findings().size() - production.size()));
    }
    return new RuleRunResult(production, run.executionErrors(), run.notRun());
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
