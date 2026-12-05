package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.IntStream;
import java.util.stream.Stream;

/**
 * Reports the condition of an {@code else if} that an earlier condition of the same chain already
 * states, token for token: the branch can never run. A condition with a call or parentheses, a macro, a closure, a
 * block, an assignment, {@code ?} or {@code .await} is not compared, since evaluating it twice may
 * give two values, and neither is an {@code if let}.
 */
public final class RustIfsSameCondCheck extends RustSyntaxCheck {
  private static final String IF = "ifExpression";
  private static final Set<String> EFFECTS =
      Set.of(
          "'('",
          "macroInvocation",
          "closureExpression",
          RustKinds.BLOCK,
          RustKinds.EQUALS,
          RustKinds.QUESTION,
          RustKinds.AWAIT
      );

  /** Creates the check with the message of each finding. */
  public RustIfsSameCondCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return visit(root, false).toList();
  }

  /** The repeated conditions at and below {@code node}; an {@code else if} joins its chain. */
  private static Stream<Span> visit(final SyntaxNode node, final boolean continuation) {
    final boolean branch = IF.equals(node.kind());
    final Stream<Span> own = branch && !continuation ? repeated(node).stream() : Stream.empty();
    final List<SyntaxNode> parts = code(node);
    return Stream.concat(
        own,
        IntStream.range(0, parts.size())
            .boxed()
            .flatMap(
                index -> visit(
                    parts.get(index),
                    branch && index > 0 && RustKinds.ELSE.equals(parts.get(index - 1).kind())
                )
            )
    );
  }

  /** The conditions of the chain that starts at {@code first} that an earlier one repeats. */
  private static List<Span> repeated(final SyntaxNode first) {
    final List<Span> found = new ArrayList<>();
    final Set<String> seen = new HashSet<>();
    SyntaxNode branch = first;
    while (branch != null) {
      final SyntaxNode condition = RustTrees.child(branch, RustKinds.EXPRESSION);
      if (condition != null && comparable(condition) && !seen.add(RustTrees.text(condition))) {
        found.add(condition.span());
      }
      branch = RustTrees.child(branch, IF);
    }
    return found;
  }

  private static boolean comparable(final SyntaxNode condition) {
    return !RustKinds.LET.equals(code(condition).get(0).kind())
        && walk(condition).noneMatch(node -> EFFECTS.contains(node.kind()));
  }
}
