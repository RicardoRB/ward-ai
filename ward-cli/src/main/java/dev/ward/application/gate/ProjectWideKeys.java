package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.ProjectFiles;
import dev.ward.analysis.domain.rule.RuleDefinition;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;

/**
 * The cache keys of the whole-project components of a run. A key hashes the engine version, the
 * rule with its options and what the component reads: the path and full text of every unit of the
 * languages it reads, and for a project check the manifest files and the paths of the project, in
 * path order. A change of any of them gives another key, so no result outlives its inputs.
 */
final class ProjectWideKeys {
  private final String engineVersion;
  private final List<SourceUnit> units;

  ProjectWideKeys(final String engineVersion, final List<SourceUnit> units) {
    this.engineVersion = engineVersion;
    this.units = units.stream().sorted(Comparator.comparing(SourceUnit::path)).toList();
  }

  /** The key of the duplicate-code rule over the units of its language. */
  String duplicates(final RuleDefinition rule, final AnalysisLanguage language) {
    return key("duplicate-code", rule, Set.of(language), List.of());
  }

  /** The key of a project check over the units of the languages it reads and the files. */
  String check(
      final RuleDefinition rule,
      final Set<AnalysisLanguage> reads,
      final ProjectFiles files
  ) {
    final List<String> manifests = new ArrayList<>();
    for (final String path : new TreeSet<>(files.paths())) {
      manifests.add(path);
      manifests.add(files.text(path).orElse(""));
    }
    manifests.add("existing");
    manifests.addAll(new TreeSet<>(files.existingPaths()));
    return key("project-check", rule, reads, manifests);
  }

  private String key(
      final String component,
      final RuleDefinition rule,
      final Set<AnalysisLanguage> reads,
      final List<String> files
  ) {
    final List<String> parts = new ArrayList<>();
    parts.add("project-wide");
    parts.add(component);
    parts.add(AnalysisCacheKey.ruleSet(engineVersion, List.of(rule)));
    for (final SourceUnit unit : units) {
      if (reads.contains(unit.language())) {
        parts.add(unit.path());
        parts.add(unit.text());
      }
    }
    parts.add("files");
    parts.addAll(files);
    return AnalysisCacheKey.digest(parts);
  }
}
