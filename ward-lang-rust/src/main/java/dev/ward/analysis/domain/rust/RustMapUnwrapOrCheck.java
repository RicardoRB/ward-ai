package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;

/**
 * Reports {@code o.map(f).unwrap_or(a)} and {@code o.map(f).unwrap_or_else(g)} on an {@code
 * Option} or a {@code Result}: {@code map_or} or {@code map_or_else} does it in one call. The type
 * of {@code o} must be stated by the source.
 */
public final class RustMapUnwrapOrCheck extends RustTypesCheck {
  /** Creates the check with the message of each finding. */
  public RustMapUnwrapOrCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> outer = RustMethodCalls.of(node).filter(
        call -> call.args().size() == 1 && !call.turbofish()
            && ("unwrap_or".equals(call.name()) || "unwrap_or_else".equals(call.name()))
    );
    final Optional<MethodCall> map = outer.flatMap(call -> RustMethodCalls.of(call.receiver()))
        .filter(call -> "map".equals(call.name()) && call.args().size() == 1);
    if (map.isEmpty()) {
      return null;
    }
    final boolean known = facts.peeled(map.get().receiver()).filter(
        type -> "Option".equals(type.name()) || "Result".equals(type.name())
    ).isPresent();
    return known ? node.span() : null;
  }
}
