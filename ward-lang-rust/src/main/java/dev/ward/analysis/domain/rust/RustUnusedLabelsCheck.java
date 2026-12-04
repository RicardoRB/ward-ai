package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.stream.Stream;

/**
 * Reports a loop or block label that no {@code break} or {@code continue} inside it names. A token
 * with the label's spelling anywhere in the labelled expression, also inside a macro call, counts as
 * a use.
 */
public final class RustUnusedLabelsCheck extends RustSyntaxCheck {
  private static final String LOOP_LABEL = "loopLabel";

  /** Creates the check with the message of each finding. */
  public RustUnusedLabelsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root).flatMap(RustUnusedLabelsCheck::unused).toList();
  }

  private static Stream<Span> unused(final SyntaxNode node) {
    final SyntaxNode label = RustTrees.child(node, LOOP_LABEL);
    if (label == null) {
      return Stream.empty();
    }
    return RustLeaves.first(label, "'")
        .filter(
            name ->
                RustLeaves.uses(node, RustLeaves.text(name), name.span().startOffset()).isEmpty()
        )
        .map(SyntaxNode::span)
        .stream();
  }
}
