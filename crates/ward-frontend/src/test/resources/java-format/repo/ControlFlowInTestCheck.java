package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import java.util.Objects;
import java.util.Set;

/** Reports each if, loop or switch statement inside a JUnit test method. */
public final class ControlFlowInTestCheck implements UnitCheck {
  private static final Set<String> KEYWORDS =
      Set.of("'if'", "'for'", "'while'", "'do'", "'switch'");
  private final String message;

  /**
   * Creates the check.
   *
   * @param message the message reported at each control flow statement
   */
  public ControlFlowInTestCheck(final String message) {
    this.message = Objects.requireNonNull(message, "message");
  }

  @Override
  public List<RuleMatch> check(final SyntaxNode root, final SourceFile file) {
    return SyntaxWalk.visits(root, Set.of("classBody")).stream()
        .flatMap(visit -> JUnitMembers.members(visit.node()).stream())
        .filter(JUnitMembers::isTest)
        .flatMap(member -> JUnitMembers.method(member).stream())
        .flatMap(method -> SyntaxWalk.descendants(method).stream())
        .filter(ControlFlowInTestCheck::isControlFlow)
        .map(node -> CheckSupport.at(node.span(), message))
        .toList();
  }

  private static boolean isControlFlow(final SyntaxNode node) {
    return "statement".equals(node.kind())
        && node.children().stream().anyMatch(child -> KEYWORDS.contains(child.kind()));
  }
}
