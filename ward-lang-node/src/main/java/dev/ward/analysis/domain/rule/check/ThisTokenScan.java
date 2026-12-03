package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/**
 * Collects the {@code this} and {@code super} tokens that run before a {@code super()} call inside
 * one statement of a derived class constructor. The operands of a comma expression run in source
 * order, so the tokens after a {@code super()} operand are not early; every other node keeps the
 * conservative reading that any of its tokens may run first.
 */
final class ThisTokenScan {
  private static final String SEQUENCE = "expressionSequence";
  private static final String THIS = "this";
  private static final String SUPER = "super";
  private static final String ARGUMENTS = "arguments";

  private final Set<String> nestedScopes;
  private final Set<SyntaxNode> early;

  ThisTokenScan(final Set<String> nestedScopes, final Set<SyntaxNode> early) {
    this.nestedScopes = nestedScopes;
    this.early = early;
  }

  /**
   * Scans a node.
   *
   * @param node the node
   * @param called whether {@code super()} already ran before the node
   * @return whether {@code super()} has run after the node
   */
  boolean scan(final SyntaxNode node, final boolean called) {
    if (called) {
      return true;
    }
    if (nestedScopes.contains(node.kind())) {
      return !SuperCalls.in(List.of(node)).isEmpty();
    }
    if (node.children().isEmpty()) {
      collectLeaf(node);
      return false;
    }
    final boolean afterChildren =
        SEQUENCE.equals(node.kind()) ? inOrder(node) : anyChild(node);
    return afterChildren || SuperCalls.isCall(node);
  }

  private void collectLeaf(final SyntaxNode leaf) {
    final String text = LeafText.of(leaf);
    if (THIS.equals(text) || SUPER.equals(text)) {
      early.add(leaf);
    }
  }

  private boolean inOrder(final SyntaxNode node) {
    boolean called = false;
    for (final SyntaxNode child : node.children()) {
      called = scan(child, called);
    }
    return called;
  }

  private boolean anyChild(final SyntaxNode node) {
    final boolean call = node.children().stream().anyMatch(c -> ARGUMENTS.equals(c.kind()));
    boolean called = false;
    for (final SyntaxNode child : node.children()) {
      if (!(call && SUPER.equals(LeafText.of(child)))) {
        called |= scan(child, false);
      }
    }
    return called;
  }
}
