package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.types.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * Reads the return type of a std method from its table entry. A spec is Rust type syntax without
 * spaces, with these additions: {@code Self} is the receiver type, a single capital letter is the
 * type argument of the receiver that the table header names, {@code $0} and {@code $1} are the
 * types of the call's arguments, {@code ~X} is {@code X} with one reference removed, and {@code _}
 * is unknown. An argument that resolves to nothing becomes {@code _} inside the result.
 */
final class RustTypeSpecs {
  private static final char REF = '&';
  private static final char UNREF = '~';
  private static final char OPEN_SLICE = '[';
  private static final char OPEN_TUPLE = '(';
  private static final char ARGUMENT = '$';
  private static final char SEPARATOR = ',';
  private static final String MUT = "mut";
  private static final String SELF = "Self";

  private final String text;
  private final TypeRef self;
  private final Map<String, TypeRef> vars;
  private final List<TypeRef> args;
  private int pos;

  private RustTypeSpecs(
      final String text,
      final TypeRef self,
      final Map<String,
      TypeRef> vars,
      final List<TypeRef> args
  ) {
    this.text = text;
    this.self = self;
    this.vars = vars;
    this.args = args;
  }

  /** Instantiates {@code spec}; the result is {@code _} when the spec cannot be satisfied. */
  static TypeRef instantiate(
      final String spec,
      final TypeRef self,
      final Map<String,
      TypeRef> vars,
      final List<TypeRef> args
  ) {
    return new RustTypeSpecs(spec, self, vars, args).type();
  }

  private TypeRef type() {
    return switch (text.charAt(pos)) {
      case REF -> reference();
      case UNREF -> unreference();
      case OPEN_SLICE -> slice();
      case OPEN_TUPLE -> tuple();
      case ARGUMENT -> argument();
      default -> named();
    };
  }

  private TypeRef reference() {
    pos++;
    final boolean mutable = text.startsWith(MUT, pos);
    pos += mutable ? MUT.length() : 0;
    return RustTypes.reference(type(), mutable);
  }

  private TypeRef unreference() {
    pos++;
    final TypeRef inner = type();
    return RustTypes.isReference(inner) ? inner.arguments().get(0) : RustTypes.unknown();
  }

  private TypeRef slice() {
    pos++;
    final TypeRef element = type();
    pos++;
    return RustTypes.generic(RustTypes.SLICE, List.of(element));
  }

  private TypeRef tuple() {
    pos++;
    return RustTypes.generic(RustTypes.TUPLE, list(')'));
  }

  private TypeRef argument() {
    pos++;
    final int index = text.charAt(pos++) - '0';
    return index < args.size() ? args.get(index) : RustTypes.unknown();
  }

  private TypeRef named() {
    final int start = pos;
    while (pos < text.length() && (Character.isLetterOrDigit(text.charAt(pos))
        || text.charAt(pos) == '_' || text.charAt(pos) == ':')) {
      pos++;
    }
    final String name = text.substring(start, pos);
    if (pos < text.length() && text.charAt(pos) == '<') {
      pos++;
      return RustTypes.generic(name, list('>'));
    }
    if (SELF.equals(name)) {
      return self;
    }
    final TypeRef var = vars.get(name);
    return var != null ? var : RustTypes.named(name);
  }

  private List<TypeRef> list(final char end) {
    final List<TypeRef> items = new ArrayList<>();
    while (text.charAt(pos) != end) {
      items.add(type());
      if (text.charAt(pos) == SEPARATOR) {
        pos++;
      }
    }
    pos++;
    return List.copyOf(items);
  }
}
