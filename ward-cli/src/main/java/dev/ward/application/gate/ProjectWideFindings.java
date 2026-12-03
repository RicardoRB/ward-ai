package dev.ward.application.gate;

import dev.ward.analysis.application.rule.DependencySnapshot;
import dev.ward.analysis.application.rule.DuplicateCodeFindings;
import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.application.rule.ProjectScope;
import dev.ward.analysis.application.rule.RuleEngine;
import dev.ward.analysis.application.rule.UnusedDefinitionFindings;
import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.port.DependencySupport;
import dev.ward.analysis.domain.rule.DuplicateCodeRule;
import dev.ward.analysis.domain.rule.ProjectFiles;
import dev.ward.analysis.domain.rule.RuleDefinition;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * The findings that are facts about the whole run: the architecture, duplicate code, unused
 * definitions and the whole-project checks. They are computed after the per-file rules, over every
 * unit, and never stored per file. The duplicate-code rules and the project checks, which read the
 * text of every file of their languages, keep their result under a key of what they read, see
 * {@link ProjectWideKeys}: a run in which none of it changed parses no file for them. The
 * architecture and unused-definition rules read the cached summaries, not the files.
 */
final class ProjectWideFindings {
  private final RuleEngine engine;
  private final List<DependencySupport> dependencies;
  private final Consumer<String> progress;
  private final ProjectResults results;
  private final ProjectWideKeys keys;

  ProjectWideFindings(
      final RuleEngine engine,
      final List<DependencySupport> dependencies,
      final Consumer<String> progress,
      final ProjectResults results,
      final ProjectWideKeys keys
  ) {
    this.engine = engine;
    this.dependencies = List.copyOf(dependencies);
    this.progress = progress;
    this.results = results;
    this.keys = keys;
  }

  /** Returns the whole-run findings of {@code rules} over {@code units}. */
  List<AnalysisFinding> of(
      final List<RuleDefinition> rules,
      final DependencySnapshot snapshot,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final ProjectFiles files
  ) {
    final List<AnalysisFinding> findings =
        new ArrayList<>(ArchitectureRun.findings(rules, snapshot, units));
    findings.addAll(duplicates(rules, units, frontends));
    findings.addAll(
        UnusedDefinitionFindings.findings(rules, snapshot.summaries(), moduleOf(), files)
    );
    findings.addAll(checks(rules, units, frontends, files));
    return findings;
  }

  /** The findings of each duplicate-code rule, kept under a key of the files of its language. */
  private List<AnalysisFinding> duplicates(
      final List<RuleDefinition> rules,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends
  ) {
    final List<AnalysisFinding> found = new ArrayList<>();
    for (final RuleDefinition rule : rules) {
      if (DuplicateCodeRule.isDuplicateRule(rule)) {
        found.addAll(
            results.reuse(
                rule.id(),
                keys.duplicates(rule, rule.languages().iterator().next()),
                () -> DuplicateCodeFindings.findings(
                    List.of(rule),
                    units,
                    frontends,
                    engine.limit(),
                    progress
                )
            )
        );
      }
    }
    return found;
  }

  /** The findings of each project check, kept under a key of the files it reads. */
  private List<AnalysisFinding> checks(
      final List<RuleDefinition> rules,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final ProjectFiles files
  ) {
    final List<AnalysisFinding> found = new ArrayList<>();
    for (final ProjectScope scope : engine.projectScopes(frontends, rules)) {
      found.addAll(
          results.reuse(
              scope.rule().id(),
              keys.check(scope.rule(), scope.reads(), files),
              () -> engine.runProject(units, frontends, List.of(scope.rule()), files)
          )
      );
    }
    return found;
  }

  /**
   * The module of a file, as the first dependency adapter that knows the file's module names it.
   */
  private Function<String, Optional<String>> moduleOf() {
    return path ->
        dependencies.stream()
            .map(support -> support.resolver().moduleOf(path))
            .flatMap(Optional::stream)
            .findFirst();
  }
}
