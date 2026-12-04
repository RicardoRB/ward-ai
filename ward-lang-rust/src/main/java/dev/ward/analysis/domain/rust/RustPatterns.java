package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/** Small reads on the patterns and statements that bind names. */
final class RustPatterns {
  /** The kind of a pattern that is one plain name. */
  static final String IDENTIFIER_PATTERN = "identifierPattern";

  private static final Set<String> WRAPPERS =
      Set.of("pattern", "patternNoTopAlt", "patternWithoutRange");

  private RustPatterns() {}

  /** Whether {@code node} has a direct child token of kind {@code token}. */
  static boolean has(final SyntaxNode node, final String token) {
    return node.children().stream().anyMatch(child -> RustTrees.isToken(child, token));
  }

  /** The children of {@code node} other than {@code pattern} itself. */
  static List<SyntaxNode> others(final SyntaxNode node, final SyntaxNode pattern) {
    return node.children().stream().filter(
        child -> pattern == null || !child.span().equals(pattern.span())
            || !child.kind().equals(pattern.kind())
    ).toList();
  }

  /** The initializer expression of a {@code let} statement, or null. */
  static SyntaxNode initializer(final SyntaxNode let) {
    final List<SyntaxNode> parts = let.children();
    for (int index = 0; index + 1 < parts.size(); index++) {
      if (RustTrees.isToken(parts.get(index), RustKinds.EQUALS)) {
        final SyntaxNode next = parts.get(index + 1);
        return RustKinds.EXPRESSION.equals(next.kind()) ? next : null;
      }
    }
    return null;
  }

  /** The name node of a pattern that is one plain name, or null for any other pattern. */
  static SyntaxNode plainName(final SyntaxNode pattern) {
    SyntaxNode node = pattern;
    while (node != null && WRAPPERS.contains(node.kind()) && node.children().size() == 1) {
      node = node.children().get(0);
    }
    final boolean plain = node != null && IDENTIFIER_PATTERN.equals(node.kind())
        && !has(node, "'ref'") && !has(node, "'@'");
    return plain ? RustTrees.child(node, RustKinds.IDENTIFIER) : null;
  }
}
