package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;

/** Reads the parts of the loops and blocks that the loop checks share. */
final class RustLoops {
  static final String FOR = "iteratorLoopExpression";
  static final String WHILE = "predicateLoopExpression";
  static final String LOOP = "infiniteLoopExpression";
  private static final String SEMICOLON = ";";

  /** The parts of a {@code for} loop: its pattern, the iterated expression and its body block. */
  record ForLoop(SyntaxNode node, SyntaxNode pattern, SyntaxNode iterable, SyntaxNode body) {}

  private RustLoops() {}

  /** The statements of a block: its statement nodes, and the tail expression if it has one. */
  static List<SyntaxNode> statements(final SyntaxNode block) {
    final SyntaxNode statements =
        block == null ? null : RustTrees.child(block, RustKinds.STATEMENTS);
    return statements == null ? List.of() : RustSyntaxCheck.code(statements);
  }

  /** The text of a statement without its closing semicolon. */
  static String text(final SyntaxNode statement) {
    final String text = RustTrees.text(statement);
    return text.endsWith(SEMICOLON) ? text.substring(0, text.length() - 1) : text;
  }

  /** The {@code for} loop that {@code statement} is, if it is exactly one. */
  static Optional<ForLoop> forLoop(final SyntaxNode statement) {
    final SyntaxNode loop = RustTrees.find(statement, FOR);
    if (loop == null || !RustTrees.text(loop).equals(text(statement))) {
      return Optional.empty();
    }
    return Optional.of(
        new ForLoop(
            loop,
            RustTrees.child(loop, RustKinds.PATTERN),
            RustTrees.child(loop, RustKinds.EXPRESSION),
            RustTrees.child(loop, RustKinds.BLOCK)
        )
    );
  }

  /** The nearest function around {@code target} in the tree of {@code root}, or null. */
  static SyntaxNode enclosingFunction(final SyntaxNode root, final SyntaxNode target) {
    return enclosing(root, target, null);
  }

  private static SyntaxNode enclosing(
      final SyntaxNode node,
      final SyntaxNode target,
      final SyntaxNode function
  ) {
    final SyntaxNode here = RustKinds.FUNCTION.equals(node.kind()) ? node : function;
    if (node == target) {
      return here;
    }
    for (final SyntaxNode child : node.children()) {
      final SyntaxNode found = enclosing(child, target, here);
      if (found != null) {
        return found;
      }
    }
    return null;
  }
}
