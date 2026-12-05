package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;

/**
 * Reports a lifetime parameter that is bounded by {@code 'static}, either where it is declared or
 * in a {@code where} clause: it can only be {@code 'static}, so the parameter is redundant.
 */
public final class RustRedundantLifetimesCheck extends RustSyntaxCheck {
  private static final String STATIC = "'static";
  private static final String BOUNDS = "lifetimeBounds";

  /** Creates the check with the message of each finding. */
  public RustRedundantLifetimesCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(RustLifetimeParams::isItem)
        .flatMap(
            item ->
                RustLifetimeParams.declared(item).stream()
                    .filter(name -> boundedByStatic(item, name))
        )
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean boundedByStatic(final SyntaxNode item, final SyntaxNode name) {
    final String spelled = RustLeaves.text(name);
    return walk(item).anyMatch(node -> declares(node, spelled) && hasStatic(node));
  }

  /** A lifetime parameter or a lifetime where-item that bounds the lifetime named {@code name}. */
  private static boolean declares(final SyntaxNode node, final String name) {
    final boolean parameter = "lifetimeParam".equals(node.kind());
    final boolean predicate = "lifetimeWhereClauseItem".equals(node.kind());
    return (parameter || predicate)
        && RustLeaves.first(node, "'").map(RustLeaves::text).filter(name::equals).isPresent();
  }

  private static boolean hasStatic(final SyntaxNode node) {
    final SyntaxNode bounds = RustTrees.child(node, BOUNDS);
    return bounds != null && RustLeaves.of(bounds).anyMatch(l -> STATIC.equals(RustLeaves.text(l)));
  }
}
