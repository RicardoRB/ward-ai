package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Objects;
import java.util.Set;

/** The type of a Rust expression written with an operator: arithmetic, index, range, cast, try. */
final class RustOperators {
  private static final Set<String> PROPAGATING = Set.of("Option", "Result");
  private static final String STRING = "String";
  private static final String STR = "str";
  private static final String USIZE = "usize";
  private static final String BOOL = "bool";

  private final RustInference owner;
  private final RustTypeReader reader;

  RustOperators(final RustInference owner, final RustTypeReader reader) {
    this.owner = owner;
    this.reader = reader;
  }

  /** The type of an expression whose second child is not a call, member, index or arithmetic. */
  TypeRef suffix(final List<SyntaxNode> kids, final RustInference.Site site) {
    return switch (kids.get(1).kind()) {
      case RustKinds.QUESTION -> propagated(owner.type(kids.get(0), site));
      case "'as'" -> reader.known(kids.get(kids.size() - 1), site.self()).orElse(null);
      case "comparisonOperator", "'&&'", "'||'" -> RustTypes.named(BOOL);
      case RustKinds.EQUALS, RustKinds.COMPOUND_ASSIGN ->
          RustTypes.generic(RustTypes.TUPLE, List.of());
      default -> null;
    };
  }

  private static TypeRef propagated(final TypeRef type) {
    if (type == null || !PROPAGATING.contains(type.name())) {
      return null;
    }
    return RustTypes.argument(type, 0).orElse(null);
  }

  /** The type of a range expression, {@code a..b}, {@code a..}, {@code ..b} or {@code ..}. */
  TypeRef range(final List<SyntaxNode> kids, final RustInference.Site site) {
    final boolean inclusive = kids.stream().anyMatch(
        kid -> RustTrees.isToken(kid, RustKinds.RANGE_TO)
    );
    final boolean fromStart = RustKinds.EXPRESSION.equals(kids.get(0).kind());
    final boolean toEnd = RustKinds.EXPRESSION.equals(kids.get(kids.size() - 1).kind())
        && kids.size() > (fromStart ? 2 : 1);
    final String name = rangeName(fromStart, toEnd, inclusive);
    if (!fromStart && !toEnd) {
      return RustTypes.named(name);
    }
    final TypeRef bound = kids.stream().filter(
        each -> RustKinds.EXPRESSION.equals(each.kind())
    ).map(each -> owner.type(each, site)).filter(Objects::nonNull).findFirst().orElse(null);
    return RustTypes.generic(name, List.of(RustOperands.orUnknown(bound)));
  }

  private static String rangeName(final boolean from, final boolean to, final boolean inclusive) {
    if (from && to) {
      return inclusive ? "RangeInclusive" : "Range";
    }
    if (from) {
      return "RangeFrom";
    }
    if (to) {
      return inclusive ? "RangeToInclusive" : "RangeTo";
    }
    return "RangeFull";
  }

  /** The type of {@code base[at]}: the element, or a slice when {@code at} is a range. */
  TypeRef index(final List<SyntaxNode> kids, final RustInference.Site site) {
    final TypeRef base = owner.type(kids.get(0), site);
    final SyntaxNode at = kids.get(2);
    if (base == null || !RustTypes.isSequence(base)) {
      return null;
    }
    final TypeRef element = RustTypes.argument(RustTypes.peel(base), 0).orElse(null);
    if (element == null) {
      return null;
    }
    if (RustOperands.isRange(at)) {
      return RustTypes.generic(RustTypes.SLICE, List.of(element));
    }
    return isIndexNumber(at, site) ? element : null;
  }

  /** Whether {@code at} is an integer: of type {@code usize} or an unsuffixed integer literal. */
  boolean isIndexNumber(final SyntaxNode at, final RustInference.Site site) {
    final TypeRef type = owner.type(at, site);
    return type == null
        ? RustLiterals.isBareInteger(at)
        : USIZE.equals(RustTypes.peel(type).name());
  }

  /** The type of a binary arithmetic or bit expression. */
  TypeRef binary(final List<SyntaxNode> kids, final RustInference.Site site) {
    final TypeRef left = owner.type(kids.get(0), site);
    final TypeRef right = owner.type(kids.get(kids.size() - 1), site);
    final String operator = kids.get(1).kind();
    final boolean shift = RustKinds.SHL.equals(operator) || RustKinds.SHR.equals(operator);
    if (left != null && STRING.equals(left.name()) && RustKinds.PLUS.equals(operator)) {
      return right != null && STR.equals(RustTypes.peel(right).name()) ? left : null;
    }
    return number(RustOperands.peeled(left), RustOperands.peeled(right), kids, shift);
  }

  private static TypeRef number(
      final TypeRef left,
      final TypeRef right,
      final List<SyntaxNode> kids,
      final boolean shift
  ) {
    if (left != null && RustOperands.isNumber(left)) {
      return leftNumber(left, right, kids.get(kids.size() - 1), shift) ? left : null;
    }
    final boolean literalLeft = left == null && right != null && RustOperands.isNumber(right)
        && RustLiterals.matches(kids.get(0), right);
    return literalLeft ? right : null;
  }

  private static boolean leftNumber(
      final TypeRef left,
      final TypeRef right,
      final SyntaxNode last,
      final boolean shift
  ) {
    if (shift) {
      return true;
    }
    return right == null ? RustLiterals.matches(last, left) : right.equals(left);
  }
}
