package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;

/**
 * Reports {@code OpenOptions::new().create(true)...open(p)} that neither truncates nor appends:
 * an existing file is opened and written from its start, which keeps the tail of a longer old
 * content. The chain must run from an {@code OpenOptions} value that the source states, up to the
 * {@code open} call; options set through a variable are not followed.
 */
public final class RustSuspiciousOpenOptionsCheck extends RustTypesCheck {
  private static final String TRUE = "true";

  /** Creates the check with the message of each finding. */
  public RustSuspiciousOpenOptionsCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> open = RustMethodCalls.of(node).filter(
        call -> "open".equals(call.name()) && call.args().size() == 1
    );
    final boolean options = open.isPresent() && facts.peeled(open.get().receiver()).filter(
        type -> "OpenOptions".equals(type.name())
    ).isPresent();
    return options ? reported(open.get()) : null;
  }

  private static Span reported(final MethodCall open) {
    MethodCall create = null;
    boolean settled = false;
    Optional<MethodCall> link = RustMethodCalls.of(open.receiver());
    while (link.isPresent()) {
      final MethodCall call = link.get();
      final boolean on = call.args().size() == 1 && TRUE.equals(RustTrees.text(call.args().get(0)));
      create = "create".equals(call.name()) && on ? call : create;
      settled |= "truncate".equals(call.name()) || "append".equals(call.name()) && on;
      link = RustMethodCalls.of(call.receiver());
    }
    return create != null && !settled ? create.nameSpan() : null;
  }
}
