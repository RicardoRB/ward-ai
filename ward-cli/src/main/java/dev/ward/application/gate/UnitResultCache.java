package dev.ward.application.gate;

import dev.ward.analysis.application.rule.DependencyAnalysis;
import dev.ward.analysis.application.rule.DependencySnapshot;
import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.application.rule.RuleEngine;
import dev.ward.analysis.application.rule.UnusedDefinitionFindings;
import dev.ward.analysis.domain.graph.DependencyGraph;
import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisFindingOrder;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.port.AnalysisCache;
import dev.ward.analysis.domain.port.DependencySupport;
import dev.ward.analysis.domain.rule.DuplicateCodeRule;
import dev.ward.analysis.domain.rule.GraphRules;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.gate.GateProgress;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Collectors;

/**
 * Runs the rules over the units whose results are not stored, and reuses the stored results of the
 * others. Only a run with no execution error and no rule that did not run is stored, so a stored
 * result always came from a complete analysis. Such a run also rewrites the reverse-dependency
 * index, so a missing or corrupt index is rebuilt.
 */
final class UnitResultCache {
  private final RuleEngine engine;
  private final AnalysisResultCodec codec;
  private final String engineVersion;
  private final List<DependencySupport> dependencies;
  private final GateProgress progress;
  private final StageLog log;

  /** Creates the partition that analyzes missing units with {@code engine}. */
  UnitResultCache(
      final RuleEngine engine,
      final AnalysisResultCodec codec,
      final String engineVersion,
      final List<DependencySupport> dependencies
  ) {
    this(engine, codec, engineVersion, dependencies, GateProgress.NONE);
  }

  /**
   * Like the constructor without {@code progress}, and tells it each phase of the analysis. The
   * files are summarized on as many threads as the limit of {@code engine} allows.
   */
  UnitResultCache(
      final RuleEngine engine,
      final AnalysisResultCodec codec,
      final String engineVersion,
      final List<DependencySupport> dependencies,
      final GateProgress progress
  ) {
    this.engine = engine;
    this.codec = codec;
    this.engineVersion = engineVersion;
    this.dependencies = List.copyOf(dependencies);
    this.progress = progress;
    this.log = StageLog.quiet();
  }

  private UnitResultCache(final UnitResultCache base, final StageLog stageLog) {
    this.log = stageLog;
    this.engine = base.engine;
    this.codec = base.codec;
    this.engineVersion = base.engineVersion;
    this.dependencies = base.dependencies;
    this.progress = base.progress;
  }

  /** Returns the same partition that tells {@code log} the duration of each stage. */
  UnitResultCache logging(final StageLog stageLog) {
    return new UnitResultCache(this, stageLog);
  }

  /** The findings of a run, in the stable report order, and the dependency graph it resolved. */
  record CachedRun(RuleRunResult result, DependencyGraph graph) {}

  /** Returns the findings of every unit, reused or analyzed, in the stable report order. */
  RuleRunResult run(
      final AnalysisCache cache,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules
  ) {
    return analyze(
        cache,
        units,
        frontends,
        rules,
        dev.ward.analysis.domain.rule.ProjectFiles.empty()
    )
        .result();
  }

  /** Like {@link #run}, and also returns the dependency graph of the whole run. */
  CachedRun analyze(
      final AnalysisCache cache,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules
  ) {
    return analyze(
        cache,
        units,
        frontends,
        rules,
        dev.ward.analysis.domain.rule.ProjectFiles.empty()
    );
  }

  /** Like {@link #analyze(AnalysisCache, List, List, List)}, and gives project checks the files. */
  CachedRun analyze(
      final AnalysisCache cache,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules,
      final dev.ward.analysis.domain.rule.ProjectFiles files
  ) {
    final List<RuleDefinition> unitRules =
        rules.stream()
            .filter(rule -> !GraphRules.isGraphRule(rule))
            .filter(rule -> !DuplicateCodeRule.isDuplicateRule(rule))
            .filter(rule -> !UnusedDefinitionFindings.isUnusedDefinitionRule(rule))
            .toList();
    progress.step("resolving dependencies");
    final DependencySnapshot snapshot = summarize(cache, units, frontends, rules);
    final long keysStarted = System.nanoTime();
    final UnitKeys unitKeys = unitKeys(cache, frontends, unitRules, snapshot);
    final List<String> unitKeyList = engine.limit().map(units, unitKeys::of);
    log.stage("unit keys", keysStarted);
    final Map<SourceUnit, String> keys = new LinkedHashMap<>();
    final List<AnalysisFinding> reused = new ArrayList<>();
    final List<SourceUnit> misses = new ArrayList<>();
    final long readStarted = System.nanoTime();
    for (int index = 0; index < units.size(); index++) {
      final SourceUnit unit = units.get(index);
      final String key = unitKeyList.get(index);
      keys.put(unit, key);
      final Optional<List<AnalysisFinding>> stored = read(cache, key);
      if (stored.isPresent()) {
        reused.addAll(stored.get());
      } else {
        misses.add(unit);
      }
    }
    log.stage("cache read", readStarted);
    progress.step(
        "analyzing "
            + misses.size()
            + " of "
            + units.size()
            + " files with "
            + unitRules.size()
            + " rules"
    );
    final long analysisStarted = System.nanoTime();
    final RuleRunResult analyzed = engine.run(misses, frontends, unitRules, snapshot);
    log.stage("analysis", analysisStarted);
    storeComplete(cache, keys, misses, analyzed, snapshot);
    progress.step("project-wide rules");
    final long projectStarted = System.nanoTime();
    final List<AnalysisFinding> wholeRunFindings =
        projectWide(cache, analyzed, units)
            .of(rules, snapshot, units, frontends, files);
    log.stage("project-wide rules", projectStarted);
    return new CachedRun(
        ArchitectureRun.withErrors(
            merged(reused, analyzed, wholeRunFindings, units, frontends),
            rules,
            snapshot,
            units
        ),
        snapshot.graph()
    );
  }

  private ProjectWideFindings projectWide(
      final AnalysisCache cache,
      final RuleRunResult analyzed,
      final List<SourceUnit> units
  ) {
    return new ProjectWideFindings(
        engine,
        dependencies,
        progress::step,
        new ProjectResults(
            cache,
            codec,
            analyzed.executionErrors().isEmpty() && analyzed.notRun().isEmpty(),
            log
        ),
        new ProjectWideKeys(engineVersion, units)
    );
  }

  private DependencySnapshot summarize(
      final AnalysisCache cache,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> rules
  ) {
    final long started = System.nanoTime();
    final DependencySnapshot snapshot =
        new DependencyAnalysis(frontends, dependencies, engine.limit(), log.fileWork())
            .analyze(
                units,
                new AnalysisSummaryCache(cache, codec, engineVersion),
                DependencyReads.summarized(rules)
            );
    log.stage("taint summaries", started);
    return snapshot;
  }

  private UnitKeys unitKeys(
      final AnalysisCache cache,
      final List<FrontendSupport> frontends,
      final List<RuleDefinition> unitRules,
      final DependencySnapshot snapshot
  ) {
    return new UnitKeys(
        engineVersion,
        unitRules,
        snapshot,
        new SummaryDigests(
            cache,
            engineVersion,
            new FlowDigests(cache, engineVersion, frontends),
            engine.fileSummaries(frontends, unitRules, snapshot)
        )
    );
  }

  private Optional<List<AnalysisFinding>> read(final AnalysisCache cache, final String key) {
    return cache.read(key).flatMap(value -> codec.decode(key, value));
  }

  /** Stores the results of a run only when it was complete, and rewrites the index. */
  private void storeComplete(
      final AnalysisCache cache,
      final Map<SourceUnit,
      String> keys,
      final List<SourceUnit> misses,
      final RuleRunResult analyzed,
      final DependencySnapshot snapshot
  ) {
    if (analyzed.executionErrors().isEmpty() && analyzed.notRun().isEmpty()) {
      final long writeStarted = System.nanoTime();
      store(cache, keys, misses, analyzed.findings());
      cache.write(AnalysisCacheKey.index(), codec.encodeIndex(snapshot.graph()));
      log.stage("cache write", writeStarted);
    }
  }

  private void store(
      final AnalysisCache cache,
      final Map<SourceUnit,
      String> keys,
      final List<SourceUnit> misses,
      final List<AnalysisFinding> analyzed
  ) {
    final Map<String, List<AnalysisFinding>> byFile =
        analyzed.stream().collect(Collectors.groupingBy(AnalysisFinding::file));
    for (final SourceUnit unit : misses) {
      final List<AnalysisFinding> findings = byFile.getOrDefault(unit.path(), List.of());
      final String key = keys.get(unit);
      cache.write(key, codec.encode(key, findings));
    }
  }

  private static RuleRunResult merged(
      final List<AnalysisFinding> reused,
      final RuleRunResult analyzed,
      final List<AnalysisFinding> graphFindings,
      final List<SourceUnit> units,
      final List<FrontendSupport> frontends
  ) {
    final List<AnalysisFinding> all = new ArrayList<>(reused);
    all.addAll(analyzed.findings());
    all.addAll(graphFindings);
    return new RuleRunResult(
        RuleEngine.withoutDeclared(AnalysisFindingOrder.sortedDistinct(all), units, frontends),
        analyzed.executionErrors(),
        analyzed.notRun()
    );
  }
}
