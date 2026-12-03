package dev.ward.domain.suppression.node;

import dev.ward.domain.suppression.Suppression;
import dev.ward.domain.suppression.SuppressionReader;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * Reads ESLint's own comments in JavaScript and TypeScript files: {@code eslint-disable-next-line
 * <rules>}, {@code eslint-disable-line <rules>}, and {@code eslint-disable <rules>} up to {@code
 * eslint-enable}, each with an optional description after {@code --}. A comment that names no rule
 * is not honored, and a comment suppresses only the rules it names.
 */
public final class EslintSuppressionReader implements SuppressionReader {
  private static final Map<String, String> LANGUAGES =
      Map.ofEntries(
          Map.entry("js", "javascript"),
          Map.entry("jsx", "javascript"),
          Map.entry("mjs", "javascript"),
          Map.entry("cjs", "javascript"),
          Map.entry("ts", "typescript"),
          Map.entry("tsx", "typescript"),
          Map.entry("mts", "typescript"),
          Map.entry("cts", "typescript")
      );

  @Override
  public boolean reads(final String file) {
    return language(file).isPresent();
  }

  @Override
  public List<Suppression> read(final String file, final String text) {
    return language(file)
        .map(
            language ->
                new EslintDirectives(language, text.split("\n", -1).length)
                    .collect(JsComments.of(text))
        )
        .orElse(List.of());
  }

  private static Optional<String> language(final String file) {
    final int dot = file.lastIndexOf('.');
    return dot < 0
        ? Optional.empty()
        : Optional.ofNullable(LANGUAGES.get(file.substring(dot + 1)));
  }
}
