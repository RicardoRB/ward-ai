package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/** The values that plain assignments give a name in one scope, read from the syntax tree. */
final class NameBindings {
  private static final String ASSIGN = "=";
  private static final String NAME = "NAME";
  private static final String ANNASSIGN = "annassign";
  private static final Set<String> STATEMENT = Set.of("expr_stmt");

  private NameBindings() {}

  /** True when {@code node} is the keyword or punctuation token {@code text}. */
  static boolean token(final SyntaxNode node, final String text) {
    return node.children().isEmpty() && text.equals(SyntaxWalk.text(node));
  }

  /** The name a target node is, when it is a bare name. */
  static Optional<String> bareName(final SyntaxNode target) {
    final SyntaxNode leaf = UnassignedCallExpressionCheck.unwrap(target);
    return NAME.equals(leaf.kind()) ? Optional.of(SyntaxWalk.text(leaf)) : Optional.empty();
  }

  /** The target nodes of an assignment statement: those followed by an {@code =}. */
  static List<SyntaxNode> targets(final SyntaxNode statement) {
    final List<SyntaxNode> children = statement.children();
    final List<SyntaxNode> found = new ArrayList<>();
    for (int index = 0; index + 1 < children.size(); index++) {
      if (token(children.get(index + 1), ASSIGN)) {
        found.add(children.get(index));
      }
    }
    if (children.size() == 2 && ANNASSIGN.equals(children.get(1).kind())) {
      final boolean valued =
          children.get(1).children().stream().anyMatch(child -> token(child, ASSIGN));
      if (valued) {
        found.add(children.get(0));
      }
    }
    return found;
  }

  /** The value of an assignment statement: its last child, or the last child of an annotation. */
  static SyntaxNode value(final SyntaxNode statement) {
    final SyntaxNode last = statement.children().get(statement.children().size() - 1);
    return ANNASSIGN.equals(last.kind()) ? last.children().get(last.children().size() - 1) : last;
  }

  /** The values assigned to {@code name} in {@code scope}, leaving nested scopes out. */
  static List<SyntaxNode> valuesOf(final SyntaxNode scope, final String name) {
    final List<SyntaxNode> values = new ArrayList<>();
    for (final SyntaxNode statement : FunctionBodies.ownScope(scope, STATEMENT)) {
      for (final SyntaxNode target : targets(statement)) {
        if (bareName(target).filter(name::equals).isPresent()) {
          values.add(value(statement));
        }
      }
    }
    return values;
  }
}
