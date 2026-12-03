package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * Reads a comparison of a length with an index, such as {@code value.length() < cut}, and says
 * which receiver and index it relates and in which branch the length is below the index.
 */
final class LengthGuards {
  private static final String LENGTH_CALL = ".length()";
  private static final String IDENTIFIER = "IDENTIFIER";
  private static final int COMPARISON_PARTS = 3;
  private static final Set<String> OPERATORS = Set.of("<", "<=", ">", ">=");
  private static final Set<String> STEPS = Set.of("++", "--");
  private static final Set<String> ASSIGNMENTS =
      Set.of("=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=");

  private LengthGuards() {}

  /**
   * A length that is below an index in one branch of a test.
   *
   * @param receiver the text of the receiver whose length is compared
   * @param index the text of the index
   * @param strict whether the length is strictly below the index, not only at most the index
   * @param inThen whether the length is below the index when the test is true, not when it is false
   */
  record Bound(String receiver, String index, boolean strict, boolean inThen) {}

  /** Reads {@code comparison}, a {@code length OP index} or {@code index OP length} test. */
  static Optional<Bound> bound(final SyntaxNode comparison, final SyntaxNode method) {
    final List<SyntaxNode> parts = comparison.children();
    final String operator = parts.size() == COMPARISON_PARTS ? SyntaxWalk.text(parts.get(1)) : "";
    if (!OPERATORS.contains(operator)) {
      return Optional.empty();
    }
    final Optional<String> left = receiver(parts.get(0), method);
    if (left.isPresent()) {
      return Optional.of(of(left.get(), parts.get(2), operator));
    }
    return receiver(parts.get(2), method).map(r -> of(r, parts.get(0), flipped(operator)));
  }

  private static Bound of(final String receiver, final SyntaxNode index, final String operator) {
    final boolean below = "<".equals(operator) || "<=".equals(operator);
    final boolean strict = "<".equals(operator) || ">=".equals(operator);
    return new Bound(receiver, SyntaxWalk.text(index), strict, below);
  }

  private static String flipped(final String operator) {
    return switch (operator) {
      case "<" -> ">";
      case "<=" -> ">=";
      case ">" -> "<";
      default -> "<=";
    };
  }

  /** Returns the receiver of a {@code receiver.length()} call or of a local that holds one. */
  private static Optional<String> receiver(final SyntaxNode side, final SyntaxNode method) {
    final String text = SyntaxWalk.text(side);
    final Optional<String> called = lengthOf(text);
    return called.isPresent() || !plain(text) ? called : heldLength(text, method);
  }

  private static Optional<String> lengthOf(final String text) {
    return Optional.of(text)
        .filter(value -> value.endsWith(LENGTH_CALL))
        .map(value -> value.substring(0, value.length() - LENGTH_CALL.length()))
        .filter(LengthGuards::plain);
  }

  /** Tells whether the text is a chain of names, so that reading it twice has no effect. */
  static boolean plain(final String text) {
    return !text.isEmpty()
        && text.chars().allMatch(c -> Character.isJavaIdentifierPart(c) || c == '.');
  }

  private static Optional<String> heldLength(final String name, final SyntaxNode method) {
    final String declared = name + "=";
    final List<String> declarators =
        SyntaxWalk.descendants(method).stream()
            .filter(node -> "variableDeclarator".equals(node.kind()))
            .map(SyntaxWalk::text)
            .filter(text -> text.startsWith(declared))
            .toList();
    // The declaration is the one write of the local, so it still holds the length.
    if (declarators.size() != 1 || changes(method, Set.of(name)) != 1) {
      return Optional.empty();
    }
    return lengthOf(declarators.get(0).substring(declared.length()));
  }

  /** Tells whether a name of {@code names} is assigned or stepped below {@code node}. */
  static boolean assigned(final SyntaxNode node, final Set<String> names) {
    return changes(node, names) > 0;
  }

  private static long changes(final SyntaxNode node, final Set<String> names) {
    final List<SyntaxNode> leaves = SyntaxWalk.leaves(node);
    return java.util.stream.IntStream.range(0, leaves.size())
        .filter(index -> IDENTIFIER.equals(leaves.get(index).kind()))
        .filter(index -> names.contains(SyntaxWalk.text(leaves.get(index))))
        .filter(index -> writes(leaves, index))
        .count();
  }

  private static boolean writes(final List<SyntaxNode> leaves, final int index) {
    final boolean after =
        index + 1 < leaves.size()
            && (ASSIGNMENTS.contains(SyntaxWalk.text(leaves.get(index + 1)))
                || STEPS.contains(SyntaxWalk.text(leaves.get(index + 1))));
    return after || index > 0 && STEPS.contains(SyntaxWalk.text(leaves.get(index - 1)));
  }
}
