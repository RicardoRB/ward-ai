package dev.ward.analysis.frontend.antlr.format.kotlin;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import dev.ward.analysis.domain.format.FormatOptions;
import dev.ward.analysis.domain.format.FormatResult;
import dev.ward.analysis.domain.format.FormatSafety;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * Writes what the Kotlin formatter makes of every {@code .kt} and {@code .kts} file under the folders of {@code
 * -Dward.format.dump.in} (separated by the path separator) into {@code -Dward.format.dump.out}: one
 * file per source and option set, {@code <path>.<variant>} with the text a safe run gives (the
 * source itself when it is already formatted), or {@code <path>.<variant>.refused} with the reason
 * and the line. A source is read with {@code \n} line endings, as {@code ward format} does. The Rust
 * formatter of the migration compares its own output with these. Skipped
 * unless both properties are set.
 */
class KotlinFormatDumpTest {
  private static final String IN = "ward.format.dump.in";
  private static final String OUT = "ward.format.dump.out";
  private static final Map<String, Map<String, String>> VARIANTS =
      Map.of(
          "default",
          Map.of(
              "indent-width",
              "4",
              "indent-style",
              "space",
              "line-width",
              "100",
              "max-blank-lines",
              "1",
              "continuation-indent-size",
              "8"
          ),
          "narrow",
          Map.of(
              "indent-width",
              "2",
              "indent-style",
              "space",
              "line-width",
              "40",
              "max-blank-lines",
              "2",
              "continuation-indent-size",
              "4"
          ),
          "tabs",
          Map.of(
              "indent-width",
              "4",
              "indent-style",
              "tab",
              "line-width",
              "60",
              "max-blank-lines",
              "0",
              "continuation-indent-size",
              "4"
          )
      );

  @Test
  void dumpFormatting() throws IOException {
    final String in = System.getProperty(IN);
    final String out = System.getProperty(OUT);
    assumeTrue(in != null && out != null, "set -D" + IN + " and -D" + OUT);
    final FormatSafety safety = new FormatSafety(new KotlinFormatSyntax());
    final KotlinFormatter formatter = new KotlinFormatter();
    final Map<String, FormatOptions> options = new LinkedHashMap<>();
    VARIANTS.forEach((name, values) -> options.put(name, new FormatOptions(values)));
    int files = 0;
    for (final String folder : in.split(File.pathSeparator)) {
      final Path root = Path.of(folder);
      for (final Path file : sources(root)) {
        files++;
        final String source = Files.readString(file).replace("\r\n", "\n");
        for (final Map.Entry<String, FormatOptions> variant : options.entrySet()) {
          final FormatResult result = safety.formatSafely(formatter, variant.getValue(), source);
          write(target(Path.of(out), root, file, variant.getKey(), result), source, result);
        }
      }
    }
    assertThat(files).as("Kotlin files under " + in).isPositive();
  }

  private static Path target(
      final Path out,
      final Path root,
      final Path file,
      final String variant,
      final FormatResult result
  ) {
    final String name = root.getFileName() + "/" + root.relativize(file) + "." + variant;
    return out.resolve(result instanceof FormatResult.Refused ? name + ".refused" : name);
  }

  private static void write(final Path target, final String source, final FormatResult result)
      throws IOException {
    Files.createDirectories(target.getParent());
    if (result instanceof FormatResult.Refused refused) {
      Files.writeString(target, refused.reason() + "\n" + refused.line() + "\n");
    } else if (result instanceof FormatResult.Formatted formatted) {
      Files.writeString(target, formatted.text());
    } else {
      Files.writeString(target, source);
    }
  }

  private static boolean isKotlin(final Path file) {
    final String name = file.getFileName().toString();
    return name.endsWith(".kt") || name.endsWith(".kts");
  }

  private static List<Path> sources(final Path root) throws IOException {
    try (Stream<Path> walk = Files.walk(root)) {
      return walk.filter(KotlinFormatDumpTest::isKotlin).sorted().toList();
    }
  }
}
