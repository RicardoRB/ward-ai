package dev.ward.application.gate;

import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.application.rule.RuleEngine;
import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.port.AnalysisCache;
import dev.ward.analysis.domain.port.WorkLimit;
import dev.ward.analysis.domain.rule.ProjectFiles;
import dev.ward.analysis.domain.rule.RuleCapability;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.domain.gate.GateProgress;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.gate.QualityGate;
import dev.ward.domain.project.Project;
import dev.ward.domain.suppression.SuppressionReader;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Collectors;

/**
 * The {@code ward} gate: runs the selected analysis rules over the project's source units. Its
 * findings and execution errors become the gate result that the other gates report beside.
 */
public final class AnalysisGate implements QualityGate {
  private final String name;
  private final RuleSetup setup;
  private final AnalysisPorts ports;
  private final String javaClasspath;
  private final List<String> focus;
  private final RuleSuppressions suppressions;

  /** Creates the gate that runs {@code rules} through the adapters in {@code ports}. */
  public AnalysisGate(
      final String name,
      final List<RuleDefinition> rules,
      final AnalysisPorts ports
  ) {
    this(name, rules, ports, null);
  }

  /**
   * Creates the gate that runs {@code rules} through the adapters in {@code ports}, resolving Java
   * bindings with the classpath file {@code javaClasspath}, relative to the project root, or
   * without them when it is {@code null}.
   */
  public AnalysisGate(
      final String name,
      final List<RuleDefinition> rules,
      final AnalysisPorts ports,
      final String javaClasspath
  ) {
    this(name, rules, ports, javaClasspath, List.of());
  }

  /**
   * Creates the gate like the constructor without {@code focus}, and reports only the findings that
   * touch the root-relative changed paths in {@code focus}. An empty focus reports every finding.
   */
  public AnalysisGate(
      final String name,
      final List<RuleDefinition> rules,
      final AnalysisPorts ports,
      final String javaClasspath,
      final List<String> focus
  ) {
    this(name, (root, javaRelease) -> RuleSet.of(rules), ports, javaClasspath, focus);
  }

  /**
   * Creates the gate that chooses its rules with {@code setup} once the project root is known. A
   * set with problems ends the run with an execution error, and no rule runs.
   */
  public AnalysisGate(
      final String name,
      final RuleSetup setup,
      final AnalysisPorts ports,
      final String javaClasspath,
      final List<String> focus
  ) {
    this(name, setup, ports, javaClasspath, focus, new RuleSuppressions(List.of()));
  }

  private AnalysisGate(
      final String name,
      final RuleSetup setup,
      final AnalysisPorts ports,
      final String javaClasspath,
      final List<String> focus,
      final RuleSuppressions suppressions
  ) {
    this.name = name;
    this.setup = setup;
    this.ports = ports;
    this.javaClasspath = javaClasspath;
    this.focus = List.copyOf(focus);
    this.suppressions = suppressions;
  }

  /**
   * Returns this gate with the suppression comments that {@code readers} read honored: a finding
   * that a comment suppresses for its rule is listed apart and does not fail the gate. A gate
   * without readers honors none.
   */
  public AnalysisGate honoring(final List<SuppressionReader> readers) {
    return new AnalysisGate(
        name,
        setup,
        ports,
        javaClasspath,
        focus,
        new RuleSuppressions(readers)
    );
  }

  @Override
  public String name() {
    return name;
  }

  @Override
  public GateResult execute(final Project project) {
    return execute(project, GateProgress.NONE);
  }

  @Override
  public GateResult execute(final Project project, final GateProgress progress) {
    return execute(project, progress, WorkLimit.serial());
  }

  @Override
  public GateResult execute(
      final Project project,
      final GateProgress progress,
      final WorkLimit limit
  ) {
    final StageLog log = StageLog.forRun();
    log.watch();
    try {
      return run(project, progress, limit, log);
    } finally {
      log.finish();
    }
  }

  private GateResult run(
      final Project project,
      final GateProgress progress,
      final WorkLimit limit,
      final StageLog log
  ) {
    progress.step("loading rules");
    final long rulesStarted = System.nanoTime();
    final RuleSet set = setup.resolve(project.root(), JavaRelease.of(project));
    log.stage("loading rules", rulesStarted);
    if (!set.problems().isEmpty()) {
      return AnalysisGateResults.configurationError(name, set.problems());
    }
    final List<RuleDefinition> rules =
        set.rules().stream().filter(rule -> rule.capability() != RuleCapability.TEXT).toList();
    final Set<AnalysisLanguage> languages =
        ports.frontends().stream()
            .map(FrontendSupport::language)
            .collect(Collectors.toUnmodifiableSet());
    progress.step("reading sources");
    final long sourcesStarted = System.nanoTime();
    final List<SourceUnit> units = ports.sources().read(project.root(), languages);
    log.stage("reading sources", sourcesStarted);
    final AnalysisCache cache = ports.caches().open(project.root());
    final List<FrontendSupport> typed = ports.typedFrontends(project.root(), javaClasspath);
    final Set<String> manifests =
        typed.stream()
            .flatMap(frontend -> frontend.manifests().stream())
            .collect(Collectors.toUnmodifiableSet());
    final ProjectFiles files = ports.sources().manifests(project.root(), manifests);
    final List<FrontendSupport> frontends = ProjectScopes.of(typed, units, files);
    final UnitResultCache results =
        new UnitResultCache(
            new RuleEngine(ports.matcher(), limit, log.fileWork()),
            ports.codec(),
            ProjectScopes.version(ports.engineVersion(), frontends),
            ports
                .dependencies()
                .forProject(project.root(), units, Optional.ofNullable(javaClasspath)),
            progress
        ).logging(log);
    final UnitResultCache.CachedRun run = results.analyze(cache, units, frontends, rules, files);
    final RuleSuppressions.Split split =
        suppressions.split(name, focused(ExcludedFindings.drop(run, set), rules), units);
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
