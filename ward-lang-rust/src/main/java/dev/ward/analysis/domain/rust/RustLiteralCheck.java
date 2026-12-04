package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;

/**
 * The lints about how a number literal is written: its digit groups, its suffix, and whether its
 * decimal form hides a better hexadecimal one. The {@code lint} option names which one runs.
 */
public final class RustLiteralCheck extends RustSyntaxCheck {
  private static final String INTEGER = "INTEGER_LITERAL";
  private static final String FLOAT = "FLOAT_LITERAL";
  private static final String INCONSISTENT = "inconsistent-digit-grouping";
  private static final String LARGE = "large-digit-groups";
  private static final String UNUSUAL = "unusual-byte-groupings";
  private static final String DECIMAL = "decimal-literal-representation";
  private static final String SEPARATED = "separated-literal-suffix";
  private static final String LOSSY = "lossy-float-literal";
  private static final List<String> LINTS =
      List.of(INCONSISTENT, LARGE, UNUSUAL, DECIMAL, SEPARATED, LOSSY);
  private static final int DEFAULT_THRESHOLD = 16_384;

  private final String lint;
  private final int threshold;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @param threshold the smallest value that {@code decimal-literal-representation} looks at, or
   *     zero for Clippy's default
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustLiteralCheck(final String message, final String lint, final int threshold) {
    super(message);
    if (!LINTS.contains(lint)) {
      throw new IllegalArgumentException("unknown literal lint: " + lint);
    }
    this.lint = lint;
    this.threshold = threshold > 0 ? threshold : DEFAULT_THRESHOLD;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> INTEGER.equals(node.kind()) || FLOAT.equals(node.kind()))
        .filter(node -> reported(node.fields().getOrDefault("text", ""), FLOAT.equals(node.kind())))
        .map(SyntaxNode::span)
        .toList();
  }

  private boolean reported(final String text, final boolean floating) {
    final RustLiteralParts parts = RustLiteralParts.parse(text);
    return switch (lint) {
      case SEPARATED -> separated(text, parts);
      case DECIMAL -> !floating && RustLiteralValues.decimal(parts, threshold);
      case LOSSY -> floating && RustLiteralValues.lossy(parts);
      default -> RustLiteralGroups.warning(parts) == warningOf(lint);
    };
  }

  private static RustLiteralGroups.Warning warningOf(final String lint) {
    return switch (lint) {
      case INCONSISTENT -> RustLiteralGroups.Warning.INCONSISTENT;
      case LARGE -> RustLiteralGroups.Warning.LARGE;
      default -> RustLiteralGroups.Warning.UNUSUAL;
    };
  }

  private static boolean separated(final String text, final RustLiteralParts parts) {
    final int at = text.length() - parts.suffix().length() - 1;
    return !parts.suffix().isEmpty() && at > 0 && text.charAt(at) == '_';
  }
}
