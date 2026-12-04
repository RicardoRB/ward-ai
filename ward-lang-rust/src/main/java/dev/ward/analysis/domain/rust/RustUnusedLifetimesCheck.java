package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/**
 * Reports a lifetime parameter of an item that nothing in the item names: not its signature, its
 * bounds, nor its body. A mention inside a macro call counts as a use.
 */
public final class RustUnusedLifetimesCheck extends RustSyntaxCheck {
  private static final Set<String> IMPLS = Set.of("inherentImpl", "traitImpl");
  /** Creates the check with the message of each finding. */
  public RustUnusedLifetimesCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(item -> RustKinds.FUNCTION.equals(item.kind()) || IMPLS.contains(item.kind()))
        .flatMap(
            item ->
                RustLifetimeParams.declared(item).stream()
                    .filter(
                        name ->
                            RustLeaves.uses(
                                item,
                                RustLeaves.text(name),
                                name.span().startOffset()
                            ).isEmpty()
                    )
        )
        .map(SyntaxNode::span)
        .toList();
  }
}
