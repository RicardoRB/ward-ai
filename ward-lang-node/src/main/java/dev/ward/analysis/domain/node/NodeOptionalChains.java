package dev.ward.analysis.domain.node;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;

/**
 * Reads the right side of {@code a?.b.c(d)} and of {@code a?.(d)}, which the grammar reads as one
 * expression: its leftmost name is a property, and what follows that name is read as usual.
 */
final class NodeOptionalChains {
  private static final int SINGLE = 1;
  private static final int TRIPLE = 3;
  private static final String OPTIONAL_CHAIN = "?.";
  private static final String EXPRESSION = "singleExpression";
  private static final Set<String> MEMBER_OPERATORS = Set.of(".", OPTIONAL_CHAIN);

  private final Consumer<SyntaxNode> visit;

  NodeOptionalChains(final Consumer<SyntaxNode> visit) {
    super();
    this.visit = visit;
  }

  /** Reads the expression after {@code ?.}, leaving its leftmost property name unread. */
  void tail(final SyntaxNode node) {
    final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
    if (parts.size() == SINGLE && NodeScopeNames.nameOf(node) != null) {
      return;
    }
    if (parts.isEmpty() || !EXPRESSION.equals(parts.get(0).kind())) {
      visit.accept(node);
      return;
    }
    tail(parts.get(0));
    rest(parts);
  }

  private void rest(final List<SyntaxNode> parts) {
    final boolean member =
        parts.size() == TRIPLE && MEMBER_OPERATORS.contains(NodeFlowSyntax.text(parts.get(1)));
    if (!member) {
      parts.stream().skip(1).forEach(visit);
    } else if (OPTIONAL_CHAIN.equals(NodeFlowSyntax.text(parts.get(1)))) {
      tail(parts.get(2));
    }
  }
}
