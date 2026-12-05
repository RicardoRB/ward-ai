package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Collectors;

/**
 * Follows the null check of a field into a private helper: a field the helper dereferences is not
 * reported when every call of the helper in the class is preceded by a check of that field, as an
 * early return, a throw, {@code requireNonNull} or an {@code if (field != null)} around the call.
 * This is a difference from NullAway, which reads each method alone. The analysis is syntactic and
 * stays silent only when it is sure: a helper that is not private, an overloaded or referenced one,
 * a call outside a method, a call in a lambda that is guarded only outside it, a field that the
 * caller assigns or shadows, and a helper called only by other helpers all keep the finding.
 */
final class NullPrivateGuards {
  private static final String EXPRESSION = "expression";
  private static final String BLOCK = "block";
  private static final String STATEMENT = "statement";
  private static final String LAMBDA = "lambdaExpression";
  private static final String IF = "if";
  private static final long ONE_DECLARATION = 1;
  private static final String EQUAL = "==";
  private static final String NOT_EQUAL = "!=";
  private static final Set<String> METHODS = Set.of("methodDeclaration", "constructorDeclaration");
  private static final Set<String> EXITS = Set.of("return", "throw", "continue", "break");

  /** The index of the then-branch in {@code if ( condition ) then}. */
  private static final int THEN = 4;

  /** The number of children of an {@code if} without an {@code else}. */
  private static final int PLAIN_IF = 5;

  private NullPrivateGuards() {}

  /** Removes the hits of {@code hits} on a field that every call of the private {@code helper} checks. */
  static void dropChecked(
      final NullModel.Type type,
      final NullModel.Method helper,
      final List<NullHit> hits
  ) {
    if (!helper.isPrivate() || hits.isEmpty()) {
      return;
    }
    final Set<String> params =
        helper.params().stream().map(NullModel.Param::name).collect(Collectors.toSet());
    final Set<String> fields =
        type.fields().stream()
            .map(NullModel.Field::name)
            .filter(name -> !params.contains(name))
            .collect(Collectors.toSet());
    final Set<String> wanted =
        hits.stream()
            .map(hit -> NullSyntax.name(hit.node()))
            .filter(fields::contains)
            .collect(Collectors.toSet());
    if (wanted.isEmpty()) {
      return;
    }
    final List<SyntaxWalk.Visit> sites = sites(type, helper.name());
    if (!sites.isEmpty()) {
      wanted.removeIf(name -> !sites.stream().allMatch(site -> guarded(site, name)));
      hits.removeIf(hit -> wanted.contains(NullSyntax.name(hit.node())));
    }
  }

  /**
   * Returns every call of {@code name} in the type, or nothing when the
   * name is overloaded or used as a method reference.
   */
  private static List<SyntaxWalk.Visit> sites(final NullModel.Type type, final String name) {
    if (type.methods().stream().filter(
        method -> name.equals(method.name())
    ).count() != ONE_DECLARATION) {
      return List.of();
    }
    final List<SyntaxWalk.Visit> expressions =
        SyntaxWalk.visits(type.node(), Set.of(EXPRESSION));
    if (expressions.stream().anyMatch(visit -> isReference(visit.node(), name))) {
      return List.of();
    }
    return expressions.stream().filter(visit -> isCall(visit.node(), name)).toList();
  }

  private static boolean isReference(final SyntaxNode expression, final String name) {
    final List<SyntaxNode> parts = expression.children();
    return parts.size() == NullSyntax.BINARY
        && "::".equals(SyntaxWalk.text(parts.get(1)))
        && name.equals(SyntaxWalk.text(parts.get(2)));
  }

  private static boolean isCall(final SyntaxNode expression, final String name) {
    return NullFlow.call(expression)
        .filter(call -> name.equals(call.name()))
        .filter(call -> call.receiver().isEmpty() || "this".equals(call.receiver()))
        .isPresent();
  }

  /** Tells whether the field is checked before the call, inside the method or lambda around it. */
  private static boolean guarded(final SyntaxWalk.Visit site, final String field) {
    final List<SyntaxNode> chain = new ArrayList<>(site.ancestors());
    chain.add(site.node());
    int start = -1;
    for (int index = 0; index < chain.size(); index++) {
      if (METHODS.contains(chain.get(index).kind())) {
        start = index;
      }
    }
    if (start < 0 || touches(chain.get(start), field)) {
      return false;
    }
    for (int index = start; index < chain.size(); index++) {
      if (LAMBDA.equals(chain.get(index).kind())) {
        start = index;
      }
    }
    for (int index = start; index < chain.size() - 1; index++) {
      if (checks(chain.get(index), chain.get(index + 1), field)) {
        return true;
      }
    }
    return false;
  }

  /** Tells whether the method assigns the field or declares a variable of its name. */
  private static boolean touches(final SyntaxNode method, final String field) {
    final boolean shadowed =
        SyntaxWalk.visits(method, Set.of("variableDeclaratorId")).stream()
            .anyMatch(visit -> field.equals(SyntaxWalk.text(visit.node())));
    return shadowed
        || SyntaxWalk.visits(method, Set.of(EXPRESSION)).stream()
            .map(SyntaxWalk.Visit::node)
            .filter(expression -> NullFlow.ASSIGN.equals(NullSyntax.operator(expression)))
            .anyMatch(expression -> field.equals(NullSyntax.name(expression.children().get(0))));
  }

  /** Tells whether {@code node} makes {@code field} non-null for its child {@code next}. */
  private static boolean checks(final SyntaxNode node, final SyntaxNode next, final String field) {
    final List<SyntaxNode> parts = node.children();
    if (BLOCK.equals(node.kind())) {
      return parts.subList(0, parts.indexOf(next)).stream()
          .anyMatch(statement -> exitsWhenNull(statement, field));
    }
    return STATEMENT.equals(node.kind())
        && parts.size() > THEN
        && IF.equals(SyntaxWalk.text(parts.get(0)))
        && parts.get(THEN) == next
        && compared(parts.get(2), field, NOT_EQUAL, "&&");
  }

  /** Tells whether the block statement ends the block when the field is null, or checks it. */
  private static boolean exitsWhenNull(final SyntaxNode blockStatement, final String field) {
    final Optional<SyntaxNode> statement = NullSyntax.first(blockStatement, STATEMENT);
    if (statement.isEmpty()) {
      return false;
    }
    final List<SyntaxNode> parts = statement.get().children();
    if (parts.size() == PLAIN_IF && IF.equals(SyntaxWalk.text(parts.get(0)))) {
      return compared(parts.get(2), field, EQUAL, "||") && exits(parts.get(THEN));
    }
    return NullFlow.call(parts.get(0))
        .filter(call -> "requireNonNull".equals(call.name()) && !call.args().isEmpty())
        .filter(call -> field.equals(NullSyntax.name(call.args().get(0))))
        .isPresent();
  }

  /** Tells whether the statement always leaves the enclosing block. */
  private static boolean exits(final SyntaxNode statement) {
    final List<SyntaxNode> parts = statement.children();
    if (parts.isEmpty()) {
      return false;
    }
    if (!BLOCK.equals(parts.get(0).kind())) {
      return EXITS.contains(SyntaxWalk.text(parts.get(0)));
    }
    final List<SyntaxNode> inner = parts.get(0).children();
    return inner.size() > 2
        && NullSyntax.first(inner.get(inner.size() - 2), STATEMENT).filter(
            NullPrivateGuards::exits
        ).isPresent();
  }

  /** Tells whether {@code condition} holds only if {@code field operator null}, joined by {@code join}. */
  private static boolean compared(
      final SyntaxNode condition,
      final String field,
      final String operator,
      final String join
  ) {
    final List<SyntaxNode> parts = condition.children();
    if (parts.size() != NullSyntax.BINARY) {
      return false;
    }
    final String middle = SyntaxWalk.text(parts.get(1));
    if (join.equals(middle)) {
      return compared(parts.get(0), field, operator, join)
          || compared(parts.get(2), field, operator, join);
    }
    return operator.equals(middle)
        && (NullSyntax.isNull(parts.get(2)) && field.equals(NullSyntax.name(parts.get(0)))
            || NullSyntax.isNull(parts.get(0)) && field.equals(NullSyntax.name(parts.get(2))));
  }
}
