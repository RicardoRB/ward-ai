package dev.ward.application.gate;

import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import dev.ward.domain.config.GateConfiguration;
import dev.ward.domain.gate.Finding;
import dev.ward.domain.gate.GateResult;
import dev.ward.domain.project.BuildTool;
import dev.ward.domain.project.Framework;
import dev.ward.domain.project.Language;
import dev.ward.domain.project.Project;
import dev.ward.domain.project.TaskRunner;
import dev.ward.infrastructure.analysis.GateFrontends;
import dev.ward.infrastructure.process.ProcessCommandExecutor;
import dev.ward.infrastructure.rule.BundledRuleMatchers;
import dev.ward.infrastructure.rule.ClasspathRuleSource;
import dev.ward.infrastructure.rule.FileAnalysisCache;
import dev.ward.infrastructure.rule.FileSystemSourceUnits;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Runs one control-flow rule through the real frontends and the cache over a temp project. */
final class NoReturnHarness {
  private final Path root;
  private final String rule;
  private final Language language;
  private final BuildTool buildTool;

  NoReturnHarness(
      final Path root,
      final String rule,
      final Language language,
      final BuildTool buildTool
  ) {
    this.root = root;
    this.rule = rule;
    this.language = language;
    this.buildTool = buildTool;
  }

  void write(final String path, final String text) throws IOException {
    final Path file = root.resolve(path);
    Files.createDirectories(file.getParent());
    Files.writeString(file, text);
  }

  /** The {@code file:line} of each finding of the rule, sorted, after a cached run. */
  List<String> findings() {
    final GateResult result = gate().execute(project());
    return result.findings().items().stream().map(NoReturnHarness::place).sorted().toList();
  }

  private static String place(final Finding finding) {
    return finding.file() + ":" + finding.line();
  }

  private dev.ward.domain.gate.QualityGate gate() {
    final GateConfiguration check =
        new GateConfiguration(
            "structure",
            "ward",
            true,
            List.of(),
            Set.of(),
            null,
            null,
            null,
            null,
            List.of(rule),
            null,
            List.of(),
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            null,
            true,
            false
        );
    return AnalysisGates.create(check, ports());
  }

  private static AnalysisPorts ports() {
    return new AnalysisPorts(
        new ClasspathRuleSource(),
        BundledRuleMatchers.create(),
        new FileSystemSourceUnits(new ProcessCommandExecutor()),
        GateFrontends.create(new AntlrLanguageFrontend()),
        projectRoot -> new FileAnalysisCache(projectRoot.resolve(".ward/cache/analysis")),
        AnalysisCacheFixtures.codec(),
        "test",
        DependencyAdapters.none(),
        (unused, classpath) -> Map.of()
    );
  }

  private Project project() {
    return new Project(
        root,
        language,
        buildTool,
        Framework.NONE,
        false,
        root,
        Set.of(),
        null,
        TaskRunner.NONE,
        null
    );
  }
}
