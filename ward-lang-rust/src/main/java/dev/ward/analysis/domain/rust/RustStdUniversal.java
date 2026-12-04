package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * The universal methods {@code clone}, {@code to_owned}, {@code to_string} and {@code cmp}, which
 * are answered for receivers whose std implementation is known.
 */
final class RustStdUniversal {
  private static final String STRING = "String";
  private static final String STR = "str";
  private static final Set<String> CLONE_KNOWN =
      Set.of(
          STRING,
          "Vec",
          "VecDeque",
          "HashMap",
          "HashSet",
          "BTreeMap",
          "BTreeSet",
          "BinaryHeap",
          "Option",
          "Result",
          "PathBuf",
          "Rc",
          "Arc",
          "Box",
          "Instant",
          "Duration",
          "Ordering"
      );

  private RustStdUniversal() {}

  /** Whether the std type {@code name} has a known {@code clone}. */
  static boolean isCloneKnown(final String name) {
    return CLONE_KNOWN.contains(name);
  }

  /** The return type of the universal method {@code name} on {@code self}, or empty. */
  static Optional<TypeRef> answer(final TypeRef self, final String name, final List<TypeRef> args) {
    return switch (name) {
      case "to_string" -> args.isEmpty() ? Optional.of(RustTypes.named(STRING)) : Optional.empty();
      case "clone" -> args.isEmpty() && cloneKnown(self) ? Optional.of(self) : Optional.empty();
      case "to_owned" -> args.isEmpty() ? toOwned(self) : Optional.empty();
      case "cmp", "total_cmp" ->
          args.size() == 1 ? Optional.of(RustTypes.named("Ordering")) : Optional.empty();
      default -> Optional.empty();
    };
  }

  private static Optional<TypeRef> toOwned(final TypeRef self) {
    if (STR.equals(self.name())) {
      return Optional.of(RustTypes.named(STRING));
    }
    if (RustTypes.SLICE.equals(self.name())) {
      return Optional.of(RustTypes.generic("Vec", self.arguments()));
    }
    return cloneKnown(self) ? Optional.of(self) : Optional.empty();
  }

  private static boolean cloneKnown(final TypeRef self) {
    return self.primitive() && !STR.equals(self.name()) || CLONE_KNOWN.contains(self.name());
  }
}
