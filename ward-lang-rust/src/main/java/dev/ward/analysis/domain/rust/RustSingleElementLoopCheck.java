package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Pattern;

/**
 * Reports a {@code for} loop over an array literal of one element, written {@code [e]}, {@code
 * &[e]} or {@code [e].iter()}: the body runs once, so the loop only hides a {@code let}.
 */
public final class RustSingleElementLoopCheck extends RustSyntaxCheck {
  private static final String ARRAY_ELEMENTS = "arrayElements";
  private static final Pattern SHAPE =
      Pattern.compile("^&?\\[.*\\](?:\\.(?:iter|iter_mut|into_iter)\\(\\))?$");

  /** Creates the check with the message of each finding. */
  public RustSingleElementLoopCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustLoops.FOR.equals(node.kind()))
        .filter(RustSingleElementLoopCheck::singleElement)
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean singleElement(final SyntaxNode loop) {
    final SyntaxNode iterable = RustTrees.child(loop, RustKinds.EXPRESSION);
    if (iterable == null || !SHAPE.matcher(RustTrees.text(iterable)).matches()) {
      return false;
    }
    final SyntaxNode elements = RustTrees.find(iterable, ARRAY_ELEMENTS);
    return elements != null
        && code(elements).stream().filter(
            part -> RustKinds.EXPRESSION.equals(part.kind())
        ).count() == 1
        && code(elements).stream().noneMatch(part -> "';'".equals(part.kind()));
  }
}
