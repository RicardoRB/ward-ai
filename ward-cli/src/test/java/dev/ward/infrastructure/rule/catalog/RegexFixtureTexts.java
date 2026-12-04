package dev.ward.infrastructure.rule.catalog;

import dev.ward.analysis.application.rule.FrontendSupport;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

/** The texts a rule's patterns can see on the rule's fixtures. */
final class RegexFixtureTexts {
  private static final String FIXTURES = "ward-cli/src/test/resources/rules";
  private static final String ID_PREFIX = "ward:";
  private static final String SECRETS = "secrets";
  private static final String VIOLATING = "violating";
  private static final String PASSING = "passing";
  private static final String KEEP_NEWLINE = "(?<=\\n)";
  private static final int MAX_TEXT = 6_000;

  private final Path root;
  private final List<FrontendSupport> frontends;

  RegexFixtureTexts(final Path root, final List<FrontendSupport> frontends) {
    this.root = root;
    this.frontends = List.copyOf(frontends);
  }

  /**
   * Returns the node texts, lines and, for a secret rule, whole files and lines with their
   * newline, of the {@code violating} and {@code passing} fixtures of rule {@code id}.
   */
  List<String> of(final String id) throws IOException {
    final String[] parts = id.substring(ID_PREFIX.length()).split("/", 2);
    final Path directory = root.resolve(FIXTURES).resolve(parts[0]).resolve(parts[1]);
    if (!Files.isDirectory(directory)) {
      return List.of();
    }
    final Set<String> texts = new LinkedHashSet<>();
    for (final Path fixture : fixtures(directory)) {
      addFixture(texts, parts[0], fixture);
    }
    return texts.stream().filter(text -> text.length() <= MAX_TEXT).toList();
  }

  private void addFixture(final Set<String> texts, final String prefix, final Path fixture)
      throws IOException {
    final String source = Files.readString(fixture);
    if (SECRETS.equals(prefix)) {
      // The secret scan matches line by line with the newline inside the region.
      texts.add(source);
      texts.addAll(List.of(source.split(KEEP_NEWLINE)));
    }
    source.lines().forEach(texts::add);
    RegexNodeTexts.addTo(texts, prefix, fixture, source, frontends);
  }

  private static List<Path> fixtures(final Path directory) throws IOException {
    try (Stream<Path> list = Files.list(directory)) {
      return list.filter(Files::isRegularFile)
          .filter(
              file -> {
                final String name = file.getFileName().toString();
                return name.startsWith(VIOLATING) || name.startsWith(PASSING);
              }
          )
          .sorted()
          .toList();
    }
  }
}
