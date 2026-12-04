package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;
import java.util.Set;

/**
 * Reports {@code s.bytes().count()} where {@code s} is a {@code str} or a {@code String}: {@code
 * s.len()} is the same number without walking the bytes. The receiver type must be stated by the
 * source.
 */
public final class RustBytesCountToLenCheck extends RustTypesCheck {
  private static final Set<String> TEXT = Set.of("str", "String");

  /** Creates the check with the message of each finding. */
  public RustBytesCountToLenCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> count = RustMethodCalls.of(node).filter(
        call -> RustCallShapes.plain(call, "count")
    );
    final Optional<MethodCall> bytes = count.flatMap(
        call -> RustCallShapes.plainCall(call.receiver(), "bytes")
    );
    final boolean text = bytes.isPresent() && facts.peeled(bytes.get().receiver()).filter(
        type -> TEXT.contains(type.name())
    ).isPresent();
    return text ? node.span() : null;
  }
}
