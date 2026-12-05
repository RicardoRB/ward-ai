package dev.ward.domain.suppression.node;

import dev.ward.domain.suppression.Suppression;
import java.util.List;

/** Reads source lines through the ESLint reader, as a TypeScript or a JavaScript file. */
final class EslintReads {
  private static final EslintSuppressionReader READER = new EslintSuppressionReader();

  private EslintReads() {}

  static List<Suppression> ts(final String... lines) {
    return READER.read("src/app.ts", String.join("\n", lines));
  }

  static List<Suppression> js(final String... lines) {
    return READER.read("src/app.js", String.join("\n", lines));
  }
}
