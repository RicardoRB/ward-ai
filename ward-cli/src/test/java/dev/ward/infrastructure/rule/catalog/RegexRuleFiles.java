package dev.ward.infrastructure.rule.catalog;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.stream.Stream;

/**
 * The rule TOMLs under {@code ward-*}{@code /src/main/resources/rules}. A file whose name contains
 * {@code semgrep} is counted and never opened (clean-room rule of AGENTS.md).
 *
 * @param files the rule files to read, in path order
 * @param skipped how many Semgrep-derived files were left out by name
 */
record RegexRuleFiles(List<Path> files, int skipped) {
  private static final String MODULE_PREFIX = "ward-";
  private static final String RULES = "src/main/resources/rules";
  private static final String FORBIDDEN = "semgrep";

  RegexRuleFiles {
    files = List.copyOf(files);
  }

  /** Lists the rule files of every module under {@code root}. */
  static RegexRuleFiles under(final Path root) throws IOException {
    final List<Path> modules;
    try (Stream<Path> list = Files.list(root)) {
      modules =
          list.filter(path -> path.getFileName().toString().startsWith(MODULE_PREFIX)).toList();
    }
    final List<Path> files = new ArrayList<>();
    int skipped = 0;
    for (final Path module : modules) {
      final Path rules = module.resolve(RULES);
      if (Files.isDirectory(rules)) {
        final List<Path> toml = tomlFiles(rules);
        skipped += (int)toml.stream().filter(RegexRuleFiles::forbidden).count();
        toml.stream().filter(path -> !forbidden(path)).forEach(files::add);
      }
    }
    return new RegexRuleFiles(files, skipped);
  }

  private static List<Path> tomlFiles(final Path rules) throws IOException {
    try (Stream<Path> walk = Files.walk(rules)) {
      return walk.sorted().filter(path -> path.toString().endsWith(".toml")).toList();
    }
  }

  private static boolean forbidden(final Path path) {
    return path.toString().toLowerCase(Locale.ROOT).contains(FORBIDDEN);
  }
}
