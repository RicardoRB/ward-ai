package dev.ward.analysis.application.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.RuleEngine;
import dev.ward.analysis.application.rule.RuleFileReader;
import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rule.RuleOptions;
import dev.ward.analysis.domain.rule.RuleRunResult;
import dev.ward.analysis.domain.rule.check.CheckedRule;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;
import org.tomlj.Toml;
import org.tomlj.TomlArray;
import org.tomlj.TomlParseResult;

/**
 * Runs the fixtures of every rule whose check this module provides through the real rule engine, so
 * that this module's own coverage counts the checks it owns. The fixtures stay with the catalog
 * contract in ward-cli: the violating fixture must report exactly the expected {@code line:column}
 * positions and the passing one nothing, with the rule's default options or those of the case.
 */
class RustFixturesTest {
  private static final Path FIXTURES =
      Path.of("..", "ward-cli", "src", "test", "resources", "rules");
  private static final String CHECK = "check";
  private static final String VIOLATING = "violating";

  /** A rule of this module that has fixtures, named by its id so that a failure names it. */
  record OwnedRule(RuleDefinition rule, Path directory) {
    @Override
    public String toString() {
      return rule.id();
    }
  }

  static Map<String, CheckFactory> factories() {
    final Map<String, CheckFactory> all = new LinkedHashMap<>();
    for (final CheckProvider provider : List.of(
        new RustCheckProvider(),
        new RustcCheckProvider(),
        new RustDocNameCheckProvider(),
        new RustManualCheckProvider()
    )) {
      all.putAll(provider.checks());
    }
    return all;
  }

  static Stream<OwnedRule> ownedRules() {
    final Map<String, CheckFactory> factories = factories();
    final List<OwnedRule> owned = new ArrayList<>();
    for (final String file : new RustRuleFiles().ruleFiles()) {
      for (final RuleDefinition rule : RuleFileReader.read(file)) {
        final String name = Toml.parse(rule.body()).getString(CHECK);
        final Path directory = FIXTURES.resolve(rule.id().substring("ward:".length()));
        if (name != null && factories.containsKey(name) && Files.isDirectory(directory)) {
          owned.add(new OwnedRule(rule, directory));
        }
      }
    }
    return owned.stream();
  }

  @Test
  void theModuleOwnsRulesWithFixtures() {
    assertThat(ownedRules()).isNotEmpty();
  }

  @ParameterizedTest(name = "{0}")
  @MethodSource("ownedRules")
  void violatingFixtureReportsExactlyTheExpectedPositionsAndPassingReportsNone(
      final OwnedRule owned
  ) throws IOException {
    final List<String> cases = new ArrayList<>();
    cases.add("");
    try (Stream<Path> files = Files.list(owned.directory())) {
      files
          .map(file -> file.getFileName().toString())
          .filter(file -> file.startsWith(VIOLATING + "-") && file.endsWith(".rs"))
          .map(file -> file.substring(VIOLATING.length() + 1, file.lastIndexOf('.')))
          .sorted()
          .forEach(cases::add);
    }
    for (final String caseName : cases) {
      checkCase(owned, caseName.isEmpty() ? "" : "-" + caseName);
    }
  }

  private static void checkCase(final OwnedRule owned, final String suffix) throws IOException {
    final RuleDefinition rule = RuleOptions.apply(owned.rule(), options(owned, suffix));
    final List<String> expected =
        Files.readAllLines(owned.directory().resolve("expected" + suffix + ".txt")).stream()
            .filter(line -> !line.isBlank())
            .toList();
    assertThat(run(rule, owned.directory().resolve(VIOLATING + suffix + ".rs")))
        .as("%s %s", owned, VIOLATING + suffix)
        .containsExactlyInAnyOrderElementsOf(expected);
    final Path passing = owned.directory().resolve("passing" + suffix + ".rs");
    if (Files.isRegularFile(passing)) {
      assertThat(run(rule, passing)).as("%s passing%s", owned, suffix).isEmpty();
    }
  }

  private static Map<String, Object> options(final OwnedRule owned, final String suffix)
      throws IOException {
    final Path file = owned.directory().resolve("options" + suffix + ".toml");
    final Map<String, Object> values = new LinkedHashMap<>();
    if (Files.isRegularFile(file)) {
      final TomlParseResult toml = Toml.parse(Files.readString(file, StandardCharsets.UTF_8));
      for (final String key : toml.keySet()) {
        final Object value = toml.get(key);
        values.put(key, value instanceof TomlArray array ? array.toList() : value);
      }
    }
    return values;
  }

  private static List<String> run(final RuleDefinition rule, final Path file) throws IOException {
    final Map<String, CheckFactory> factories = factories();
    final RuleEngine engine =
        new RuleEngine(
            definition -> {
              final TomlParseResult toml = Toml.parse(definition.body());
              return new CheckedRule(definition, factories.get(toml.getString(CHECK)).create(toml));
            }
        );
    final List<SourceUnit> units =
        List.of(
            new SourceUnit(
                unitName(file),
                AnalysisLanguage.RUST,
                Files.readString(file, StandardCharsets.UTF_8)
            )
        );
    final RuleRunResult result =
        engine.run(units, RustFixtureFrontends.forRule(rule), List.of(rule));
    assertThat(result.executionErrors()).as("execution errors of %s", rule.id()).isEmpty();
    assertThat(result.notRun()).as("rules not run: %s", rule.id()).isEmpty();
    final List<AnalysisFinding> all = new ArrayList<>(result.findings());
    all.addAll(engine.runProject(units, RustFixtureFrontends.forRule(rule), List.of(rule)));
    return all.stream()
        .filter(finding -> finding.ruleId().equals(rule.id()))
        .map(finding -> finding.line() + ":" + finding.column())
        .toList();
  }

  /**
   * The path the rule sees: the text of {@code filename-<fixture>.txt} or else {@code filename.txt}
   * beside the fixture, if any.
   */
  private static String unitName(final Path file) throws IOException {
    final String fixture = file.getFileName().toString();
    final Path own =
        file.resolveSibling("filename-" + fixture.substring(0, fixture.lastIndexOf('.')) + ".txt");
    final Path named = Files.isRegularFile(own) ? own : file.resolveSibling("filename.txt");
    return Files.isRegularFile(named)
        ? Files.readString(named, StandardCharsets.UTF_8).strip()
        : file.getFileName().toString();
  }
}
