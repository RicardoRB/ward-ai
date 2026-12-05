package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;

/**
 * Reports a comparison whose operands are the unit value {@code ()}, such as {@code f() == g()}
 * where both return nothing: the result never depends on the operands. The type of the left
 * operand must be stated by the source. Comparisons inside {@code assert_eq!} are not read.
 */
public final class RustUnitCmpCheck extends RustTypesCheck {
  private static final int OPERANDS = 3;

  /** Creates the check with the message of each finding. */
  public RustUnitCmpCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final List<SyntaxNode> kids = node.children();
    if (!RustKinds.EXPRESSION.equals(node.kind()) || kids.size() != OPERANDS
        || !"comparisonOperator".equals(kids.get(1).kind())) {
      return null;
    }
    final boolean unit = facts.type(kids.get(0)).filter(
        type -> RustTypes.TUPLE.equals(type.name()) && type.arguments().isEmpty()
    ).isPresent();
    return unit ? node.span() : null;
  }
}
