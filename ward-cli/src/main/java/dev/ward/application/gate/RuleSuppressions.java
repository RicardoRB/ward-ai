package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.gate.SuppressedFinding;
import dev.ward.domain.suppression.Suppression;
import dev.ward.domain.suppression.SuppressionReader;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.function.Function;
import java.util.logging.Level;
import java.util.logging.Logger;
import java.util.stream.Collectors;

/**
 * Sets apart the findings that the project's own reviewed suppression comments cover. Each {@link
 * SuppressionReader} reads the comments of one tool; a finding is covered only by a suppression
 * that names its rule, on a line that suppression covers.
 */
final class RuleSuppressions {
  private static final Logger LOGGER = Logger.getLogger(RuleSuppressions.class.getName());
  private static final String TOOL = "ward";
  private final List<SuppressionReader> readers;

  /**
   * What is left after suppressions.
   *
   * @param run the run without the covered findings
   * @param suppressed the covered findings
   */
  record Split(RuleRunResult run, List<SuppressedFinding> suppressed) {}

  RuleSuppressions(final List<SuppressionReader> readers) {
    this.readers = List.copyOf(readers);
  }

  /**
   * Splits the findings of {@code run} by the suppressions in {@code units}, for the gate {@code
   * gate}. The filter runs after the cache, so a changed switch needs no re-analysis.
   */
  Split split(final String gate, final RuleRunResult run, final List<SourceUnit> units) {
    final Map<String, SourceUnit> byPath =
        units.stream().collect(
            Collectors.toMap(SourceUnit::path, Function.identity(), (a, b) -> a)
        );
    final Map<String, List<Suppression>> read = new HashMap<>();
    final List<AnalysisFinding> kept = new ArrayList<>();
    final List<SuppressedFinding> covered = new ArrayList<>();
    for (final AnalysisFinding finding : run.findings()) {
      final Optional<Suppression> match = match(finding, byPath, read);
      match.ifPresentOrElse(
          suppression -> covered.add(suppressed(gate, finding, suppression)),
          () -> kept.add(finding)
      );
    }
    if (!covered.isEmpty() && LOGGER.isLoggable(Level.INFO)) {
      LOGGER.log(
          Level.INFO,
          "event=suppressions-honored gate={0} count={1}",
          new Object[] {gate, covered.size()}
      );
    }
    return new Split(new RuleRunResult(kept, run.executionErrors(), run.notRun()), covered);
  }

  private Optional<Suppression> match(
      final AnalysisFinding finding,
      final Map<String,
      SourceUnit> byPath,
      final Map<String,
      List<Suppression>> read
  ) {
    return Optional.ofNullable(byPath.get(finding.file()))
        .flatMap(
            unit ->
                read.computeIfAbsent(unit.path(), path -> suppressionsOf(unit)).stream()
                    .filter(suppression -> suppression.covers(finding.ruleId(), finding.line()))
                    .findFirst()
        );
  }

  private List<Suppression> suppressionsOf(final SourceUnit unit) {
    return readers.stream()
        .filter(reader -> reader.reads(unit.path()))
        .flatMap(reader -> reader.read(unit.path(), unit.text()).stream())
        .toList();
  }

  private static SuppressedFinding suppressed(
      final String gate,
      final AnalysisFinding finding,
      final Suppression suppression
  ) {
    return new SuppressedFinding(
        AnalysisFindingMapper.toFinding(gate, TOOL, finding),
        suppression.origin(finding.file()),
        suppression.reason()
    );
  }
}
