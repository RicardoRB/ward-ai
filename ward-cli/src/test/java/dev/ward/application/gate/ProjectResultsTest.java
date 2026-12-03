package dev.ward.application.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.AnalysisSeverity;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.ProjectFiles;
import dev.ward.analysis.domain.rule.RuleCapability;
import dev.ward.analysis.domain.rule.RuleDefinition;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

/** When a whole-project result is stored, reused and keyed again. */
class ProjectResultsTest {
  private static final String KEY = "key";
  private static final List<AnalysisFinding> FINDINGS =
      List.of(
          new AnalysisFinding(
              "ward:java/duplicate-code",
              AnalysisSeverity.WARNING,
              "duplicated",
              "A.java",
              1,
              1,
              null,
              List.of(),
              null,
              List.of()
          )
      );

  private final Map<String, String> entries = new HashMap<>();
  private final AtomicInteger computed = new AtomicInteger();

  private ProjectResults results(final boolean store) {
    return new ProjectResults(
        AnalysisCacheFixtures.memory(entries),
        AnalysisCacheFixtures.codec(),
        store,
        StageLog.quiet()
    );
  }

  private List<AnalysisFinding> compute() {
    computed.incrementAndGet();
    return FINDINGS;
  }

  @Test
  void aStoredResultIsReadAndNotComputedAgain() {
    results(true).reuse("rule", KEY, this::compute);

    assertThat(results(true).reuse("rule", KEY, this::compute)).isEqualTo(FINDINGS);
    assertThat(computed.get()).isEqualTo(1);
  }

  @Test
  void anIncompleteRunStoresNothing() {
    results(false).reuse("rule", KEY, this::compute);
    results(false).reuse("rule", KEY, this::compute);

    assertThat(entries).isEmpty();
    assertThat(computed.get()).isEqualTo(2);
  }

  @Test
  void aCorruptValueIsComputedAgainAndOverwritten() {
    entries.put(KEY, "{\"formatVersion\":");

    assertThat(results(true).reuse("rule", KEY, this::compute)).isEqualTo(FINDINGS);
    assertThat(results(true).reuse("rule", KEY, this::compute)).isEqualTo(FINDINGS);
    assertThat(computed.get()).isEqualTo(1);
  }

  private static RuleDefinition rule(final String body) {
    return new RuleDefinition(
        "ward:java/duplicate-code",
        AnalysisLanguage.JAVA,
        RuleCapability.SYNTAX,
        AnalysisSeverity.WARNING,
        body
    );
  }

  private static SourceUnit unit(
      final String path,
      final AnalysisLanguage language,
      final String text
  ) {
    return new SourceUnit(path, language, text);
  }

  @Test
  void theKeyChangesWithTheTextOfAFileTheRuleReadsAndNotWithAnotherLanguage() {
    final SourceUnit java = unit("A.java", AnalysisLanguage.JAVA, "class A {}");
    final SourceUnit python = unit("a.py", AnalysisLanguage.PYTHON, "x = 1");
    final String base =
        new ProjectWideKeys("v1", List.of(java, python)).duplicates(
            rule("a"),
            AnalysisLanguage.JAVA
        );

    assertThat(
        new ProjectWideKeys("v1", List.of(python, java)).duplicates(
            rule("a"),
            AnalysisLanguage.JAVA
        )
    ).isEqualTo(base);
    assertThat(
        new ProjectWideKeys("v1", List.of(java, unit("a.py", AnalysisLanguage.PYTHON, "x = 2")))
            .duplicates(rule("a"), AnalysisLanguage.JAVA)
    ).isEqualTo(base);
    assertThat(
        new ProjectWideKeys(
            "v1",
            List.of(unit("A.java", AnalysisLanguage.JAVA, "class B {}"), python)
        )
            .duplicates(rule("a"), AnalysisLanguage.JAVA)
    ).isNotEqualTo(base);
    assertThat(
        new ProjectWideKeys("v2", List.of(java, python)).duplicates(
            rule("a"),
            AnalysisLanguage.JAVA
        )
    ).isNotEqualTo(base);
    assertThat(
        new ProjectWideKeys("v1", List.of(java, python)).duplicates(
            rule("b"),
            AnalysisLanguage.JAVA
        )
    ).isNotEqualTo(base);
  }

  @Test
  void theKeyOfAProjectCheckChangesWithAManifestAndWithAPathOfTheProject() {
    final List<SourceUnit> units = List.of(unit("A.java", AnalysisLanguage.JAVA, "class A {}"));
    final ProjectWideKeys keys = new ProjectWideKeys("v1", units);
    final Set<AnalysisLanguage> reads = Set.of(AnalysisLanguage.JAVA);
    final String base = keys.check(rule("a"), reads, new ProjectFiles(Map.of("pom.xml", "<a/>")));

    assertThat(keys.check(rule("a"), reads, new ProjectFiles(Map.of("pom.xml", "<a/>"))))
        .isEqualTo(base);
    assertThat(keys.check(rule("a"), reads, new ProjectFiles(Map.of("pom.xml", "<b/>"))))
        .isNotEqualTo(base);
    assertThat(
        keys.check(rule("a"), reads, new ProjectFiles(Map.of("pom.xml", "<a/>"), Set.of("x.txt")))
    ).isNotEqualTo(base);
  }
}
