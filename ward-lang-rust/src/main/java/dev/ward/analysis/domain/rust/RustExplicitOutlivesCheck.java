package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports a bound {@code T: 'a} on a type parameter of a struct, enum or union that the compiler
 * infers anyway, because a field has a reference {@code &'a} to a type that names {@code T} (the
 * bare name, not a path through it or a projection). A parameter with a {@code ?Sized} bound and a
 * type that binds lifetimes of its own with {@code for<..>} are left alone.
 */
public final class RustExplicitOutlivesCheck extends RustSyntaxCheck {
  private static final int OWNER_DEPTH = 2;
  private static final Set<String> TYPES =
      Set.of("structStruct", "tupleStruct", "enumeration", "union_");
  private static final String BOUNDS = "typeParamBounds";
  private static final String BOUND = "typeParamBound";
  private static final String REFERENCE = "referenceType";
  private static final String QUOTE = "'";
  private static final String STATIC = "'static";
  private static final Set<String> NOT_A_NAME = Set.of("qualifiedPathInType", "forLifetimes");

  /** Creates the check with the message of each finding. */
  public RustExplicitOutlivesCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> TYPES.contains(node.kind()))
        .filter(item -> walk(item).noneMatch(node -> "forLifetimes".equals(node.kind())))
        .flatMap(RustExplicitOutlivesCheck::inferred)
        .map(SyntaxNode::span)
        .toList();
  }

  /** The {@code 'a} of each bound {@code T: 'a} of {@code item} that a field makes redundant. */
  private static Stream<SyntaxNode> inferred(final SyntaxNode item) {
    return walk(item)
        .filter(node -> BOUNDS.equals(node.kind()))
        .filter(
            bounds -> RustLeaves.of(bounds).noneMatch(leaf -> "?".equals(RustLeaves.text(leaf)))
        )
        .flatMap(
            bounds ->
                RustTrees.children(bounds, BOUND).stream()
                    .map(bound -> RustTrees.child(bound, "lifetime"))
                    .filter(java.util.Objects::nonNull)
                    .filter(lifetime -> !STATIC.equals(RustTrees.text(lifetime)))
                    .flatMap(lifetime -> RustLeaves.of(lifetime).findFirst().stream())
                    .filter(lifetime -> refersTo(item, bounds, lifetime))
                    .map(lifetime -> reported(item, bounds, lifetime))
        );
  }

  /** The bound, or the whole {@code where} clause when the bound is its only predicate. */
  private static SyntaxNode reported(
      final SyntaxNode item,
      final SyntaxNode bounds,
      final SyntaxNode lifetime
  ) {
    return RustLeaves.path(item, bounds).stream()
        .filter(node -> "whereClause".equals(node.kind()))
        .filter(clause -> RustTrees.children(clause, "whereClauseItem").size() == 1)
        .findFirst()
        .flatMap(clause -> RustLeaves.of(clause).findFirst())
        .orElse(lifetime);
  }

  private static boolean refersTo(
      final SyntaxNode item,
      final SyntaxNode bounds,
      final SyntaxNode lifetime
  ) {
    final Optional<String> name = boundParameter(item, bounds);
    return name.isPresent()
        && walk(item)
            .filter(node -> REFERENCE.equals(node.kind()))
            .anyMatch(reference -> referencesWith(reference, lifetime, name.get()));
  }

  /** The type parameter {@code bounds} belongs to, in the generics or in a {@code where} item. */
  private static Optional<String> boundParameter(final SyntaxNode item, final SyntaxNode bounds) {
    final List<SyntaxNode> path = RustLeaves.path(item, bounds);
    if (path.size() < OWNER_DEPTH) {
      return Optional.empty();
    }
    final SyntaxNode owner = path.get(path.size() - OWNER_DEPTH);
    final SyntaxNode name = RustLeaves.of(owner).findFirst().orElse(null);
    if (name == null || !isIdentifier(owner, name)) {
      return Optional.empty();
    }
    final String spelled = RustLeaves.text(name);
    final boolean declared =
        walk(item).anyMatch(
            node ->
                "typeParam".equals(node.kind())
                    && RustLeaves.of(node).findFirst().map(RustLeaves::text).filter(spelled::equals)
                        .isPresent()
        );
    return declared ? Optional.of(spelled) : Optional.empty();
  }

  private static boolean isIdentifier(final SyntaxNode owner, final SyntaxNode first) {
    return ("typeParam".equals(owner.kind()) || "typeBoundWhereClauseItem".equals(owner.kind()))
        && !RustLeaves.text(first).startsWith(QUOTE);
  }

  private static boolean referencesWith(
      final SyntaxNode reference,
      final SyntaxNode lifetime,
      final String name
  ) {
    final boolean sameLifetime =
        RustLeaves.of(reference)
            .skip(1)
            .findFirst()
            .map(RustLeaves::text)
            .filter(RustLeaves.text(lifetime)::equals)
            .isPresent();
    final SyntaxNode target = RustTrees.child(reference, "typeNoBounds");
    return sameLifetime && target != null && namesBare(target, name);
  }

  private static boolean namesBare(final SyntaxNode type, final String name) {
    if (walk(type).anyMatch(node -> NOT_A_NAME.contains(node.kind()))) {
      return false;
    }
    final List<SyntaxNode> leaves = RustLeaves.of(type).toList();
    for (int index = 0; index < leaves.size(); index++) {
      if (name.equals(RustLeaves.text(leaves.get(index))) && standalone(leaves, index)) {
        return true;
      }
    }
    return false;
  }

  private static boolean standalone(final List<SyntaxNode> leaves, final int index) {
    final boolean after = index + 1 < leaves.size() && "::".equals(
        RustLeaves.text(leaves.get(index + 1))
    );
    final boolean before = index > 0 && "::".equals(RustLeaves.text(leaves.get(index - 1)));
    return !after && !before;
  }
}
