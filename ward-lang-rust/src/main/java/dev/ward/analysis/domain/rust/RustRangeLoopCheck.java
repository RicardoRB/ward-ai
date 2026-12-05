package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;

/**
 * Reports {@code for i in a..b} (or {@code a..=b}) whose body uses {@code i} to index exactly one
 * name, always as {@code name[i]}, and mentions that name nowhere else: the name is a slice, array
 * or {@code Vec} that the source states, so iterating over it (with {@code enumerate} when {@code i}
 * is used otherwise) says the same. A body that indexes with {@code i + 1} or any other
 * expression of {@code i}, or indexes two names (also inside a macro, whose arguments are not
 * parsed), is left alone.
 */
public final class RustRangeLoopCheck extends RustTypedCheck {
  private static final int SINGLE = 1;
  private static final int INDEX_PARTS = 4;
  private static final int BASE = 0;
  private static final int INDEX = 2;
  private static final int RANGE_PARTS = 3;
  private static final int RANGE_OPERATOR = 1;
  private static final Set<String> RANGES = Set.of("'..'", "'..='");
  private static final String VEC_DEQUE = "VecDeque";

  /** Creates the check with the message of each finding. */
  public RustRangeLoopCheck(final String message) {
    super(message);
  }

  @Override
  Span target(final SyntaxNode node, final Scope scope) {
    if (!RustLoops.FOR.equals(node.kind())) {
      return null;
    }
    final SyntaxNode pattern = RustTrees.child(node, RustKinds.PATTERN);
    final SyntaxNode range = RustTrees.child(node, RustKinds.EXPRESSION);
    final SyntaxNode body = RustTrees.child(node, RustKinds.BLOCK);
    if (pattern == null || range == null || body == null || !isRange(range)) {
      return null;
    }
    final String counter = RustTrees.text(pattern);
    return RustNames.isPlainName(counter) && indexesOnlyOne(body, counter, scope)
        ? node.span()
        : null;
  }

  private static boolean isRange(final SyntaxNode range) {
    final List<SyntaxNode> parts = RustSyntaxCheck.code(range);
    return parts.size() == RANGE_PARTS
        && RANGES.contains(parts.get(RANGE_OPERATOR).kind())
        && RustKinds.EXPRESSION.equals(parts.get(0).kind());
  }

  private static boolean indexesOnlyOne(
      final SyntaxNode body,
      final String counter,
      final Scope scope
  ) {
    final List<SyntaxNode> indexes =
        RustSyntaxCheck.walk(body).filter(RustRangeLoopCheck::isIndex).toList();
    final Set<String> direct =
        indexes.stream()
            .filter(index -> counter.equals(RustTrees.text(parts(index).get(INDEX))))
            .map(index -> RustTrees.text(parts(index).get(BASE)))
            .collect(Collectors.toSet());
    if (direct.size() != SINGLE) {
      return false;
    }
    final String name = direct.iterator().next();
    final long uses = indexes.stream()
        .filter(index -> name.equals(RustTrees.text(parts(index).get(BASE))))
        .count();
    return RustNames.isPlainName(name)
        && RustNames.mentions(body, name) == uses
        && countOf(RustTrees.text(body), "[" + counter + "]") == uses
        && indexes.stream().noneMatch(index -> indirect(index, counter, name))
        && sequence(name, scope);
  }

  private static long countOf(final String text, final String part) {
    long count = 0;
    for (int at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1)) {
      count++;
    }
    return count;
  }

  private static boolean indirect(final SyntaxNode index, final String counter, final String name) {
    final String base = RustTrees.text(parts(index).get(BASE));
    final SyntaxNode position = parts(index).get(INDEX);
    final boolean other = !RustTrees.text(position).equals(counter);
    return other
        && (name.equals(base)
            || RustNames.isPlainName(base) && RustNames.mentions(position, counter) > 0);
  }

  private static boolean isIndex(final SyntaxNode node) {
    final List<SyntaxNode> parts = parts(node);
    return RustKinds.EXPRESSION.equals(node.kind())
        && parts.size() == INDEX_PARTS
        && "'['".equals(parts.get(1).kind())
        && "']'".equals(parts.get(INDEX + 1).kind());
  }

  private static List<SyntaxNode> parts(final SyntaxNode node) {
    return RustSyntaxCheck.code(node);
  }

  private static boolean sequence(final String name, final Scope scope) {
    final Receiver receiver = scope.receiver(name, "");
    return RustTypeNames.SEQUENCE.equals(receiver.type()) && !RustTypeText.bare(
        receiver.written()
    ).startsWith(VEC_DEQUE);
  }
}
