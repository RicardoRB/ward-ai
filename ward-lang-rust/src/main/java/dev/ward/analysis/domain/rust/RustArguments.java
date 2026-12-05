package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;

/** The arguments of a call node. */
final class RustArguments {
  private RustArguments() {}

  /** The argument expressions of a call node {@code kids}. */
  static List<SyntaxNode> of(final List<SyntaxNode> kids) {
    for (final SyntaxNode kid : kids) {
      if (RustKinds.CALL_PARAMS.equals(kid.kind())) {
        return RustTrees.children(kid, RustKinds.EXPRESSION);
      }
    }
    return List.of();
  }

  /** The type of each argument, {@code _} for one that is unknown. */
  static List<TypeRef> types(
      final List<SyntaxNode> arguments,
      final RustInference inference,
      final RustInference.Site site
  ) {
    return arguments.stream().map(
        argument -> RustOperands.orUnknown(inference.type(argument, site))
    ).toList();
  }
}
