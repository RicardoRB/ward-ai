package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;

/** Small questions about a {@link MethodCall} that several rules ask. */
final class RustCallShapes {
  private RustCallShapes() {}

  /** Whether the call is {@code name()} with no arguments and no generic arguments. */
  static boolean plain(final MethodCall call, final String name) {
    return name.equals(call.name()) && call.args().isEmpty() && !call.turbofish();
  }

  /** The call {@code receiver} makes when it is {@code name()} as {@link #plain} says. */
  static Optional<MethodCall> plainCall(final SyntaxNode receiver, final String name) {
    return RustMethodCalls.of(receiver).filter(call -> plain(call, name));
  }
}
