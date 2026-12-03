package dev.ward.analysis.application.rule;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.port.FileWork;
import dev.ward.analysis.domain.port.WorkLimit;
import dev.ward.analysis.domain.rule.CompiledRule;
import dev.ward.analysis.domain.rule.ProjectFiles;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleMatcher;
import dev.ward.analysis.domain.rule.RuleRunResult;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import java.util.stream.Collectors;

/**
 * Runs analysis rules over source units. A rule runs only where its language's frontend provides
 * the rule's capability; a unit or rule that fails is recorded as an execution error, and the run
 * continues. Findings come back sorted, so the same input gives the same output. With a work limit
 * above one the units are analyzed several at once, each with every rule in rule order; the result
 * does not depend on the limit.
 */
public final class RuleEngine {
  private static final int SERIAL = 1;

  private final RuleMatcher matcher;
  private final WorkLimit limit;
  private final FileWork fileWork;

  /** Creates an engine that builds its rules with {@code matcher} and analyzes a unit at a time. */
  public RuleEngine(final RuleMatcher matcher) {
    this(matcher, WorkLimit.serial());
  }

  /**
   * Creates an engine that builds its rules with {@code matcher} and analyzes as many units at once
   * as {@code limit} allows.
   */
  public RuleEngine(final RuleMatcher matcher, final WorkLimit limit) {
    this(matcher, limit, FileWork.none());
  }

  /**
   * Like the constructor without {@code fileWork}, and tells it the time of each rule on each unit.
   */
  public RuleEngine(final RuleMatcher matcher, final WorkLimit limit, final FileWork fileWork) {
    this.matcher = matcher;
    this.limit = limit;
    this.fileWork = fileWork;
  }

  /**
   * Runs {@code rules} over {@code units}. A rule whose language has no frontend, or whose frontend
   * lacks the rule's capability, is reported as not run.
   */
  public RuleRunResult run(
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules
  ) {
    return run(units, frontends, rules, DependencySnapshot.EMPTY);
  }

  /**
   * Runs {@code rules} over {@code units}, giving the rules that read capability {@code SYMBOLS}
   * the dependencies of each unit from {@code snapshot}.
   */
  public RuleRunResult run(
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules,
      final DependencySnapshot snapshot
  ) {
    final Map<AnalysisLanguage, FrontendSupport> support = supportByLanguage(frontends);
    final RuleRunCollector collector = new RuleRunCollector();
    final List<PreparedRule> prepared = PreparedRule.all(rules, support, matcher, collector);
    final UnitRuns runs = new UnitRuns(support, prepared, snapshot, fileWork);
    analyzed(units, runs).forEach(collector::addAll);
    final RuleRunResult result = collector.result();
    return new RuleRunResult(
        withoutDeclared(result.findings(), units, frontends),
        result.executionErrors(),
        result.notRun()
    );
  }

  /**
   * Drops the findings that the files of the whole run declare acceptable, such as a Rust file that
   * its parent declares as {@code #[cfg(test)] mod x;}. A caller that keeps findings between runs
   * applies it to all of them, with every unit of the project.
   *
   * @param findings the findings of a run
   * @param units the units of the project
   * @param frontends the frontends that read what the units declare
   * @return the findings that remain
   */
  public static List<AnalysisFinding> withoutDeclared(
      final List<AnalysisFinding> findings,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends
  ) {
    final List<Predicate<AnalysisFinding>> declared =
        frontends.stream()
            .map(
                support ->
                    support.suppression()
                        .project(
                            units.stream()
                                .filter(unit -> unit.language() == support.language())
                                .toList()
                        )
            )
            .toList();
    return findings.stream()
        .filter(finding -> declared.stream().noneMatch(hides -> hides.test(finding)))
        .toList();
  }

  /**
   * Analyzes the units on analysis threads. With several threads the work is split by unit. With
   * one thread it stays rule by rule over trees that live until the run ends, as before #585: file
   * by file, the collector of the native binary has to free the trees of each file from its old
   * generation, and a cold check of this repository took 472 s instead of 336 s
   * (docs/performance/cold-analysis.md).
   */
  private List<RuleRunCollector> analyzed(final List<SourceUnit> units, final UnitRuns runs) {
    if (limit.threads() == SERIAL) {
      return limit.map(List.of(units), runs::ruleByRule);
    }
    return limit.map(units, runs::fileByFile);
  }

  /**
   * Returns the taint summaries of the files of a run for {@code rules}, which the cache key of a
   * unit reads instead of the text of the files around it.
   */
  public FileTaintSummaries fileSummaries(
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules,
      final DependencySnapshot snapshot
  ) {
    return new FileTaintSummaries(
        supportByLanguage(frontends),
        PreparedRule.all(rules, supportByLanguage(frontends), matcher, new RuleRunCollector()),
        snapshot
    );
  }

  /** Returns the limit of the threads that analyze units. */
  public WorkLimit limit() {
    return limit;
  }

  /**
   * Runs the whole-project rules among {@code rules} once over all of {@code units}. A project rule
   * is a fact about several files, so it runs after the per-unit rules and finds nothing there.
   */
  public List<AnalysisFinding> runProject(
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules
  ) {
    return runProject(units, frontends, rules, ProjectFiles.empty());
  }

  /**
   * Like {@link #runProject(List, List, List)}, and gives each project check the manifest files of
   * the project. A match at the path of a manifest file is a finding at that path, line and column.
   */
  public List<AnalysisFinding> runProject(
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules,
      final ProjectFiles files
  ) {
    final Map<AnalysisLanguage, FrontendSupport> support = supportByLanguage(frontends);
    final RuleRunCollector collector = new RuleRunCollector();
    final UnitTrees trees = new UnitTrees(support, Map.of());
    final List<PreparedRule> prepared = PreparedRule.all(rules, support, matcher, collector);
    final List<AnalysisFinding> findings = new ArrayList<>();
    for (final PreparedRule rule : prepared) {
      rule.rule()
          .filter(CompiledRule::isProject)
          .filter(
              compiled ->
                  !ProjectCheckScope.coveredByAnother(compiled.definition(), prepared, support)
          )
          .ifPresent(
              compiled ->
                  findings.addAll(
                      ProjectCheckScope.findings(
                          compiled,
                          ProjectCheckScope.parsedTrees(
                              ProjectCheckScope.reads(rule, compiled.definition(), support),
                              units,
                              trees,
                              collector
                          ),
                          files
                      )
                  )
          );
    }
    return List.copyOf(findings);
  }

  /**
   * The whole-project checks among {@code rules} that {@link #runProject} runs, each with the
   * languages of the units it reads. Running one scope with {@code List.of(scope.rule())} gives
   * what {@link #runProject} gives for that rule among all.
   */
  public List<ProjectScope> projectScopes(
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules
  ) {
    final Map<AnalysisLanguage, FrontendSupport> support = supportByLanguage(frontends);
    final List<PreparedRule> prepared =
        PreparedRule.all(rules, support, matcher, new RuleRunCollector());
    return prepared.stream()
        .flatMap(
            rule -> rule.rule().stream()
                .filter(CompiledRule::isProject)
                .filter(
                    compiled -> !ProjectCheckScope.coveredByAnother(
                        compiled.definition(),
                        prepared,
                        support
                    )
                )
                .map(
                    compiled -> new ProjectScope(
                        compiled.definition(),
                        ProjectCheckScope.reads(rule, compiled.definition(), support)
                    )
                )
        )
        .toList();
  }

  private static Map<AnalysisLanguage, FrontendSupport> supportByLanguage(
      final List<FrontendSupport> frontends
  ) {
    return frontends.stream()
        .collect(Collectors.toMap(FrontendSupport::language, frontend -> frontend));
  }
}
