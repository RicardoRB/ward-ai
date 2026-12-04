package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;

/**
 * Reads the shape of a method call {@code receiver.name(args)}, which the Rust syntax tree gives
 * as an {@code expression} node with the children {@code expression . segment ( params )}.
 */
public final class RustMethodCalls {
  private static final int MIN_KIDS = 5;

  /**
   * A method call.
   *
   * @param node the whole call expression
   * @param receiver the receiver expression
   * @param name the method name
   * @param nameSpan where the method name starts, which is where tools report a call
   * @param args the argument expressions
   * @param turbofish whether the method has generic arguments, as in {@code collect::<Vec<_>>()}
   */
  public record MethodCall(
      SyntaxNode node,
      SyntaxNode receiver,
      String name,
      Span nameSpan,
      List<SyntaxNode> args,
      boolean turbofish
  ) {
    /** Copies the arguments. */
    public MethodCall {
      args = List.copyOf(args);
    }
  }

  private RustMethodCalls() {}

  /** The method call that {@code node} is, or empty when it is any other node. */
  public static Optional<MethodCall> of(final SyntaxNode node) {
    final List<SyntaxNode> kids = node.children();
    if (!RustKinds.EXPRESSION.equals(node.kind()) || kids.size() < MIN_KIDS
        || !RustKinds.EXPRESSION.equals(kids.get(0).kind())
        || !RustTrees.isToken(kids.get(1), RustKinds.DOT)
        || !"pathExprSegment".equals(kids.get(2).kind())) {
      return Optional.empty();
    }
    final SyntaxNode segment = kids.get(2);
    return Optional.of(
        new MethodCall(
            node,
            kids.get(0),
            RustPaths.name(segment),
            segment.span(),
            RustCalls.arguments(kids),
            RustTrees.child(segment, RustKinds.GENERIC_ARGS) != null
        )
    );
  }
}
