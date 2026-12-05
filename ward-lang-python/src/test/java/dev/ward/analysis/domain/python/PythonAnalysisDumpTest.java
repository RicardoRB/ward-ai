package dev.ward.analysis.domain.python;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.ControlFlowDump;
import dev.ward.analysis.domain.ir.ControlFlowGraph;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.scope.ScopeDump;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Set;
import java.util.logging.Logger;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * Writes the scope and control-flow dump of every Python file under the folders of
 * {@code -Dward.python.dump.in} (separated by the path separator) into
 * {@code -Dward.python.dump.out}, as {@code <folder>/<path>.scopes} and {@code .cfg}. The Rust
 * crate {@code ward-lang-python} compares its own dumps of the same files with these. Skipped
 * unless both properties are set.
 */
class PythonAnalysisDumpTest {
  private static final String IN = "ward.python.dump.in";
  private static final String OUT = "ward.python.dump.out";
  private static final String PYTHON = ".py";
  private static final Logger LOG = Logger.getLogger(PythonAnalysisDumpTest.class.getName());
  private static final AntlrLanguageFrontend FRONTEND = new AntlrLanguageFrontend();

  @Test
  void dumpScopesAndControlFlow() throws IOException {
    final String in = System.getProperty(IN);
    final String out = System.getProperty(OUT);
    assumeTrue(in != null && out != null, "set -D" + IN + " and -D" + OUT);
    int files = 0;
    for (final String folder : in.split(java.io.File.pathSeparator)) {
      final Path root = Path.of(folder);
      for (final Path file : sources(root)) {
        write(Path.of(out).resolve(root.getFileName() + "/" + root.relativize(file)), file);
        files++;
      }
    }
    LOG.log(java.util.logging.Level.INFO, "python dump: {0} files", files);
    assertThat(files).as("Python files under " + in).isPositive();
  }

  private static void write(final Path target, final Path file) throws IOException {
    final SourceUnit unit =
        new SourceUnit(file.toString(), AnalysisLanguage.PYTHON, Files.readString(file));
    final SyntaxNode tree = FRONTEND.parse(unit).tree();
    Files.createDirectories(target.getParent());
    Files.writeString(
        Path.of(target + ".scopes"),
        ScopeDump.of(new PythonScopes(environments -> Set.of()).analyze(unit, tree))
    );
    Files.writeString(Path.of(target + ".cfg"), flow(unit, tree));
  }

  private static String flow(final SourceUnit unit, final SyntaxNode tree) {
    final StringBuilder text = new StringBuilder();
    for (final ControlFlowGraph graph : new PythonControlFlow().lower(unit, tree).graphs()) {
      text.append(ControlFlowDump.render(graph));
    }
    return text.toString();
  }

  private static java.util.List<Path> sources(final Path root) throws IOException {
    try (Stream<Path> walk = Files.walk(root)) {
      return walk.filter(file -> file.toString().endsWith(PYTHON)).sorted().toList();
    }
  }
}
