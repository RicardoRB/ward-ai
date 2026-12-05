package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/**
 * Reports an element of an array literal that reads as {@code a} on one line and {@code -b},
 * {@code *b} or {@code &b} glued to its operand on the next: a comma is probably missing, and the
 * two elements were parsed as one subtraction, product or bit-and. A binary operator that starts a
 * continuation line with a space after it, as a formatter writes it, is not reported, nor is an
 * element of a {@code vec!} or other macro, which the syntax does not parse.
 */
public final class RustMissingCommaCheck extends RustSyntaxCheck {
  private static final Set<String> AMBIGUOUS = Set.of("'-'", "'*'", "'&'");
  private static final int BINARY_PARTS = 3;
  private static final int OPERATOR = 1;
  private static final int RIGHT = 2;

  /** Creates the check with the message of each finding. */
  public RustMissingCommaCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> "arrayElements".equals(node.kind()))
        .flatMap(elements -> RustTrees.children(elements, RustKinds.EXPRESSION).stream())
        .filter(RustMissingCommaCheck::glued)
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean glued(final SyntaxNode element) {
    final List<SyntaxNode> parts = code(element);
    if (parts.size() != BINARY_PARTS || !AMBIGUOUS.contains(parts.get(OPERATOR).kind())) {
      return false;
    }
    final Span operator = parts.get(OPERATOR).span();
    return operator.startLine() > parts.get(0).span().endLine()
        && operator.endOffset() == parts.get(RIGHT).span().startOffset();
  }
}
