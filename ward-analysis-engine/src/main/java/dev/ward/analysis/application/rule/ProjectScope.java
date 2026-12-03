package dev.ward.analysis.application.rule;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.rule.RuleDefinition;
import java.util.Set;

/**
 * A whole-project check that {@link RuleEngine#runProject} runs, with the languages of the units it
 * reads. What the check finds depends on those units, on the manifest files of the project and on
 * the rule, and on nothing else, so a caller can keep the result while those do not change.
 *
 * @param rule the rule of the check
 * @param reads the languages whose units the check reads
 */
public record ProjectScope(RuleDefinition rule, Set<AnalysisLanguage> reads) {
  /** Copies the languages. */
  public ProjectScope {
    reads = Set.copyOf(reads);
  }
}
