package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * How {@link RustTypeFacts} writes a Rust type as a {@link TypeRef}, and the reads a rule needs on
 * the answer.
 *
 * <ul>
 *   <li>A named type has its bare name: {@code String}, {@code Vec}, {@code HashMap}, {@code
 *       Option}, with the type arguments in order. A type of another crate that the file imports
 *       with {@code use} has its full path, such as {@code regex::Regex}; a type of this file has
 *       its name.
 *   <li>An argument that did not resolve is {@link #UNKNOWN}, so {@code Vec<_>} is a vector of
 *       something unknown. A rule must treat a {@code _} anywhere in a type as unknown.
 *   <li>A primitive ({@code i32}, {@code f64}, {@code bool}, {@code char}, {@code str}) has {@code
 *       primitive() == true}.
 *   <li>{@link #REF} and {@link #REF_MUT} wrap one argument, {@link #SLICE} and {@link #ARRAY} wrap
 *       the element type, {@link #TUPLE} holds the item types ({@code ()} is a tuple with none).
 *   <li>{@link #ITERATOR} is every iterator, whatever std type it is: argument 0 is its {@code
 *       Item}.
 * </ul>
 *
 * A type that no rule of this table can state is absent, never a guess.
 */
public final class RustTypes {
  /** The argument that stands for a type that did not resolve. */
  public static final String UNKNOWN = "_";

  /** {@code &T}. */
  public static final String REF = "&";

  /** {@code &mut T}. */
  public static final String REF_MUT = "&mut";

  /** {@code [T]}. */
  public static final String SLICE = "[]";

  /** {@code [T; N]}. */
  public static final String ARRAY = "[;]";

  /** {@code (A, B)}, and {@code ()} with no argument. */
  public static final String TUPLE = "()";

  /** Any iterator; argument 0 is the item type. */
  public static final String ITERATOR = "Iterator";

  private static final Set<String> PRIMITIVES =
      Set.of(
          "i8",
          "i16",
          "i32",
          "i64",
          "i128",
          "isize",
          "u8",
          "u16",
          "u32",
          "u64",
          "u128",
          "usize",
          "f32",
          "f64",
          "bool",
          "char",
          "str"
      );

  private RustTypes() {}

  /** Whether {@code name} is a primitive type of the language. */
  public static boolean isPrimitiveName(final String name) {
    return PRIMITIVES.contains(name);
  }

  /** The type {@code name}: a primitive if it is one, otherwise a named type with no arguments. */
  public static TypeRef named(final String name) {
    return new TypeRef(name, List.of(), 0, PRIMITIVES.contains(name));
  }

  /** The type {@code name} with {@code arguments}. */
  public static TypeRef generic(final String name, final List<TypeRef> arguments) {
    return new TypeRef(name, arguments, 0, false);
  }

  /** The type {@code &inner}, or {@code &mut inner}. */
  public static TypeRef reference(final TypeRef inner, final boolean mutable) {
    return generic(mutable ? REF_MUT : REF, List.of(inner));
  }

  /** The unresolved placeholder type {@code _}. */
  public static TypeRef unknown() {
    return named(UNKNOWN);
  }

  /** Whether {@code type} is a reference or a mutable reference. */
  public static boolean isReference(final TypeRef type) {
    return REF.equals(type.name()) || REF_MUT.equals(type.name());
  }

  /** Whether {@code type} is, or contains, the placeholder {@code _}. */
  public static boolean hasUnknown(final TypeRef type) {
    return UNKNOWN.equals(type.name()) || type.arguments().stream().anyMatch(RustTypes::hasUnknown);
  }

  /** The type with every leading reference removed: {@code &&mut String} is {@code String}. */
  public static TypeRef peel(final TypeRef type) {
    TypeRef current = type;
    while (isReference(current) && !current.arguments().isEmpty()) {
      current = current.arguments().get(0);
    }
    return current;
  }

  /** Argument {@code index} of {@code type}, or empty when it is missing or {@code _}. */
  public static Optional<TypeRef> argument(final TypeRef type, final int index) {
    if (index >= type.arguments().size() || UNKNOWN.equals(type.arguments().get(index).name())) {
      return Optional.empty();
    }
    return Optional.of(type.arguments().get(index));
  }

  /** Whether {@code type}, after references, is named {@code name}. */
  public static boolean isNamed(final TypeRef type, final String name) {
    return peel(type).name().equals(name);
  }

  /** Whether the type, after references, is a slice, array or {@code Vec}. */
  public static boolean isSequence(final TypeRef type) {
    final String name = peel(type).name();
    return SLICE.equals(name) || ARRAY.equals(name) || "Vec".equals(name);
  }

  /** The type written as Rust would: {@code &mut Vec<u8>}, {@code [T]}, {@code (A, B)}. */
  public static String render(final TypeRef type) {
    final String inner = type.arguments().stream().map(RustTypes::render).collect(
        java.util.stream.Collectors.joining(", ")
    );
    return switch (type.name()) {
      case REF -> "&" + inner;
      case REF_MUT -> "&mut " + inner;
      case SLICE -> "[" + inner + "]";
      case ARRAY -> "[" + inner + "; _]";
      case TUPLE -> "(" + inner + ")";
      default -> type.arguments().isEmpty() ? type.name() : type.name() + "<" + inner + ">";
    };
  }
}
