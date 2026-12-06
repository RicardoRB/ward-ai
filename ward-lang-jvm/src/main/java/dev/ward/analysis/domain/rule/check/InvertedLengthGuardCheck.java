package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;

/**
 * Reports {@code substring(n)} and {@code charAt(n)} in the branch of an {@code if} or a
 * conditional expression that runs only when the receiver is shorter than {@code n}. The call
 * always throws. {@code substring(n)} is reported for a length strictly below {@code n}, because it
 * returns the empty string at the length; {@code charAt(n)} also for a length of at most {@code n}.
 * It reads receivers and indexes made of names only, and skips a branch that assigns one of them.
 */
public final class InvertedLengthGuardCheck implements RuleCheck {
  private static final String EXPRESSION = "expression";
  private static final String IF = "'if'";
  private static final String AND = "&&";
  private static final String LENGTH_CALL = ".length()";
  private static final String DOT = ".";
  private static final int PARTS = 3;
  private static final int CONDITIONAL_PARTS = 5;
  private static final int ELSE_INDEX = 6;
  private static final int THEN_INDEX = 4;
  private static final Set<String> METHODS = Set.of("methodDeclaration", "constructorDeclaration");

  private final String message;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   */
  public InvertedLengthGuardCheck(final String message) {
    this.message = Objects.requireNonNull(message, "message");
  }

  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    final List<RuleMatch> matches = new ArrayList<>();
    for (final SyntaxWalk.Visit visit : SyntaxWalk.visits(root, Set.of("statement", EXPRESSION))) {
      final SyntaxNode method =
          visit.ancestors().stream()
              .filter(ancestor -> METHODS.contains(ancestor.kind()))
              .reduce((first, second) -> second)
              .orElse(root);
      branches(visit.node(), method).stream()
          .map(call -> CheckSupport.at(call.span(), message))
          .forEach(matches::add);
    }
    return matches.stream().distinct().toList();
  }

  /** Returns the calls of a statement or expression that run only when the length is too small. */
  private static List<SyntaxNode> branches(final SyntaxNode node, final SyntaxNode method) {
    final List<SyntaxNode> parts = node.children();
    final List<SyntaxNode> calls = new ArrayList<>();
    if (!parts.isEmpty() && IF.equals(parts.get(0).kind()) && parts.size() > THEN_INDEX) {
      final SyntaxNode condition = parts.get(2);
      calls.addAll(thenCalls(condition, parts.get(THEN_INDEX), method));
      if (parts.size() > ELSE_INDEX) {
        calls.addAll(elseCalls(condition, parts.get(ELSE_INDEX), method));
      }
    } else if (EXPRESSION.equals(node.kind()) && conditional(parts)) {
      calls.addAll(thenCalls(parts.get(0), parts.get(2), method));
      calls.addAll(elseCalls(parts.get(0), parts.get(THEN_INDEX), method));
    }
    return calls;
  }

  private static boolean conditional(final List<SyntaxNode> parts) {
    return parts.size() == CONDITIONAL_PARTS && "?".equals(SyntaxWalk.text(parts.get(1)));
  }

  private static List<SyntaxNode> thenCalls(
      final SyntaxNode condition,
      final SyntaxNode branch,
      final SyntaxNode method
  ) {
    final List<SyntaxNode> calls = new ArrayList<>();
    for (final SyntaxNode conjunct : conjuncts(condition)) {
      LengthGuards.bound(conjunct, method)
          .filter(LengthGuards.Bound::inThen)
          .ifPresent(bound -> calls.addAll(throwing(branch, bound)));
    }
    return calls;
  }

  private static List<SyntaxNode> elseCalls(
      final SyntaxNode condition,
      final SyntaxNode branch,
      final SyntaxNode method
  ) {
    return LengthGuards.bound(condition, method)
        .filter(bound -> !bound.inThen())
        .map(bound -> throwing(branch, bound))
        .orElse(List.of());
  }

  private static List<SyntaxNode> conjuncts(final SyntaxNode condition) {
    final List<SyntaxNode> parts = condition.children();
    if (parts.size() == PARTS && AND.equals(SyntaxWalk.text(parts.get(1)))) {
      final List<SyntaxNode> all = new ArrayList<>(conjuncts(parts.get(0)));
      all.addAll(conjuncts(parts.get(2)));
      return all;
    }
    return List.of(condition);
  }

  /** Returns the calls in {@code branch} that index the receiver at the compared index. */
  private static List<SyntaxNode> throwing(
      final SyntaxNode branch,
      final LengthGuards.Bound bound
  ) {
    final String index = bound.index();
    final boolean pure = LengthGuards.plain(index.replace(LENGTH_CALL, ""));
    if (!pure || LengthGuards.assigned(branch, names(bound))) {
      return List.of();
    }
    final List<SyntaxNode> nodes = new ArrayList<>(List.of(branch));
    nodes.addAll(SyntaxWalk.descendants(branch));
    return nodes.stream()
        .filter(node -> EXPRESSION.equals(node.kind()))
        .filter(node -> indexes(node, bound))
        .toList();
  }

  private static Set<String> names(final LengthGuards.Bound bound) {
    final Set<String> names = new HashSet<>();
    for (final String text : List.of(bound.receiver(), bound.index())) {
      names.addAll(Set.of(text.split("[^\\p{javaJavaIdentifierPart}]+")));
    }
    return names;
  }

  private static boolean indexes(final SyntaxNode call, final LengthGuards.Bound bound) {
    final List<SyntaxNode> parts = call.children();
    if (parts.size() != PARTS || !DOT.equals(SyntaxWalk.text(parts.get(1)))) {
      return false;
    }
    final Optional<SyntaxNode> invoked = Optional.of(parts.get(2)).filter(
        c -> "methodCall".equals(c.kind())
    );
    final String name = invoked.map(c -> SyntaxWalk.text(c.children().get(0))).orElse("");
    final boolean reaches = bound.strict() && "substring".equals(name);
    return (reaches || "charAt".equals(name))
        && bound.receiver().equals(SyntaxWalk.text(parts.get(0)))
        && argument(invoked.get()).equals(Optional.of(bound.index()));
  }

  private static Optional<String> argument(final SyntaxNode invoked) {
    return SyntaxWalk.descendants(invoked).stream()
        .filter(node -> "expressionList".equals(node.kind()))
        .findFirst()
        .filter(list -> list.children().size() == 1)
        .map(SyntaxWalk::text);
  }
}
