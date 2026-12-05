package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;

/**
 * Reports {@code for x in it.next()} where {@code it} is an iterator: {@code next} returns an
 * {@code Option}, so the loop runs at most once. The receiver must be known to be an iterator, such
 * as the result of {@code iter()}, {@code chars()} or {@code lines()}.
 */
public final class RustIterNextLoopCheck extends RustTypesCheck {
  /** Creates the check with the message of each finding. */
  public RustIterNextLoopCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    if (!"iteratorLoopExpression".equals(node.kind())) {
      return null;
    }
    final SyntaxNode source = RustTrees.child(node, RustKinds.EXPRESSION);
    if (source == null) {
      return null;
    }
    final Optional<MethodCall> next = RustCallShapes.plainCall(source, "next");
    final boolean iterator = next.isPresent() && facts.peeled(next.get().receiver()).filter(
        type -> RustTypes.ITERATOR.equals(type.name())
    ).isPresent();
    return iterator ? source.span() : null;
  }
}
