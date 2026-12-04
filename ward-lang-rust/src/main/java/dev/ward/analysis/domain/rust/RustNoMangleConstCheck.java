package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;

/**
 * Reports a {@code const} item that carries {@code #[no_mangle]}: a constant has no address, so no
 * symbol is exported, and a {@code static} was meant. The finding is at the item, after its
 * attributes.
 */
public final class RustNoMangleConstCheck extends RustSyntaxCheck {
  private static final String NO_MANGLE = "no_mangle";

  /** Creates the check with the message of each finding. */
  public RustNoMangleConstCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(item -> RustKinds.ITEM.equals(item.kind()))
        .filter(
            item ->
                RustAttributeSites.of(item).stream()
                    .anyMatch(attribute -> NO_MANGLE.equals(attribute.name()))
        )
        .map(item -> RustTrees.child(item, RustKinds.VIS_ITEM))
        .filter(vis -> vis != null && RustTrees.child(vis, "constantItem") != null)
        .map(SyntaxNode::span)
        .toList();
  }
}
