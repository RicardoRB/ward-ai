package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.Set;

/** Small reads on the operands of a Rust expression that several resolvers share. */
final class RustOperands {
  private static final Set<String> NOT_NUMBERS = Set.of("bool", "char", "str");

  private RustOperands() {}

  /** Whether {@code type} is an integer or float primitive. */
  static boolean isNumber(final TypeRef type) {
    return type.primitive() && !NOT_NUMBERS.contains(type.name());
  }

  /** The type, or the placeholder {@code _} when it is null. */
  static TypeRef orUnknown(final TypeRef type) {
    return type == null ? RustTypes.unknown() : type;
  }

  /** The type without its leading references, or null when it is null. */
  static TypeRef peeled(final TypeRef type) {
    return type == null ? null : RustTypes.peel(type);
  }

  /** Whether the expression has a {@code ..} or {@code ..=} operator among its children. */
  static boolean isRange(final SyntaxNode node) {
    return node.children().stream().anyMatch(
        kid -> RustTrees.isToken(kid, RustKinds.RANGE) || RustTrees.isToken(kid, RustKinds.RANGE_TO)
    );
  }
}
