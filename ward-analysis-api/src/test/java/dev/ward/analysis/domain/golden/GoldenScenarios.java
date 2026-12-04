package dev.ward.analysis.domain.golden;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;

/** Reads a {@code .scenarios} file (`== name` then script lines) and renders the {@code .golden}. */
final class GoldenScenarios {
  private static final String HEADER = "== ";
  private static final String COMMENT = "#";

  private GoldenScenarios() {}

  static Map<String, List<String>> read(final Path file) throws IOException {
    final Map<String, List<String>> scenarios = new LinkedHashMap<>();
    List<String> current = null;
    for (final String line : Files.readAllLines(file)) {
      if (line.startsWith(HEADER)) {
        current = open(scenarios, line.substring(HEADER.length()));
      } else if (current != null && !line.isBlank() && !line.startsWith(COMMENT)) {
        current.add(line);
      }
    }
    return scenarios;
  }

  private static List<String> open(final Map<String, List<String>> scenarios, final String name) {
    final List<String> lines = new ArrayList<>();
    scenarios.put(name, lines);
    return lines;
  }

  /** Writes `== name` and the dump of every scenario, in file order. */
  static void write(
      final Path scenarios,
      final Path golden,
      final Function<List<String>,
      String> script
  ) throws IOException {
    final StringBuilder out = new StringBuilder();
    for (final Map.Entry<String, List<String>> entry : read(scenarios).entrySet()) {
      out.append(HEADER).append(entry.getKey()).append('\n').append(script.apply(entry.getValue()));
    }
    Files.writeString(golden, out.toString());
  }
}
