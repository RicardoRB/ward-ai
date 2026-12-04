package dev.ward.infrastructure.rule;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.domain.FakeCommandExecutor;
import dev.ward.domain.process.CommandResult;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import java.util.logging.SimpleFormatter;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class FileSystemSourceUnitsTest {
  private static final String APP_JS = "src/App.js";

  @TempDir Path root;

  private SourceTree tree() {
    return new SourceTree(root);
  }

  @Test
  void skipsJvmFilesUnderAMavenOrGradleResourceFolder() throws IOException {
    tree().write("src/main/java/A.java");
    tree().write("module/src/test/java/B.java");
    tree().write("module/src/test/resources/fixtures/Broken.java");
    tree().write("src/main/resources/C.kt");

    assertThat(tree().paths(Set.of(AnalysisLanguage.JAVA, AnalysisLanguage.KOTLIN)))
        .containsExactly("module/src/test/java/B.java", "src/main/java/A.java");
  }

  @Test
  void skipsASourceThatIsNotValidTextAndWarnsWithItsPath() throws IOException {
    tree().write(APP_JS);
    Files.write(root.resolve("src/Broken.js"), NonTextFixtures.shortPng());
    final List<String> warnings = new ArrayList<>();
    final Logger logger = Logger.getLogger(FileSystemSourceUnits.class.getName());
    final Handler handler = new Capture(warnings);
    logger.addHandler(handler);
    try {
      assertThat(tree().paths(Set.of(AnalysisLanguage.JAVASCRIPT))).containsExactly(APP_JS);
    } finally {
      logger.removeHandler(handler);
    }
    assertThat(warnings).hasSize(1);
    assertThat(warnings.get(0)).contains("src/Broken.js").doesNotContain(root.toString());
  }

  @Test
  void leavesMinifiedScriptsToTheGatesThatSkipVendoredCode() throws IOException {
    tree().write(APP_JS);
    tree().write("assets/private/dat.gui.min.js");
    tree().write("assets/lib.min.mjs");

    assertThat(tree().paths(Set.of(AnalysisLanguage.JAVASCRIPT)))
        .containsExactly("assets/lib.min.mjs", "assets/private/dat.gui.min.js", APP_JS);
  }

  @Test
  void keepsOtherLanguagesInAResourcesFolder() throws IOException {
    tree().write("src/pkg/resources/tool.py");

    assertThat(tree().paths(Set.of(AnalysisLanguage.PYTHON))).containsExactly(
        "src/pkg/resources/tool.py"
    );
  }

  @Test
  void skipsSourcesThatGitIgnores() throws IOException {
    tree().write(APP_JS);
    tree().write("coverage/lcov-report/index.js");
    final FakeCommandExecutor git =
        new FakeCommandExecutor(
            new CommandResult(
                0,
                "coverage/lcov-report/index.js\u0000",
                "",
                FakeCommandExecutor.DURATION,
                null
            )
        );

    assertThat(tree().paths(git, Set.of(AnalysisLanguage.JAVASCRIPT))).containsExactly(APP_JS);
  }

  @Test
  void skipsSourcesInAnIgnoredDirectory() throws IOException {
    tree().write(APP_JS);
    tree().write("coverage/lcov-report/index.js");
    final FakeCommandExecutor git =
        new FakeCommandExecutor(
            new CommandResult(0, "coverage/\u0000", "", FakeCommandExecutor.DURATION, null)
        );

    assertThat(tree().paths(git, Set.of(AnalysisLanguage.JAVASCRIPT))).containsExactly(APP_JS);
  }

  @Test
  void keepsEverySourceWhenGitFails() throws IOException {
    tree().write(APP_JS);
    final FakeCommandExecutor git = NonTextFixtures.notARepository();

    assertThat(tree().paths(git, Set.of(AnalysisLanguage.JAVASCRIPT))).containsExactly(APP_JS);
  }

  /** Collects the messages of the warnings it receives. */
  private static final class Capture extends Handler {
    private final List<String> messages;

    Capture(final List<String> messages) {
      super();
      this.messages = messages;
    }

    @Override
    public void publish(final LogRecord record) {
      if (record.getLevel().intValue() >= Level.WARNING.intValue()) {
        messages.add(new SimpleFormatter().formatMessage(record));
      }
    }

    @Override
    public void flush() {
      // nothing is buffered
    }

    @Override
    public void close() {
      // nothing is held
    }
  }
}
