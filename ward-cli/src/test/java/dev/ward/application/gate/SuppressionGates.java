package dev.ward.application.gate;

import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.rule.RuleCapability;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import dev.ward.domain.config.GateConfiguration;
import dev.ward.domain.gate.QualityGate;
import dev.ward.domain.project.BuildTool;
import dev.ward.domain.project.Framework;
import dev.ward.domain.project.Language;
import dev.ward.domain.project.Project;
import dev.ward.domain.project.TaskRunner;
import dev.ward.infrastructure.rule.BundledRuleMatchers;
import dev.ward.infrastructure.rule.ClasspathRuleSource;
import dev.ward.infrastructure.rule.FileAnalysisCache;
import dev.ward.infrastructure.rule.FileSystemSourceUnits;
import dev.ward.infrastructure.process.ProcessCommandExecutor;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** The {@code ward} gate with the bundled TypeScript and JavaScript rules, for suppression tests. */
final class SuppressionGates {
  private SuppressionGates() {}

  /** The gate that runs {@code rules}, honoring the project's suppressions when {@code honor}. */
  static QualityGate gate(final List<String> rules, final boolean honor) {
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
            rules,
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
            honor,
            false
        );
    return AnalysisGates.create(check, ports());
  }

  /** The project at {@code root}. */
  static Project project(final Path root) {
    return new Project(
        root,
        Language.TYPESCRIPT,
        BuildTool.NPM,
        Framework.NONE,
        false,
        root,
        Set.of(),
        null,
        TaskRunner.NONE,
        null
    );
  }

  static AnalysisPorts ports() {
    final Set<RuleCapability> syntax = Set.of(RuleCapability.SYNTAX);
    final AntlrLanguageFrontend frontend = new AntlrLanguageFrontend();
    return new AnalysisPorts(
        new ClasspathRuleSource(),
        BundledRuleMatchers.create(),
        new FileSystemSourceUnits(new ProcessCommandExecutor()),
        List.of(
            new FrontendSupport(AnalysisLanguage.TYPESCRIPT, frontend, syntax),
            new FrontendSupport(AnalysisLanguage.JAVASCRIPT, frontend, syntax)
        ),
        root -> new FileAnalysisCache(root.resolve(".ward/cache/analysis")),
        AnalysisCacheFixtures.codec(),
        "test",
        DependencyAdapters.none(),
        (unused, classpath) -> Map.of()
    );
  }
}
