package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Reports a reference {@code &X} or {@code &mut X} taken directly to a {@code static mut} of the
 * same file. A raw borrow ({@code &raw const X}), a method call on the static and an access that
 * goes through a field or an index are not references to the static and are left alone, and so is
 * a name that the file also binds as a local or declares twice.
 */
public final class RustStaticMutRefsCheck extends RustSyntaxCheck {
  private static final String STATIC = "staticItem";

  /** Creates the check with the message of each finding. */
  public RustStaticMutRefsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final Map<String, Integer> names = names(root);
    return walk(root)
        .filter(node -> RustKinds.EXPRESSION.equals(node.kind()))
        .filter(node -> borrowed(node, names))
        .map(SyntaxNode::span)
        .toList();
  }

  /** How many times each name is declared by a static or bound by a pattern, for mutable statics. */
  private static Map<String, Integer> names(final SyntaxNode root) {
    final Map<String, Integer> counts = new HashMap<>();
    walk(root)
        .filter(
            node -> STATIC.equals(node.kind()) || RustKinds.IDENTIFIER_PATTERN.equals(node.kind())
        )
        .forEach(
            node -> {
              final SyntaxNode name = RustTrees.child(node, RustKinds.IDENTIFIER);
              if (name != null) {
                counts.merge(RustTrees.name(name), isMutable(node) ? 1 : 2, Integer::sum);
              }
            }
        );
    return counts;
  }

  private static boolean isMutable(final SyntaxNode node) {
    return STATIC.equals(node.kind())
        && node.children().stream().anyMatch(child -> RustKinds.MUT.equals(child.kind()));
  }

  /** Whether {@code node} is {@code &NAME} or {@code &mut NAME} for a single mutable static. */
  private static boolean borrowed(final SyntaxNode node, final Map<String, Integer> names) {
    final List<SyntaxNode> parts = node.children();
    final int size = parts.size();
    final boolean shape =
        (size == 2 || size == 3)
            && "&".equals(RustLeaves.text(parts.get(0)))
            && (size == 2 || "mut".equals(RustLeaves.text(parts.get(1))))
            && RustKinds.EXPRESSION.equals(parts.get(size - 1).kind());
    if (!shape) {
      return false;
    }
    final SyntaxNode target = parts.get(size - 1);
    return target.children().size() == 1
        && "pathExpression".equals(target.children().get(0).kind())
        && Integer.valueOf(1).equals(names.get(RustTrees.text(target)));
  }
}
