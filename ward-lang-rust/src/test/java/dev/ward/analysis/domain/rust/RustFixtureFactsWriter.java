package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * Writes {@code <file>.types.json} beside the Rust fixtures of a rule, from the types that {@link
 * RustTypeFacts} finds in each file. It is a tool, not a check: it does nothing unless {@code
 * -Dward.rust.fixture.facts=<rule fixture folder>[,<folder>...]} is set. Read the written file
 * before you keep it: the facts of a fixture are what a rule may rely on, so one that the source
 * does not state must not be there.
 */
class RustFixtureFactsWriter {
  private static final String PROPERTY = "ward.rust.fixture.facts";

  @Test
  void writesTheFactsOfTheFixturesNamedByTheProperty() throws IOException {
    final String folders = System.getProperty(PROPERTY);
    int written = 0;
    if (folders == null || folders.isBlank()) {
      assertThat(written).isZero();
      return;
    }
    for (final String folder : folders.split(",")) {
      try (Stream<Path> files = Files.list(Path.of(folder.strip()))) {
        for (final Path file : files.filter(each -> each.toString().endsWith(".rs")).toList()) {
          Files.writeString(file.resolveSibling(file.getFileName() + ".types.json"), facts(file));
          written++;
        }
      }
    }
    assertThat(written).isPositive();
  }

  private static String facts(final Path file) {
    try {
      final String source = Files.readString(file);
      final SyntaxNode tree = RustScopeFixtures.tree(source);
      final List<SyntaxNode> expressions = RustTypeFixtures.expressions(tree);
      final UnitTypeFacts facts = RustTypeFixtures.facts(source, expressions);
      final Map<String, String> entries = new TreeMap<>();
      for (final SyntaxNode expression : expressions) {
        final Span span = expression.span();
        facts.typeOf(span).ifPresent(type -> entries.put(key(span), type(type)));
      }
      return entries.entrySet().stream()
          .map(entry -> "  \"" + entry.getKey() + "\": {\"type\": " + entry.getValue() + "}")
          .collect(Collectors.joining(",\n", "{\n", "\n}\n"));
    } catch (IOException unreadable) {
      throw new UncheckedIOException(unreadable);
    }
  }

  private static String key(final Span span) {
    return span.startLine() + ":" + span.startColumn() + "-" + span.endLine() + ":"
        + span.endColumn();
  }

  private static String type(final TypeRef type) {
    final String args = type.arguments().stream().map(RustFixtureFactsWriter::type)
        .collect(Collectors.joining(", "));
    return "{\"name\": \"" + type.name() + "\""
        + (type.arguments().isEmpty() ? "" : ", \"args\": [" + args + "]")
        + (type.primitive() ? ", \"primitive\": true" : "") + "}";
  }
}
