package dev.ward.application.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.application.rule.RuleEngine;
import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.port.AnalysisCache;
import dev.ward.analysis.domain.port.LanguageFrontend;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import dev.ward.infrastructure.analysis.GateFrontends;
import dev.ward.infrastructure.rule.BundledRuleMatchers;
import dev.ward.infrastructure.rule.ClasspathRuleSource;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Collectors;
import org.junit.jupiter.api.Test;

/**
 * The whole-project stage of the {@code ward} gate reuses its stored results (#992): a second run
 * with nothing changed parses no file, a changed file recomputes what reads it, and a cached run
 * prints what a cold run prints.
 */
class ProjectWideCacheTest {
  private static final String DUPLICATES = "ward:java/duplicate-code";
  private static final String UNWRITTEN = "ward:java/uuf-unused-public-or-protected-field";
  private static final int COPIES = 3;
  private static final int BLOCK_LINES = 40;

  private final Map<String, String> entries = new HashMap<>();
  private final AnalysisCache cache = AnalysisCacheFixtures.memory(entries);
  private final AtomicInteger parses = new AtomicInteger();
  private final LanguageFrontend real = new AntlrLanguageFrontend();
  private final List<FrontendSupport> frontends =
      GateFrontends.create(
          unit -> {
            parses.incrementAndGet();
            return real.parse(unit);
          }
      );

  private static List<RuleDefinition> rules(final String duplicatesBody) {
    final List<RuleDefinition> rules = new ArrayList<>();
    for (final RuleDefinition rule : new ClasspathRuleSource().load().rules()) {
      if (rule.id().equals(UNWRITTEN)) {
        rules.add(rule);
      } else if (rule.id().equals(DUPLICATES)) {
        rules.add(
            new RuleDefinition(
                rule.id(),
                AnalysisLanguage.JAVA,
                rule.capability(),
                rule.severity(),
                duplicatesBody
            )
        );
      }
    }
    return rules;
  }

  private static List<SourceUnit> units(final String reader) {
    final StringBuilder block = new StringBuilder();
    for (int line = 0; line < BLOCK_LINES; line++) {
      block.append("    total += compute").append(line).append("(value);\n");
    }
    final List<SourceUnit> units = new ArrayList<>();
    for (int copy = 0; copy < COPIES; copy++) {
      units.add(
          new SourceUnit(
              "p/Copy" + copy + ".java",
              AnalysisLanguage.JAVA,
              "package p;\nclass Copy" + copy + " {\n  int run(int value) {\n    int total = 0;\n"
                  + block + "    return total;\n  }\n}\n"
          )
      );
    }
    units.add(
        new SourceUnit(
            "p/Check.java",
            AnalysisLanguage.JAVA,
            "final class Check {\n  private static final class Holder {\n    public int count;\n  }\n"
                + "\n  void test(Holder holder) {}\n}\n"
        )
    );
    units.add(new SourceUnit("p/Reader.java", AnalysisLanguage.JAVA, reader));
    return units;
  }

  private static String reader(final String note) {
    return "package p;\nclass Reader {\n  int size(String text) {\n"
        + "    return text.length();\n  }\n}\n" + note;
  }

  private RuleRunResult run(
      final AnalysisCache target,
      final List<SourceUnit> units,
      final List<RuleDefinition> rules
  ) {
    return new UnitResultCache(
        new RuleEngine(BundledRuleMatchers.create()),
        AnalysisCacheFixtures.codec(),
        "test",
        List.of()
    ).run(target, units, frontends, rules);
  }

  private static Set<String> ruleIds(final List<AnalysisFinding> findings) {
    return findings.stream().map(AnalysisFinding::ruleId).collect(Collectors.toSet());
  }

  @Test
  void aSecondRunWithNothingChangedParsesNoFileForTheProjectWideRules() {
    final List<SourceUnit> units = units(reader(""));
    final List<RuleDefinition> rules = rules("min-tokens = 50");
    final RuleRunResult cold = run(AnalysisCacheFixtures.NO_CACHE, units, rules);
    run(cache, units, rules);
    parses.set(0);

    final RuleRunResult second = run(cache, units, rules);

    assertThat(ruleIds(cold.findings())).contains(DUPLICATES, UNWRITTEN);
    assertThat(second.findings()).isEqualTo(cold.findings());
    assertThat(parses.get()).isZero();
  }

  @Test
  void aChangedFileRecomputesWhatReadsItAndGivesWhatAColdRunGives() {
    final List<RuleDefinition> rules = rules("min-tokens = 50");
    run(cache, units(reader("")), rules);
    final List<SourceUnit> edited = units(reader("// a note\n"));
    parses.set(0);

    final RuleRunResult cached = run(cache, edited, rules);

    assertThat(parses.get()).isPositive();
    assertThat(cached.findings())
        .isEqualTo(run(AnalysisCacheFixtures.NO_CACHE, edited, rules).findings());
  }

  @Test
  void aChangedRuleOptionComputesTheDuplicatesAgain() {
    final List<SourceUnit> units = units(reader(""));
    run(cache, units, rules("min-tokens = 50"));
    parses.set(0);

    final RuleRunResult changed = run(cache, units, rules("min-tokens = 100000"));

    assertThat(parses.get()).isPositive();
    assertThat(ruleIds(changed.findings())).doesNotContain(DUPLICATES).contains(UNWRITTEN);
  }

  @Test
  void aCorruptStoredResultIsComputedAgainAndTheFindingsAreTheSame() {
    final List<SourceUnit> units = units(reader(""));
    final List<RuleDefinition> rules = rules("min-tokens = 50");
    final RuleRunResult cold = run(cache, units, rules);
    entries.replaceAll((key, value) -> "{\"formatVersion\":");

    final RuleRunResult rebuilt = run(cache, units, rules);

    assertThat(rebuilt.findings()).isEqualTo(cold.findings());
  }
}
