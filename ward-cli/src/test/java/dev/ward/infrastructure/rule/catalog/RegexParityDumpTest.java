package dev.ward.infrastructure.rule.catalog;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.tomlj.Toml;
import org.tomlj.TomlArray;
import org.tomlj.TomlParseResult;
import org.tomlj.TomlTable;

/**
 * Dumps every regex of every rule TOML with the texts it sees on the rule's fixtures and the
 * positions {@code java.util.regex} finds, for the Rust replay in {@code crates/ward-regex-parity}
 * (#1038). Skipped unless {@code -Dward.regex.dump=<file>} is set. Files whose name contains
 * {@code semgrep} are counted and never opened (clean-room rule of AGENTS.md).
 */
class RegexParityDumpTest {
  private static final String PROPERTY = "ward.regex.dump";
  private static final String NAME_PLACEHOLDER = "%name%";
  private static final String NAME_SAMPLE = "foo";
  private static final int SETS = 5;
  private static final int FLUSH_AT = 4_000_000;
  private static final int MID = 2;
  private static final String[] INSERTS = {"\u00e9", "\u0663", "\r"};
  private static final int MAX_TEXT = 6_000;
  private static final int MAX_MATCHES = 100;
  private static final Set<String> REGEX_KEYS =
      Set.of(
          "call",
          "class-decorator",
          "class-has",
          "class-lacks",
          "members",
          "exempt",
          "exempt-attribute",
          "alias",
          "member-decorator",
          "annotation",
          "method",
          "types",
          "paths",
          "ignore-pattern",
          "regex",
          "regexes"
      );
  private static final List<String> REGEX_SUFFIXES =
      List.of("text", "pattern", "regexp", "format");

  @Test
  void dumpsEveryRegexWithTheTextsItSeesAndTheJavaMatchPositions() throws IOException {
    final String target = System.getProperty(PROPERTY);
    assumeTrue(target != null && !target.isBlank(), "set -D" + PROPERTY + "=<file> to dump");
    final Path root = repositoryRoot();
    final List<Path> files = new ArrayList<>();
    int skipped = 0;
    final List<Path> modules;
    try (Stream<Path> list = Files.list(root)) {
      modules = list.filter(path -> path.getFileName().toString().startsWith("ward-")).toList();
    }
    for (final Path module : modules) {
      final Path rules = module.resolve("src/main/resources/rules");
      if (!Files.isDirectory(rules)) {
        continue;
      }
      try (Stream<Path> walk = Files.walk(rules)) {
        for (final Path path : walk.sorted().toList()) {
          final String name = path.toString();
          if (!name.endsWith(".toml")) {
            continue;
          }
          if (name.toLowerCase(Locale.ROOT).contains("semgrep")) {
            skipped++;
            continue;
          }
          files.add(path);
        }
      }
    }
    final RuleFixtureRunner frontends = new RuleFixtureRunner();
    Files.deleteIfExists(Path.of(target));
    final StringBuilder out = new StringBuilder();
    int patterns = 0;
    int notJava = 0;
    for (final Path file : files) {
      final TomlParseResult toml = Toml.parse(Files.readString(file));
      final TomlArray rules = toml.getArray("rules");
      if (rules == null) {
        continue;
      }
      for (int i = 0; i < rules.size(); i++) {
        final TomlTable rule = rules.getTable(i);
        final String id = rule.getString("id");
        final Map<String, String> found = new LinkedHashMap<>();
        collect(rule, "", found);
        final String body = rule.getString("body");
        if (body != null) {
          collect(Toml.parse(body), "", found);
        }
        if (found.isEmpty()) {
          continue;
        }
        final List<String> texts = texts(root, id, frontends);
        for (final Map.Entry<String, String> entry : found.entrySet()) {
          final String pattern = entry.getValue().replace(NAME_PLACEHOLDER, NAME_SAMPLE);
          final Pattern compiled;
          try {
            compiled = Pattern.compile(pattern);
          } catch (final PatternSyntaxException notARegex) {
            notJava++;
            continue;
          }
          patterns++;
          out.append("{\"rule\":").append(quote(id)).append(",\"key\":")
              .append(quote(entry.getKey())).append(",\"pattern\":").append(quote(pattern))
              .append(",\"texts\":[");
          boolean first = true;
          for (int set = 0; set < SETS; set++) {
            for (final String text : texts) {
              out.append(first ? "" : ",").append(positions(compiled, variant(text, set), set));
              first = false;
            }
          }
          out.append("]}\n");
          if (out.length() > FLUSH_AT) {
            Files.writeString(
                Path.of(target),
                out,
                StandardCharsets.UTF_8,
                java.nio.file.StandardOpenOption.CREATE,
                java.nio.file.StandardOpenOption.APPEND
            );
            out.setLength(0);
          }
        }
      }
    }
    Files.writeString(
        Path.of(target),
        out,
        StandardCharsets.UTF_8,
        java.nio.file.StandardOpenOption.CREATE,
        java.nio.file.StandardOpenOption.APPEND
    );
    System.out.println(
        "regex dump: files=" + files.size() + " patterns=" + patterns + " not-java-regex="
            + notJava + " skipped-semgrep-files=" + skipped
    );
    assertThat(patterns).isPositive();
  }

  /** Collects string values of keys that hold a regex, as "path.key" -> pattern. */
  private static void collect(
      final TomlTable table,
      final String path,
      final Map<String,
      String> out
  ) {
    for (final String key : table.keySet()) {
      final Object value = table.get(List.of(key));
      final String name = path.isEmpty() ? key : path + "." + key;
      if (value instanceof TomlTable nested) {
        collect(nested, name, out);
      } else if (value instanceof TomlArray array) {
        for (int i = 0; i < array.size(); i++) {
          final Object element = array.get(i);
          if (element instanceof TomlTable nested) {
            collect(nested, name + "[" + i + "]", out);
          } else if (element instanceof String text && isRegexKey(key)) {
            out.put(name + "[" + i + "]", text);
          }
        }
      } else if (value instanceof String text && isRegexKey(key) && !"body".equals(key)) {
        out.put(name, text);
      }
    }
  }

  private static boolean isRegexKey(final String key) {
    return REGEX_KEYS.contains(key) || REGEX_SUFFIXES.stream().anyMatch(key::endsWith);
  }

  /** The texts a rule's patterns can see: node texts, lines and whole files of its fixtures. */
  private static List<String> texts(
      final Path root,
      final String id,
      final RuleFixtureRunner frontends
  ) throws IOException {
    final String[] parts = id.substring("ward:".length()).split("/", 2);
    final Path directory =
        root.resolve("ward-cli/src/test/resources/rules").resolve(parts[0]).resolve(parts[1]);
    final Set<String> texts = new LinkedHashSet<>();
    if (!Files.isDirectory(directory)) {
      return List.of();
    }
    final List<Path> fixtures;
    try (Stream<Path> list = Files.list(directory)) {
      fixtures =
          list.filter(Files::isRegularFile)
              .filter(
                  file ->
                      (file.getFileName().toString().startsWith("violating")
                          || file.getFileName().toString().startsWith("passing"))
              )
              .sorted()
              .toList();
    }
    for (final Path fixture : fixtures) {
      final String source = Files.readString(fixture);
      if ("secrets".equals(parts[0])) {
        // The secret scan matches line by line with the newline inside the region.
        texts.add(source);
        for (final String line : source.split("(?<=\\n)")) {
          texts.add(line);
        }
      }
      source.lines().forEach(texts::add);
      addNodeTexts(parts[0], fixture, source, frontends, texts);
    }
    return texts.stream().filter(text -> text.length() <= MAX_TEXT).toList();
  }

  private static void addNodeTexts(
      final String prefix,
      final Path fixture,
      final String source,
      final RuleFixtureRunner frontends,
      final Set<String> texts
  ) {
    final AnalysisLanguage language;
    try {
      language = AnalysisLanguage.valueOf(prefix.toUpperCase(Locale.ROOT));
    } catch (final IllegalArgumentException textRule) {
      return;
    }
    final String name = fixture.getFileName().toString();
    final String extension = name.substring(name.lastIndexOf('.'));
    final String unitName = extension.equals(".tsx") ? "fixture.tsx" : "fixture" + extension;
    try {
      final SyntaxNode tree =
          frontends.frontends().stream()
              .filter(candidate -> candidate.language() == language)
              .findFirst()
              .orElseThrow()
              .frontend()
              .parse(new SourceUnit(unitName, language, source))
              .tree();
      walk(tree, texts);
    } catch (final RuntimeException unparsable) {
      // A fixture the gate frontends cannot parse still gives its lines and whole text.
    }
  }

  private static void walk(final SyntaxNode node, final Set<String> texts) {
    final List<String> leaves = new ArrayList<>();
    leaves(node, leaves);
    texts.add(String.join("", leaves));
    texts.add(String.join(" ", leaves));
    node.children().forEach(child -> walk(child, texts));
  }

  private static void leaves(final SyntaxNode node, final List<String> out) {
    if (node.children().isEmpty()) {
      final String text = node.fields().get("text");
      if (text != null && !"comment".equals(node.kind())) {
        out.add(text);
      }
      return;
    }
    node.children().forEach(child -> leaves(child, out));
  }

  /** One text with its find() spans and full-match flag, in code point indices. */
  private static String positions(final Pattern pattern, final String text, final int set) {
    final StringBuilder spans = new StringBuilder();
    final Matcher matcher = pattern.matcher(text);
    int count = 0;
    while (count < MAX_MATCHES && matcher.find()) {
      spans.append(count == 0 ? "" : ",").append('[')
          .append(text.codePointCount(0, matcher.start())).append(',')
          .append(text.codePointCount(0, matcher.end())).append(']');
      count++;
    }
    return "{\"t\":" + quote(text) + ",\"find\":[" + spans + "],\"full\":"
        + pattern.matcher(text).matches() + ",\"set\":" + set + "}";
  }

  /**
   * Set 0 is the fixture text, set 1 appends a newline, and sets 2, 3 and 4 insert a non-ASCII
   * letter, a non-ASCII digit and a carriage return in the middle of the text.
   */
  private static String variant(final String text, final int set) {
    if (set == 0) {
      return text;
    }
    if (set == 1) {
      return text + "\n";
    }
    final int at = text.offsetByCodePoints(0, text.codePointCount(0, text.length()) / MID);
    return text.substring(0, at) + INSERTS[set - 2] + text.substring(at);
  }

  private static String quote(final String text) {
    final StringBuilder out = new StringBuilder("\"");
    text.codePoints().forEach(
        cp -> {
          switch (cp) {
            case '"' -> out.append("\\\"");
            case '\\' -> out.append("\\\\");
            case '\n' -> out.append("\\n");
            case '\r' -> out.append("\\r");
            case '\t' -> out.append("\\t");
            default -> {
              if (cp < 0x20 || (cp >= 0xD800 && cp <= 0xDFFF)) {
                out.append(String.format("\\u%04x", cp));
              } else {
                out.appendCodePoint(cp);
              }
            }
          }
        }
    );
    return out.append('"').toString();
  }

  private static Path repositoryRoot() {
    Path current = Path.of("").toAbsolutePath();
    while (current != null && !Files.isDirectory(current.resolve("ward-lang-jvm"))) {
      current = current.getParent();
    }
    if (current == null) {
      throw new UncheckedIOException(new IOException("repository root not found"));
    }
    return current;
  }
}
