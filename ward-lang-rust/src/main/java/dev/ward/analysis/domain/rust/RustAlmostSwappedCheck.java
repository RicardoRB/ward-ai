package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;
import java.util.stream.IntStream;

/**
 * Reports {@code a = b;} followed at once by {@code b = a;}, which leaves both holding the old
 * value of {@code b} instead of swapping them. Only a plain name or a field path ({@code a}, {@code
 * self.x}, {@code p.0}) counts as a side of the assignment, so an indexed or called place is left
 * alone.
 */
public final class RustAlmostSwappedCheck extends RustSyntaxCheck {
  private static final Pattern PLACE =
      Pattern.compile("[A-Za-z_][A-Za-z_0-9]*(?:\\.(?:[A-Za-z_][A-Za-z_0-9]*|[0-9]+))*");
  private static final int ASSIGNMENT_PARTS = 3;
  private static final int OPERATOR = 1;
  private static final int VALUE = 2;

  /** The two sides of one assignment statement, as text. */
  private record Assignment(String target, String value) {}

  /** Creates the check with the message of each finding. */
  public RustAlmostSwappedCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .flatMap(statements -> pairs(code(statements)).stream())
        .toList();
  }

  private static List<Span> pairs(final List<SyntaxNode> statements) {
    return IntStream.range(0, statements.size() - 1)
        .filter(index -> swapped(statements.get(index), statements.get(index + 1)))
        .mapToObj(index -> statements.get(index).span())
        .toList();
  }

  private static boolean swapped(final SyntaxNode first, final SyntaxNode second) {
    final Optional<Assignment> before = assignment(first);
    final Optional<Assignment> after = assignment(second);
    return before.isPresent()
        && after.isPresent()
        && before.get().target().equals(after.get().value())
        && before.get().value().equals(after.get().target())
        && !before.get().target().equals(before.get().value());
  }

  private static Optional<Assignment> assignment(final SyntaxNode statement) {
    SyntaxNode node = statement;
    while (!RustKinds.EXPRESSION.equals(node.kind()) || code(node).size() == 1) {
      final List<SyntaxNode> parts = code(node);
      if (parts.isEmpty() || RustKinds.LET.equals(parts.get(0).kind())) {
        return Optional.empty();
      }
      node = parts.get(0);
    }
    final List<SyntaxNode> parts = code(node);
    if (parts.size() != ASSIGNMENT_PARTS || !RustKinds.EQUALS.equals(parts.get(OPERATOR).kind())) {
      return Optional.empty();
    }
    final String target = RustTrees.text(parts.get(0));
    final String value = RustTrees.text(parts.get(VALUE));
    return PLACE.matcher(target).matches() && PLACE.matcher(value).matches()
        ? Optional.of(new Assignment(target, value))
        : Optional.empty();
  }
}
