package dev.ward.analysis.domain.node.lint;

import dev.ward.analysis.domain.types.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Collectors;

/** Classifies a known TypeScript type into the {@link ValueKind} the restrict-* rules use. */
final class ValueKinds {
  private static final String ANY = "any";
  private static final String UNKNOWN = "unknown";
  private static final String NUMBER = "number";
  private static final String STRING = "string";
  private static final String BIGINT = "bigint";
  private static final String REGEXP = "RegExp";
  private static final Map<String, ValueKind> NAMED =
      Map.ofEntries(
          Map.entry("boolean", ValueKind.BOOLEAN),
          Map.entry("true", ValueKind.BOOLEAN),
          Map.entry("false", ValueKind.BOOLEAN),
          Map.entry("null", ValueKind.NULLISH),
          Map.entry("undefined", ValueKind.NULLISH),
          Map.entry("void", ValueKind.NULLISH),
          Map.entry("never", ValueKind.NEVER),
          Map.entry(REGEXP, ValueKind.REGEXP),
          Map.entry(NUMBER, ValueKind.NUMBER),
          Map.entry(BIGINT, ValueKind.BIGINT),
          Map.entry(STRING, ValueKind.STRING)
      );

  private ValueKinds() {}

  /** Returns the kind of a type that the facts answered. */
  static ValueKind of(final TypeRef type) {
    final String name = type.name();
    if (type.arrayDepth() == 0 && ANY.equals(name)) {
      return ValueKind.ANY;
    }
    if (type.arrayDepth() > 0 || isArray(name)) {
      return ValueKind.ARRAY;
    }
    return Optional.ofNullable(NAMED.get(name))
        .or(() -> byPattern(name, type))
        .orElse(ValueKind.OTHER);
  }

  /**
   * Returns the kind of the members of a union that are neither {@code null} nor {@code undefined},
   * when the type is such a union with one kind left. A type that is no nullable union has none.
   */
  static Optional<ValueKind> withoutNullish(final TypeRef type) {
    final List<String> parts = unionParts(type.name());
    final List<String> kept =
        parts.stream().filter(part -> !"null".equals(part) && !"undefined".equals(part)).toList();
    if (type.arrayDepth() > 0 || parts.size() < 2 || kept.size() == parts.size()) {
      return Optional.empty();
    }
    final Set<ValueKind> kinds = kept.stream().map(ValueKinds::ofPart).collect(Collectors.toSet());
    return kinds.size() == 1 ? Optional.of(kinds.iterator().next()) : Optional.empty();
  }

  private static ValueKind ofPart(final String part) {
    final TypeRef bare = new TypeRef(part, List.of(), 0, false);
    return of(new TypeRef(part, List.of(), 0, TypedCheck.isPrimitive(bare)));
  }

  /** Splits a printed union at its top-level bars. */
  private static List<String> unionParts(final String name) {
    final List<String> parts = new ArrayList<>();
    int depth = 0;
    int start = 0;
    for (int i = 0; i < name.length(); i++) {
      final char c = name.charAt(i);
      if ("<({[".indexOf(c) >= 0) {
        depth++;
      } else if (">)}]".indexOf(c) >= 0) {
        depth--;
      } else if (c == '|' && depth == 0) {
        parts.add(name.substring(start, i).trim());
        start = i + 1;
      }
    }
    parts.add(name.substring(start).trim());
    return parts;
  }

  /** Classifies a literal type by its text, or an object type by its primitiveness. */
  private static Optional<ValueKind> byPattern(final String name, final TypeRef type) {
    if (name.matches("-?[0-9].*")) {
      return Optional.of(ValueKind.NUMBER);
    }
    if (name.startsWith("\"") || name.startsWith("'")) {
      return Optional.of(ValueKind.STRING);
    }
    return isObject(type) ? Optional.of(ValueKind.OBJECT) : Optional.empty();
  }

  private static boolean isArray(final String name) {
    return "Array".equals(name)
        || "ReadonlyArray".equals(name)
        || name.startsWith("Array<")
        || name.startsWith("ReadonlyArray<");
  }

  /** An object type is one that is not a primitive and not unknown. */
  private static boolean isObject(final TypeRef type) {
    return !UNKNOWN.equals(type.name()) && !TypedCheck.isPrimitive(type);
  }
}
