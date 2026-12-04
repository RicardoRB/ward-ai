package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Reports a decimal integer literal that is an operand of {@code &}, {@code |} or {@code ^}, or of
 * their assigning forms, when the value is neither a single bit nor a run of ones: such a mask is
 * easier to read in hexadecimal or binary.
 */
public final class RustBitwiseOperandCheck extends RustSyntaxCheck {
  private static final String INTEGER = "INTEGER_LITERAL";
  private static final String EXPRESSION = "expression";
  private static final Set<String> OPERATORS = Set.of("&", "|", "^", "&=", "|=", "^=");
  private static final Pattern DECIMAL = Pattern.compile("[0-9][0-9_]*");
  private static final Pattern SUFFIX = Pattern.compile("[iu](?:8|16|32|64|128|size)$");
  private static final int OPERAND_PARTS = 3;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   */
  public RustBitwiseOperandCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    walk(root).filter(node -> EXPRESSION.equals(node.kind())).forEach(
        node -> operands(node, found)
    );
    return found;
  }

  private static void operands(final SyntaxNode expression, final List<Span> found) {
    final List<SyntaxNode> parts = code(expression);
    if (parts.size() != OPERAND_PARTS || !OPERATORS.contains(RustTrees.text(parts.get(1)))) {
      return;
    }
    for (final SyntaxNode side : List.of(parts.get(0), parts.get(2))) {
      final SyntaxNode literal = literal(side);
      if (literal != null && notMask(RustTrees.text(literal))) {
        found.add(literal.span());
      }
    }
  }

  /** The integer literal that is the whole of {@code operand}, or null. */
  private static SyntaxNode literal(final SyntaxNode operand) {
    final List<SyntaxNode> inner = code(operand);
    if (!EXPRESSION.equals(operand.kind()) || inner.size() != 1
        || !"literalExpression".equals(inner.get(0).kind())) {
      return null;
    }
    return RustTrees.leaf(inner.get(0), INTEGER);
  }

  private static boolean notMask(final String text) {
    final String digits = SUFFIX.matcher(text).replaceFirst("");
    if (!DECIMAL.matcher(digits).matches()) {
      return false;
    }
    final BigInteger value = new BigInteger(digits.replace("_", ""));
    final boolean bit = value.and(value.subtract(BigInteger.ONE)).signum() == 0;
    final boolean ones = value.and(value.add(BigInteger.ONE)).signum() == 0;
    return !bit && !ones;
  }
}
