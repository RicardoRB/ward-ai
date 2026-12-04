package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.Comparator;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports a type alias whose generic parameters carry bounds or that has a {@code where} clause:
 * the compiler does not enforce them where the alias is used. An associated type of a trait or an
 * {@code impl} is not an alias and is left alone. One finding is reported per alias, at its first
 * bound.
 */
public final class RustTypeAliasBoundsCheck extends RustSyntaxCheck {
  private static final String TYPE_ALIAS = "typeAlias";
  private static final String ASSOCIATED = "associatedItem";
  private static final Set<String> BOUNDS =
      Set.of("typeParamBounds", "lifetimeBounds", "whereClauseItem");

  /** Creates the check with the message of each finding. */
  public RustTypeAliasBoundsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return aliases(root, false).flatMap(alias -> firstBound(alias).stream()).toList();
  }

  /** The type aliases below {@code node}, except those that are members of a trait or impl. */
  private static Stream<SyntaxNode> aliases(final SyntaxNode node, final boolean member) {
    if (TYPE_ALIAS.equals(node.kind())) {
      return member ? Stream.empty() : Stream.of(node);
    }
    final boolean inMember = member || ASSOCIATED.equals(node.kind());
    return node.children().stream().flatMap(child -> aliases(child, inMember));
  }

  /** The first bound of the generics or the {@code where} clause, not of the aliased type. */
  private static Optional<Span> firstBound(final SyntaxNode alias) {
    return alias.children().stream()
        .filter(child -> "genericParams".equals(child.kind()) || "whereClause".equals(child.kind()))
        .flatMap(RustSyntaxCheck::walk)
        .filter(node -> BOUNDS.contains(node.kind()))
        .min(Comparator.comparingInt(node -> node.span().startOffset()))
        .flatMap(node -> RustLeaves.of(node).findFirst())
        .map(SyntaxNode::span);
  }
}
