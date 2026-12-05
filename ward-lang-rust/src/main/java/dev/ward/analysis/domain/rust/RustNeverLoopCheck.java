package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/**
 * Reports a {@code loop}, {@code while} or {@code for} whose body leaves on every path in its first
 * pass: a {@code break} or {@code return} reached through blocks, {@code if}/{@code else} chains
 * and {@code match} arms that all leave. A loop whose body holds a {@code continue} anywhere is
 * left alone, as is a path that ends in a macro such as {@code panic!} or in a nested loop. The
 * body is judged from the syntax, so a call that never returns is not seen as leaving.
 */
public final class RustNeverLoopCheck extends RustSyntaxCheck {
  private static final String LOOP = "loopExpression";
  private static final Set<String> WRAPPERS =
      Set.of(
          RustKinds.STATEMENT,
          "expressionStatement",
          RustKinds.WITH_BLOCK,
          RustKinds.MATCH_ARM_EXPRESSION
      );
  private static final String IF = "ifExpression";
  private static final String MATCH = "matchExpression";
  private static final String ARROW = "'=>'";

  /** Creates the check with the message of each finding. */
  public RustNeverLoopCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> LOOP.equals(node.kind()))
        .filter(RustNeverLoopCheck::neverLoops)
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean neverLoops(final SyntaxNode loop) {
    final List<SyntaxNode> parts = code(loop);
    final SyntaxNode body = body(parts.get(parts.size() - 1));
    return body != null
        && walk(body).noneMatch(node -> RustKinds.CONTINUE.equals(node.kind()))
        && leaves(body);
  }

  private static SyntaxNode body(final SyntaxNode loop) {
    final List<SyntaxNode> blocks = RustTrees.children(loop, RustKinds.BLOCK);
    return blocks.isEmpty() ? null : blocks.get(blocks.size() - 1);
  }

  /** Whether every path through {@code node} reaches a {@code break} or {@code return}. */
  private static boolean leaves(final SyntaxNode node) {
    final String kind = node.kind();
    if (RustKinds.BLOCK.equals(kind)) {
      return statements(node).stream().anyMatch(RustNeverLoopCheck::leaves);
    }
    if (IF.equals(kind)) {
      return ifLeaves(node);
    }
    if (MATCH.equals(kind)) {
      return matchLeaves(node);
    }
    if (RustKinds.EXPRESSION.equals(kind)) {
      return expressionLeaves(node);
    }
    return WRAPPERS.contains(kind) && code(node).stream().anyMatch(RustNeverLoopCheck::leaves);
  }

  private static List<SyntaxNode> statements(final SyntaxNode block) {
    final SyntaxNode statements = RustTrees.child(block, RustKinds.STATEMENTS);
    return statements == null ? List.of() : code(statements);
  }

  private static boolean expressionLeaves(final SyntaxNode expression) {
    final List<SyntaxNode> parts = code(expression);
    if (parts.isEmpty()) {
      return false;
    }
    final String first = parts.get(0).kind();
    if (RustKinds.RETURN.equals(first) || RustKinds.BREAK.equals(first)) {
      return true;
    }
    return parts.size() == 1 && leaves(parts.get(0));
  }

  private static boolean ifLeaves(final SyntaxNode branch) {
    final List<SyntaxNode> parts = code(branch);
    final int otherwise = indexOfElse(parts);
    return otherwise > 0
        && otherwise + 1 < parts.size()
        && leaves(RustTrees.child(branch, RustKinds.BLOCK))
        && leaves(parts.get(otherwise + 1));
  }

  private static int indexOfElse(final List<SyntaxNode> parts) {
    for (int index = 0; index < parts.size(); index++) {
      if (RustKinds.ELSE.equals(parts.get(index).kind())) {
        return index;
      }
    }
    return -1;
  }

  private static boolean matchLeaves(final SyntaxNode match) {
    final SyntaxNode arms = RustTrees.child(match, "matchArms");
    if (arms == null) {
      return false;
    }
    final List<SyntaxNode> parts = code(arms);
    boolean any = false;
    for (int index = 0; index + 1 < parts.size(); index++) {
      if (ARROW.equals(parts.get(index).kind())) {
        any = true;
        if (!leaves(parts.get(index + 1))) {
          return false;
        }
      }
    }
    return any;
  }
}
