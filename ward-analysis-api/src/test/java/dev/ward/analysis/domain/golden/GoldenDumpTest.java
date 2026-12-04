package dev.ward.analysis.domain.golden;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;

/**
 * Writes the golden dumps that the Rust crate {@code ward-analysis-api} compares with. Skipped
 * unless {@code -Dward.golden.dir} names the folder with the {@code .scenarios} files
 * ({@code crates/ward-analysis-api/tests/golden}); each {@code <name>.golden} is written beside its
 * {@code <name>.scenarios}.
 */
class GoldenDumpTest {
  private static final String DIR = "ward.golden.dir";

  @Test
  void writesTheGoldenDumps() throws IOException {
    final String dir = System.getProperty(DIR);
    assumeTrue(dir != null, "set -D" + DIR);
    final Path folder = Path.of(dir);
    write(folder, "controlflow", ControlFlowScript::run);
    write(folder, "scopes", ScopeScript::run);
    write(folder, "order", OrderScript::run);
    assertThat(Files.exists(folder.resolve("scopes.golden"))).isTrue();
  }

  private static void write(
      final Path folder,
      final String name,
      final java.util.function.Function<java.util.List<String>,
      String> script
  ) throws IOException {
    GoldenScenarios.write(
        folder.resolve(name + ".scenarios"),
        folder.resolve(name + ".golden"),
        script
    );
  }
}
