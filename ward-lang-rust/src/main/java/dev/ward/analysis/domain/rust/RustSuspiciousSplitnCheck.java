package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.math.BigInteger;
import java.util.Optional;
import java.util.Set;

/**
 * Reports {@code splitn} and {@code rsplitn} called with a count of 0 or 1 on a string or a slice:
 * 0 yields nothing and 1 yields the whole input, so the call splits nothing. The count must be an
 * integer literal; a constant is not followed.
 */
public final class RustSuspiciousSplitnCheck extends RustTypesCheck {
  private static final Set<String> METHODS = Set.of("splitn", "rsplitn");
  private static final Set<String> TEXT = Set.of("str", "String");
  private static final int ARGUMENTS = 2;

  /** Creates the check with the message of each finding. */
  public RustSuspiciousSplitnCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> call = RustMethodCalls.of(node).filter(
        each -> METHODS.contains(each.name()) && each.args().size() == ARGUMENTS
    );
    if (call.isEmpty()) {
      return null;
    }
    final Optional<BigInteger> count = RustLiterals.value(call.get().args().get(0));
    final boolean splittable = facts.peeled(call.get().receiver()).filter(
        type -> TEXT.contains(type.name()) || RustTypes.isSequence(type)
    ).isPresent();
    return splittable && count.isPresent() && count.get().compareTo(BigInteger.ONE) <= 0
        ? node.span()
        : null;
  }
}
