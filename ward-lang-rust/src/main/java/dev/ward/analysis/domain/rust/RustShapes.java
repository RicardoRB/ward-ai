package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Set;

/** The type of a Rust expression written as a literal shape: tuple, array, borrow, struct. */
final class RustShapes {
  private static final Set<String> POINTERS = Set.of("Box", "Rc", "Arc");
  private static final int SINGLE = 1;

  private final RustInference owner;
  private final RustTypeReader reader;

  RustShapes(final RustInference owner, final RustTypeReader reader) {
    this.owner = owner;
    this.reader = reader;
  }

  /** The type of an expression that starts with an operator: {@code &x}, {@code *x}, {@code -x}. */
  TypeRef prefix(final List<SyntaxNode> kids, final RustInference.Site site) {
    final SyntaxNode operand = kids.get(kids.size() - 1);
    return switch (kids.get(0).kind()) {
      case "'&'", "'&&'" -> borrow(kids, site);
      case "'*'" -> dereference(operand, site);
      case "'-'", "'!'" -> negate(operand, site);
      default -> null;
    };
  }

  /** The type of {@code Name { .. }} for a type of this file. */
  TypeRef structure(final SyntaxNode structure, final RustInference.Site site) {
    final SyntaxNode path = RustTrees.find(structure, "pathInExpression");
    final List<String> names = path == null ? List.of() : RustPaths.names(path);
    if (names.size() != SINGLE) {
      return null;
    }
    final TypeRef named = reader.resolve(names, List.of(), site.self(), 0);
    return RustTypes.UNKNOWN.equals(named.name()) ? null : named;
  }

  /** The type of a parenthesized expression or a tuple. */
  TypeRef parenthesized(final SyntaxNode e, final RustInference.Site site) {
    final SyntaxNode items = RustTrees.child(e, "tupleElements");
    return items == null ? inner(e.children(), site) : tuple(items, site);
  }

  private TypeRef inner(final List<SyntaxNode> kids, final RustInference.Site site) {
    for (final SyntaxNode kid : kids) {
      if (RustKinds.EXPRESSION.equals(kid.kind())) {
        return owner.type(kid, site);
      }
    }
    return RustTypes.generic(RustTypes.TUPLE, List.of());
  }

  private TypeRef tuple(final SyntaxNode items, final RustInference.Site site) {
    return RustTypes.generic(
        RustTypes.TUPLE,
        RustTrees.children(items, RustKinds.EXPRESSION).stream().map(
            item -> RustOperands.orUnknown(owner.type(item, site))
        ).toList()
    );
  }

  /** The type of an array literal: an array of the type of its first element. */
  TypeRef array(final SyntaxNode e, final RustInference.Site site) {
    final SyntaxNode elements = RustTrees.child(e, "arrayElements");
    final List<SyntaxNode> items =
        elements == null ? List.of() : RustTrees.children(elements, RustKinds.EXPRESSION);
    final TypeRef element = items.isEmpty() ? null : owner.type(items.get(0), site);
    return RustTypes.generic(RustTypes.ARRAY, List.of(RustOperands.orUnknown(element)));
  }

  private TypeRef borrow(final List<SyntaxNode> kids, final RustInference.Site site) {
    final TypeRef target = owner.type(kids.get(kids.size() - 1), site);
    final boolean mutable = kids.stream().anyMatch(kid -> RustTrees.isToken(kid, RustKinds.MUT));
    return target == null ? null : RustTypes.reference(target, mutable);
  }

  private TypeRef dereference(final SyntaxNode operand, final RustInference.Site site) {
    final TypeRef target = owner.type(operand, site);
    if (target == null) {
      return null;
    }
    final boolean pointer = POINTERS.contains(target.name());
    return RustTypes.isReference(target) || pointer
        ? RustTypes.argument(target, 0).orElse(null)
        : null;
  }

  private TypeRef negate(final SyntaxNode operand, final RustInference.Site site) {
    final TypeRef type = owner.type(operand, site);
    return type != null && RustOperands.isNumber(RustTypes.peel(type)) ? RustTypes.peel(
        type
    ) : null;
  }
}
