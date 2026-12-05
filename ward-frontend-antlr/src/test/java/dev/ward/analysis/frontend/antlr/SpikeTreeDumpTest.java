package dev.ward.analysis.frontend.antlr;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.logging.Logger;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * Writes the syntax tree that rules see, one node per line, for every Python, Java, Swift, C#, Rust,
 * TypeScript and JavaScript file under the folders of {@code -Dward.spike.dump.in} (separated by the
 * path separator) into {@code -Dward.spike.dump.out}. The tree-sitter spike of the Rust migration
 * compares its own dump of the same files with these. Skipped unless both properties are set.
 */
class SpikeTreeDumpTest {
  private static final String IN = "ward.spike.dump.in";
  private static final String OUT = "ward.spike.dump.out";
  private static final String INDENT = "  ";
  private static final long NANOS_PER_MILLI = 1_000_000L;
  private static final Map<String, AnalysisLanguage> LANGUAGES =
      Map.of(
          ".py",
          AnalysisLanguage.PYTHON,
          ".java",
          AnalysisLanguage.JAVA,
          ".swift",
          AnalysisLanguage.SWIFT,
          ".cs",
          AnalysisLanguage.CSHARP,
          ".rs",
          AnalysisLanguage.RUST,
          ".ts",
          AnalysisLanguage.TYPESCRIPT,
          ".tsx",
          AnalysisLanguage.TYPESCRIPT,
          ".js",
          AnalysisLanguage.JAVASCRIPT,
          ".jsx",
          AnalysisLanguage.JAVASCRIPT
      );

  private static final Logger LOG = Logger.getLogger(SpikeTreeDumpTest.class.getName());

  private static final AntlrLanguageFrontend FRONTEND = new AntlrLanguageFrontend();

  @Test
  void dumpTrees() throws IOException {
    final String in = System.getProperty(IN);
    final String out = System.getProperty(OUT);
    assumeTrue(in != null && out != null, "set -D" + IN + " and -D" + OUT);
    final Path target = Path.of(out);
    long parseNanos = 0;
    int files = 0;
    for (final String folder : in.split(java.io.File.pathSeparator)) {
      final Path root = Path.of(folder);
      for (final Path file : sources(root)) {
        final long start = System.nanoTime();
        final SyntaxNode tree = FRONTEND.parse(unit(file)).tree();
        parseNanos += System.nanoTime() - start;
        files++;
        final Path dump = target.resolve(
            root.getFileName() + "/" + root.relativize(file) + ".tree"
        );
        Files.createDirectories(dump.getParent());
        Files.writeString(dump, dump(tree));
      }
    }
    LOG.info(
        String.format("spike dump: %d files, parse %d ms", files, parseNanos / NANOS_PER_MILLI)
    );
    assertThat(files).as("source files under " + in).isPositive();
  }

  private static List<Path> sources(final Path root) throws IOException {
    try (Stream<Path> walk = Files.walk(root)) {
      return walk.filter(file -> language(file) != null).sorted().toList();
    }
  }

  private static AnalysisLanguage language(final Path file) {
    final String name = file.getFileName().toString();
    final int dot = name.lastIndexOf('.');
    return dot < 0 ? null : LANGUAGES.get(name.substring(dot));
  }

  private static SourceUnit unit(final Path file) throws IOException {
    return new SourceUnit(file.toString(), language(file), Files.readString(file));
  }

  /** One line per node: indentation, kind and span as start line:column-end line:column. */
  static String dump(final SyntaxNode tree) {
    final StringBuilder text = new StringBuilder();
    append(tree, 0, text);
    return text.toString();
  }

  private static void append(final SyntaxNode node, final int depth, final StringBuilder text) {
    final Span span = node.span();
    text.append(INDENT.repeat(depth))
        .append(node.kind())
        .append(' ')
        .append(span.startLine())
        .append(':')
        .append(span.startColumn())
        .append('-')
        .append(span.endLine())
        .append(':')
        .append(span.endColumn())
        .append('\n');
    node.children().forEach(child -> append(child, depth + 1, text));
  }
}
