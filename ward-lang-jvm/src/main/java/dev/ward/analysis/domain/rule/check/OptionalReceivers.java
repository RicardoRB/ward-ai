package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashSet;
import java.util.Set;

/** What the {@code get-on-empty-optional} rule needs to know about a receiver name. */
final class OptionalReceivers {
  private static final Set<String> DECLARATIONS =
      Set.of("formalParameter", "localVariableDeclaration", "fieldDeclaration");
  private static final Set<String> OPTIONAL_TYPES = Set.of("Optional", "java.util.Optional");

  private OptionalReceivers() {}

  /** The names that every declaration of {@code root} gives an {@code Optional} type. */
  static Set<String> names(final SyntaxNode root) {
    final Set<String> optional = new HashSet<>();
    final Set<String> other = new HashSet<>();
    for (final SyntaxWalk.Visit visit : SyntaxWalk.visits(root, DECLARATIONS)) {
      final String type =
          NullSyntax.first(visit.node(), "typeType").map(SyntaxWalk::text).orElse("");
      final int generic = type.indexOf('<');
      final boolean isOptional =
          OPTIONAL_TYPES.contains(generic < 0 ? type : type.substring(0, generic));
      SyntaxWalk.descendants(visit.node()).stream()
          .filter(node -> "variableDeclaratorId".equals(node.kind()))
          .map(SyntaxWalk::text)
          .forEach(name -> (isOptional ? optional : other).add(name));
    }
    optional.removeAll(other);
    return optional;
  }

  /** Tells whether {@code body} assigns {@code name} before the source position of {@code use}. */
  static boolean reassignedBefore(final SyntaxNode body, final String name, final SyntaxNode use) {
    return NullSyntax.expressions(body).stream()
        .filter(expression -> NullFlow.ASSIGN.equals(NullSyntax.operator(expression)))
        .filter(expression -> expression.span().startOffset() < use.span().startOffset())
        .anyMatch(expression -> name.equals(NullSyntax.name(expression.children().get(0))));
  }
}
