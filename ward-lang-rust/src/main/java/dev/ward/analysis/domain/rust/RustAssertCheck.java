package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Reports an assertion macro that carries no message: {@code assert!} with only its condition, or
 * {@code assert_eq!} and {@code assert_ne!} with only the two values, and their {@code debug_}
 * forms. An assertion in test code is left alone, as Clippy leaves it.
 */
public final class RustAssertCheck extends RustSyntaxCheck {
  /** The number of arguments that an assertion has without a message. */
  private static final Map<String, Integer> BARE = Map.of(
      "assert",
      1,
      "debug_assert",
      1,
      "assert_eq",
      2,
      "assert_ne",
      2,
      "debug_assert_eq",
      2,
      "debug_assert_ne",
      2
  );
  private static final Set<String> TEST_ATTRIBUTES = Set.of("#[test]", "#[cfg(test)]");
  private static final Set<String> INVOCATIONS = Set.of("macroInvocationSemi", "macroInvocation");
  private static final String EXPRESSION = "expression";
  private static final String TOKEN_TREE = "tokenTree";

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   */
  public RustAssertCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    visit(root, found);
    return found;
  }

  private void visit(final SyntaxNode node, final List<Span> found) {
    if (test(node)) {
      return;
    }
    if (INVOCATIONS.contains(node.kind()) && bare(node)) {
      found.add(node.span());
    }
    for (final SyntaxNode child : node.children()) {
      visit(child, found);
    }
  }

  private static boolean test(final SyntaxNode node) {
    return "item".equals(node.kind()) && node.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .map(RustTrees::text)
        .anyMatch(TEST_ATTRIBUTES::contains);
  }

  /** Whether the invocation is an assertion with exactly the arguments that need no message. */
  private static boolean bare(final SyntaxNode macro) {
    final SyntaxNode path = RustTrees.child(macro, "simplePath");
    if (path == null) {
      return false;
    }
    final List<SyntaxNode> segments = RustTrees.children(path, "simplePathSegment");
    final Integer count = BARE.get(RustTrees.text(segments.get(segments.size() - 1)));
    final SyntaxNode body = "macroInvocation".equals(macro.kind())
        ? RustTrees.child(macro, "delimTokenTree")
        : macro;
    return count != null && body != null && arguments(body) == count;
  }

  /** The number of expressions of the body, or -1 when it holds anything but expressions. */
  private static int arguments(final SyntaxNode body) {
    int count = 0;
    for (final SyntaxNode child : code(body)) {
      if (EXPRESSION.equals(child.kind())) {
        count++;
      } else if (TOKEN_TREE.equals(child.kind())) {
        return -1;
      }
    }
    return count;
  }
}
