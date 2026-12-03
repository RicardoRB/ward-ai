package dev.ward.analysis.frontend.antlr;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import java.util.ArrayList;
import java.util.List;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import org.junit.jupiter.api.Test;

/** Per-file parse diagnostics stay below the level that {@code --verbose} shows. */
class ParseLogLevelTest {
  private static final String ROOT = "dev.ward";
  private static final int FILES = 5;

  @Test
  void parsingManyFilesWritesNoFineRecord() {
    assertThat(recordsAt(Level.FINE)).isEmpty();
  }

  @Test
  void theFinerLevelStillShowsParseRecordsForEveryFile() {
    assertThat(recordsAt(Level.FINER)).hasSizeGreaterThanOrEqualTo(FILES);
  }

  private static List<LogRecord> recordsAt(final Level level) {
    final Logger root = Logger.getLogger(ROOT);
    final Level before = root.getLevel();
    final List<LogRecord> records = new ArrayList<>();
    final Handler handler = new CollectingHandler(records);
    handler.setLevel(Level.ALL);
    root.setLevel(level);
    root.addHandler(handler);
    try {
      parseFiles();
    } finally {
      root.removeHandler(handler);
      root.setLevel(before);
    }
    return records;
  }

  private static void parseFiles() {
    final AntlrLanguageFrontend frontend = new AntlrLanguageFrontend();
    for (int i = 0; i < FILES; i++) {
      frontend.parse(unit(i));
    }
  }

  private static SourceUnit unit(final int index) {
    return new SourceUnit("A" + index + ".java", AnalysisLanguage.JAVA, "class A {}");
  }

  private static final class CollectingHandler extends Handler {
    private final List<LogRecord> records;

    CollectingHandler(final List<LogRecord> records) {
      super();
      this.records = records;
    }

    @Override
    public void publish(final LogRecord record) {
      records.add(record);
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
