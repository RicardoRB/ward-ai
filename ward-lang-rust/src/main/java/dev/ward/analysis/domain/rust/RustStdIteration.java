package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Set;

/** What iterating a std collection yields. */
final class RustStdIteration {
  private static final Set<String> MAPS = Set.of("HashMap", "BTreeMap");

  private RustStdIteration() {}

  /** The type of the items that iterating a value of type {@code iterable} yields, or null. */
  static TypeRef itemOf(final TypeRef iterable) {
    if (iterable == null) {
      return null;
    }
    return RustStdTable.method(iterable, "into_iter", List.of()).flatMap(
        type -> RustTypes.argument(type, 0)
    ).orElse(null);
  }

  /** The item type of a collection by value, or null when {@code self} is not a collection. */
  static TypeRef collectionItem(final TypeRef self) {
    return switch (self.name()) {
      case "Vec", "VecDeque", "HashSet", "BTreeSet", "BinaryHeap", RustTypes.SLICE, RustTypes.ARRAY, "Option" -> RustTypes.argument(
          self,
          0
      ).orElse(null);
      case "HashMap", "BTreeMap" -> RustTypes.argument(self, 0).isPresent()
          && RustTypes.argument(self, 1).isPresent()
          ? RustTypes.generic(RustTypes.TUPLE, self.arguments())
          : null;
      default -> null;
    };
  }

  /** {@code into_iter} yields the items by value, or by reference through a reference. */
  static TypeRef intoIter(final TypeRef receiver, final TypeRef self) {
    final TypeRef item = collectionItem(self);
    final boolean viaRef = RustTypes.isReference(receiver) || RustTypes.SLICE.equals(self.name());
    if (!viaRef) {
      return RustTypes.generic(RustTypes.ITERATOR, List.of(item));
    }
    final boolean mutable = RustTypes.REF_MUT.equals(receiver.name());
    final TypeRef shown = MAPS.contains(self.name())
        ? RustTypes.generic(
            RustTypes.TUPLE,
            List.of(
                RustTypes.reference(self.arguments().get(0), false),
                RustTypes.reference(self.arguments().get(1), mutable)
            )
        )
        : RustTypes.reference(item, mutable);
    return RustTypes.generic(RustTypes.ITERATOR, List.of(shown));
  }
}
