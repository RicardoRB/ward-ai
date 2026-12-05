package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.CallTarget;
import java.util.List;
import java.util.Map;

/** The {@link CallTarget} of a method call or a call of a path expression. */
final class RustCallTargets {
  private static final int MIN_KIDS = 3;

  private RustCallTargets() {}

  /** The target of the call {@code node}, or null when it is no call or it does not resolve. */
  static CallTarget of(
      final SyntaxNode node,
      final RustInference.Site site,
      final RustCalls calls
  ) {
    final List<SyntaxNode> kids = node.children();
    if (kids.size() < MIN_KIDS || !RustKinds.EXPRESSION.equals(kids.get(0).kind())) {
      return null;
    }
    final RustCalls.Resolved resolved = resolve(kids, site, calls);
    return resolved == null
        ? null
        : new CallTarget(
            resolved.declaring(),
            resolved.name(),
            List.of(),
            resolved.returns(),
            resolved.isStatic(),
            false,
            List.of(),
            List.of(),
            List.of(),
            List.of(),
            List.of(),
            List.of(),
            null,
            Map.of(),
            Map.of(),
            null
        );
  }

  private static RustCalls.Resolved resolve(
      final List<SyntaxNode> kids,
      final RustInference.Site site,
      final RustCalls calls
  ) {
    final String second = kids.get(1).kind();
    if (RustKinds.DOT.equals(second) && RustKinds.PATH_EXPR_SEGMENT.equals(kids.get(2).kind())) {
      return calls.resolveMethod(kids, site);
    }
    return RustKinds.PAREN.equals(second) ? calls.resolveCall(kids, site) : null;
  }
}
