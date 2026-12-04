package dev.ward.infrastructure.rule.catalog;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import java.io.BufferedWriter;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.logging.Logger;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;
import org.junit.jupiter.api.Test;
import org.tomlj.Toml;
import org.tomlj.TomlArray;
import org.tomlj.TomlTable;

/**
 * Dumps every regex of every rule TOML with the texts it sees on the rule's fixtures and the
 * positions {@code java.util.regex} finds, for the Rust replay in {@code crates/ward-regex-parity}
 * (#1038). Skipped unless {@code -Dward.regex.dump=<file>} is set.
 */
class RegexParityDumpTest {
  private static final Logger LOG = Logger.getLogger(RegexParityDumpTest.class.getName());
  private static final String PROPERTY = "ward.regex.dump";
  private static final String NAME_PLACEHOLDER = "%name%";
  private static final String NAME_SAMPLE = "foo";
  private static final String ANCHOR = "ward-lang-jvm";

  /** Patterns written and fields that are no Java regex. */
  private record Counts(int patterns, int notJava) {
    Counts plus(final Counts other) {
      return new Counts(patterns + other.patterns, notJava + other.notJava);
    }
  }

  @Test
  void dumpsEveryRegexWithTheTextsItSeesAndTheJavaMatchPositions() throws IOException {
    final String target = System.getProperty(PROPERTY);
    assumeTrue(target != null && !target.isBlank(), "set -D" + PROPERTY + "=<file> to dump");
    final Path root = repositoryRoot();
    final RegexRuleFiles rules = RegexRuleFiles.under(root);
    final RegexFixtureTexts texts =
        new RegexFixtureTexts(root, new RuleFixtureRunner().frontends());
    final Counts counts = dumpAll(rules, texts, Path.of(target));
    LOG.info(
        () ->
            "regex dump: files=" + rules.files().size() + " patterns=" + counts.patterns()
                + " not-java-regex=" + counts.notJava() + " skipped-semgrep-files="
                + rules.skipped()
    );
    assertThat(counts.patterns()).isPositive();
  }

  private static Counts dumpAll(
      final RegexRuleFiles rules,
      final RegexFixtureTexts texts,
      final Path target
  ) throws IOException {
    Counts counts = new Counts(0, 0);
    try (BufferedWriter out = Files.newBufferedWriter(target)) {
      for (final Path file : rules.files()) {
        counts = counts.plus(dumpFile(file, texts, out));
      }
    }
    return counts;
  }

  private static Counts dumpFile(
      final Path file,
      final RegexFixtureTexts texts,
      final BufferedWriter out
  ) throws IOException {
    final TomlArray rules = Toml.parse(Files.readString(file)).getArray("rules");
    Counts counts = new Counts(0, 0);
    for (int i = 0; rules != null && i < rules.size(); i++) {
      counts = counts.plus(dumpRule(rules.getTable(i), texts, out));
    }
    return counts;
  }

  private static Counts dumpRule(
      final TomlTable rule,
      final RegexFixtureTexts texts,
      final BufferedWriter out
  ) throws IOException {
    final String id = rule.getString("id");
    final Map<String, String> found = RegexPatternWalker.patternsOf(rule);
    if (found.isEmpty()) {
      return new Counts(0, 0);
    }
    final List<String> ruleTexts = texts.of(id);
    int patterns = 0;
    int notJava = 0;
    for (final Map.Entry<String, String> entry : found.entrySet()) {
      final String pattern = entry.getValue().replace(NAME_PLACEHOLDER, NAME_SAMPLE);
      if (dumpPattern(id, entry.getKey(), pattern, ruleTexts, out)) {
        patterns++;
      } else {
        notJava++;
      }
    }
    return new Counts(patterns, notJava);
  }

  /** Writes the pattern's line; returns false when the field is not a Java regex. */
  private static boolean dumpPattern(
      final String id,
      final String key,
      final String pattern,
      final List<String> texts,
      final BufferedWriter out
  ) throws IOException {
    try {
      out.write(RegexDumpJson.line(id, key, pattern, Pattern.compile(pattern), texts));
      return true;
    } catch (final PatternSyntaxException notARegex) {
      return false;
    }
  }

  private static Path repositoryRoot() {
    Path current = Path.of("").toAbsolutePath();
    while (current != null && !Files.isDirectory(current.resolve(ANCHOR))) {
      current = current.getParent();
    }
    if (current == null) {
      throw new UncheckedIOException(new IOException("repository root not found"));
    }
    return current;
  }
}
