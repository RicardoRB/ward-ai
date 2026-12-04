package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/**
 * Reports a lifetime parameter of a function or an {@code impl} that the item names exactly once,
 * where an anonymous lifetime would do: in the type of one parameter of a function, or in the self
 * type or trait of an {@code impl}. A single mention in a bound, a return type, a {@code where}
 * clause, a body, an {@code impl Trait}, a {@code dyn} type, a function pointer or an {@code Fn}
 * argument list is left alone, since the anonymous lifetime may not stand there.
 */
public final class RustSingleUseLifetimesCheck extends RustSyntaxCheck {
  private static final Set<String> IMPLS = Set.of("inherentImpl", "traitImpl");
  private static final Set<String> HEADER_TYPES = Set.of("type_", "typePath");
  private static final Set<String> NEEDS_NAME =
      Set.of(
          "implTraitType",
          "implTraitTypeOneBound",
          "traitObjectType",
          "bareFunctionType",
          "typePathFn",
          "typeParamBounds",
          "whereClause"
      );
  private static final String DYN = "'dyn'";

  /** Creates the check with the message of each finding. */
  public RustSingleUseLifetimesCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(item -> RustKinds.FUNCTION.equals(item.kind()) || IMPLS.contains(item.kind()))
        .flatMap(
            item ->
                RustLifetimeParams.declared(item).stream().filter(name -> single(item, name))
        )
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean single(final SyntaxNode item, final SyntaxNode name) {
    final List<SyntaxNode> uses =
        RustLeaves.uses(item, RustLeaves.text(name), name.span().startOffset());
    return uses.size() == 1 && anonymous(item, RustLeaves.path(item, uses.get(0)));
  }

  /** Whether the use at the end of {@code path} sits where {@code '_} could replace the name. */
  private static boolean anonymous(final SyntaxNode item, final List<SyntaxNode> path) {
    if (path.stream().skip(1).anyMatch(RustSingleUseLifetimesCheck::needsName)) {
      return false;
    }
    final String slot = path.size() > 1 ? path.get(1).kind() : "";
    if (RustKinds.FUNCTION.equals(item.kind())) {
      return "functionParameters".equals(slot);
    }
    return HEADER_TYPES.contains(slot);
  }

  private static boolean needsName(final SyntaxNode node) {
    return NEEDS_NAME.contains(node.kind())
        || node.children().stream().anyMatch(child -> DYN.equals(child.kind()));
  }
}
