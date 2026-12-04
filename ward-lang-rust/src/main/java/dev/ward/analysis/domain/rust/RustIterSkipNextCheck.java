package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;

/**
 * Reports {@code it.skip(n).next()} where {@code it} is an iterator: {@code it.nth(n)} says the
 * same. The receiver must be known to be an iterator, such as the result of {@code iter()} or
 * {@code chars()}.
 */
public final class RustIterSkipNextCheck extends RustTypesCheck {
  /** Creates the check with the message of each finding. */
  public RustIterSkipNextCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> next = RustMethodCalls.of(node).filter(
        call -> RustCallShapes.plain(call, "next")
    );
    final Optional<MethodCall> skip = next.flatMap(call -> RustMethodCalls.of(call.receiver()))
        .filter(call -> "skip".equals(call.name()) && call.args().size() == 1);
    final boolean iterator = skip.isPresent() && facts.peeled(skip.get().receiver()).filter(
        type -> RustTypes.ITERATOR.equals(type.name())
    ).isPresent();
    return iterator ? skip.get().node().children().get(1).span() : null;
  }
}
