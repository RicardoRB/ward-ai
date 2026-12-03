package dev.ward.infrastructure.dependency;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.domain.FakeCommandExecutor;
import dev.ward.domain.project.BuildTool;
import dev.ward.domain.project.Framework;
import dev.ward.domain.project.Language;
import dev.ward.domain.project.Project;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import org.junit.jupiter.api.Test;

class ToolRunsLoggingTest {
  private static final class Capture extends Handler {
    private final List<LogRecord> records = new ArrayList<>();

    @Override
    public void publish(final LogRecord record) {
      records.add(record);
    }

    @Override
    public void flush() {
      // Nothing is buffered.
    }

    @Override
    public void close() {
      // Nothing is held.
    }
  }

  @Test
  void startingABuildToolLogsTheToolAndTheDirectoryButNotTheArguments() {
    final Logger logger = Logger.getLogger(ToolRuns.class.getName());
    final Capture capture = new Capture();
    logger.addHandler(capture);
    try {
      final Project project =
          new Project(Path.of("/project"), Language.JAVA, BuildTool.GRADLE, Framework.NONE);
      ToolRuns.run(
          new FakeCommandExecutor(0, "", ""),
          project,
          List.of("gradle", "-Dtoken=secret-value", "wardDependencies")
      );
    } finally {
      logger.removeHandler(capture);
    }

    assertThat(capture.records).hasSize(1);
    final LogRecord record = capture.records.getFirst();
    assertThat(record.getLevel()).isEqualTo(Level.INFO);
    assertThat(record.getMessage())
        .contains("event=build-tool-start", "executable=gradle", "directory=")
        .doesNotContain("secret-value")
        .doesNotContain("wardDependencies");
  }
}
