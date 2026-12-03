package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.stream.Collectors;

/**
 * Reports a shift ({@code <<}, {@code >>} or {@code >>>}) whose right operand is an unparenthesized
 * sum or difference, such as {@code x << 8 + y}. It reads the operator tokens of the syntax tree, so
 * the same characters inside a string or character literal are never a shift.
 */
public final class ShiftOfSumCheck implements RuleCheck {
  private static final String EXPRESSION = "expression";
  private static final Set<String> SHIFTS = Set.of("<<", ">>", ">>>");
  private static final Set<String> SUMS = Set.of("+", "-");
  private static final int BINARY_PARTS = 3;

  private final String message;

  /**
   * Creates the check.
   *
   * @param message the message reported at the shift; {@code {value}} is its text
   */
  public ShiftOfSumCheck(final String message) {
    this.message = Objects.requireNonNull(message, "message");
  }

  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    return SyntaxWalk.visits(root, Set.of(EXPRESSION)).stream()
        .map(SyntaxWalk.Visit::node)
        .filter(node -> operatorOf(node, SHIFTS) && operatorOf(rightOf(node), SUMS))
        .map(
            node -> CheckSupport.at(
                node.span(),
                CheckSupport.fill(message, SyntaxWalk.text(node), "")
            )
        )
        .toList();
  }

  private static SyntaxNode rightOf(final SyntaxNode node) {
    return node.children().get(node.children().size() - 1);
  }

  private static boolean operatorOf(final SyntaxNode node, final Set<String> operators) {
    final List<SyntaxNode> parts = node.children();
    return parts.size() >= BINARY_PARTS
        && EXPRESSION.equals(parts.get(0).kind())
        && EXPRESSION.equals(rightOf(node).kind())
        && operators.contains(
            parts.subList(1, parts.size() - 1).stream()
                .map(SyntaxWalk::text)
                .collect(Collectors.joining())
        );
  }
}
