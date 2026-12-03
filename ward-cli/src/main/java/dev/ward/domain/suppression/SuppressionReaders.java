package dev.ward.domain.suppression;

import dev.ward.domain.suppression.node.EslintSuppressionReader;
import java.util.List;

/**
 * The suppression readers Ward ships, one per tool it replaces. Add a reader here when a tool's
 * comments should be honored: shortcut, Python {@code # noqa}, Swift {@code swiftlint:disable},
 * Rust {@code #[allow(clippy::...)]} and the Java PMD comment have none yet.
 */
public final class SuppressionReaders {
  private SuppressionReaders() {}

  /** Returns the readers of the tools whose comments Ward honors. */
  public static List<SuppressionReader> bundled() {
    return List.of(new EslintSuppressionReader());
  }
}
