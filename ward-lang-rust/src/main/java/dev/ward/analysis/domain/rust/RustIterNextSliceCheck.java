package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;

/**
 * Reports {@code s.iter().next()} where {@code s} is an array or a {@code Vec}: {@code
 * s.first()} says the same without an iterator. The receiver must be an array or a {@code Vec}
 * that the source states, as a value or a field: Clippy does not report a receiver that is itself a
 * reference. {@code iter_mut().next()} and iterators of other collections are left alone.
 */
public final class RustIterNextSliceCheck extends RustTypesCheck {
  /** Creates the check with the message of each finding. */
  public RustIterNextSliceCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> next = RustMethodCalls.of(node).filter(
        call -> RustCallShapes.plain(call, "next")
    );
    final Optional<MethodCall> iter = next.flatMap(
        call -> RustCallShapes.plainCall(call.receiver(), "iter")
    );
    final boolean sequence = iter.isPresent() && facts.type(iter.get().receiver()).filter(
        type -> RustTypes.ARRAY.equals(type.name()) || "Vec".equals(type.name())
    ).isPresent();
    return sequence ? node.span() : null;
  }
}
