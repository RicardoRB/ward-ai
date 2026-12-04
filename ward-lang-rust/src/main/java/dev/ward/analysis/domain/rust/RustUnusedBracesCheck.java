package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports braces around a single plain expression where an expression is expected anyway: the
 * condition of an {@code if} or {@code while}, an argument of a call, and the value of a {@code
 * return} or {@code break}. A block with a statement, a comment or an attribute, a labelled or
 * {@code unsafe} block, and an inner expression that holds braces of its own, an assignment, a
 * range or a closure are left alone.
 */
public final class RustUnusedBracesCheck extends RustSyntaxCheck {
  private static final String CALL_PARAMS = "callParams";
  private static final int SINGLE = 1;
  private static final int BLOCK_PARTS = 3;
  private static final Set<String> CONDITIONS = Set.of("ifExpression", "predicateLoopExpression");
  private static final Set<String> VALUED = Set.of("'return'", "'break'");
  private static final Set<String> NOT_PLAIN =
      Set.of("{", "}", "=", "..", "..=", "|", "||", "compoundAssignOperator", "let");

  /** Creates the check with the message of each finding. */
  public RustUnusedBracesCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root).flatMap(RustUnusedBracesCheck::slots).filter(RustUnusedBracesCheck::braced)
        .map(slot -> RustTrees.find(slot, RustKinds.BLOCK).span())
        .toList();
  }

  /** The expressions of {@code node} that stand where braces are not needed. */
  private static Stream<SyntaxNode> slots(final SyntaxNode node) {
    if (CONDITIONS.contains(node.kind())) {
      return RustTrees.children(node, RustKinds.EXPRESSION).stream().limit(1);
    }
    if (CALL_PARAMS.equals(node.kind())) {
      return RustTrees.children(node, RustKinds.EXPRESSION).stream();
    }
    final boolean valued =
        RustKinds.EXPRESSION.equals(node.kind())
            && node.children().stream().anyMatch(child -> VALUED.contains(child.kind()));
    if (valued) {
      return node.children().stream().skip(1).filter(c -> RustKinds.EXPRESSION.equals(c.kind()));
    }
    return Stream.empty();
  }

  /** Whether {@code slot} is just a block of one plain expression. */
  private static boolean braced(final SyntaxNode slot) {
    if (slot.children().size() != SINGLE) {
      return false;
    }
    final SyntaxNode withBlock = slot.children().get(0);
    if (!RustKinds.WITH_BLOCK.equals(withBlock.kind()) || withBlock.children().size() != SINGLE) {
      return false;
    }
    final SyntaxNode block = withBlock.children().get(0);
    if (!RustKinds.BLOCK.equals(block.kind())) {
      return false;
    }
    final SyntaxNode statements = RustTrees.child(block, RustKinds.STATEMENTS);
    return block.children().size() == BLOCK_PARTS
        && statements != null
        && statements.children().size() == SINGLE
        && plain(statements.children().get(0));
  }

  private static boolean plain(final SyntaxNode inner) {
    return RustKinds.EXPRESSION.equals(inner.kind())
        && RustLeaves.of(inner).noneMatch(leaf -> NOT_PLAIN.contains(RustLeaves.text(leaf)))
        && RustSyntaxCheck.walk(inner).noneMatch(node -> NOT_PLAIN.contains(node.kind()));
  }
}
