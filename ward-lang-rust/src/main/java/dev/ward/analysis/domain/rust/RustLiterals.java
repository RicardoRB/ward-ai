package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.math.BigInteger;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The types of Rust literals and of the associated constants of the number types. An integer or
 * float literal without a suffix has no type of its own: the compiler infers it from its use.
 */
final class RustLiterals {
  private static final Pattern INT_SUFFIX = Pattern.compile("(?:[iu](?:8|16|32|64|128|size))$");
  private static final Pattern FLOAT_SUFFIX = Pattern.compile("f(?:32|64)$");
  private static final Pattern DECIMAL = Pattern.compile("[0-9]+");
  private static final Set<String> BOUNDS = Set.of("MAX", "MIN");
  private static final String INTEGER = "INTEGER_LITERAL";
  private static final String FLOAT = "FLOAT_LITERAL";
  private static final String HEX = "0x";

  private RustLiterals() {}

  /** The type of the {@code literalExpression} node, or null for a literal without a suffix. */
  static TypeRef type(final SyntaxNode literal) {
    final SyntaxNode token = literal.children().get(0);
    final String text = RustTrees.text(token);
    return switch (token.kind()) {
      case "STRING_LITERAL", "RAW_STRING_LITERAL" ->
          RustTypes.reference(RustTypes.named("str"), false);
      case "CHAR_LITERAL" -> RustTypes.named("char");
      case "BYTE_LITERAL" -> RustTypes.named("u8");
      case "'true'", "'false'" -> RustTypes.named("bool");
      case INTEGER -> integer(text);
      case FLOAT -> suffixed(FLOAT_SUFFIX, text);
      default -> null;
    };
  }

  private static TypeRef integer(final String text) {
    final TypeRef whole = suffixed(INT_SUFFIX, text);
    if (whole != null || text.startsWith(HEX)) {
      return whole;
    }
    return suffixed(FLOAT_SUFFIX, text);
  }

  private static TypeRef suffixed(final Pattern suffix, final String text) {
    final Matcher match = suffix.matcher(text);
    return match.find() ? RustTypes.named(match.group().replace("_", "")) : null;
  }

  /** {@code Type::NAME} for a number type: {@code u32::MAX} is {@code u32}. */
  static TypeRef constant(final String type, final String name) {
    if (!RustTypes.isPrimitiveName(type) || !RustOperands.isNumber(RustTypes.named(type))) {
      return null;
    }
    if (BOUNDS.contains(name)) {
      return RustTypes.named(type);
    }
    return "BITS".equals(name) ? RustTypes.named("u32") : null;
  }

  /** Whether {@code node} is an integer literal with no suffix. */
  static boolean isBareInteger(final SyntaxNode node) {
    final SyntaxNode token = token(node);
    return token != null && INTEGER.equals(token.kind()) && type(literalOf(node)) == null;
  }

  /** Whether {@code node} is a literal with no suffix that the number type {@code type} accepts. */
  static boolean matches(final SyntaxNode node, final TypeRef type) {
    final SyntaxNode token = token(node);
    if (token == null || type(literalOf(node)) != null) {
      return false;
    }
    final boolean floating = type.name().startsWith("f");
    return INTEGER.equals(token.kind()) ? !floating : FLOAT.equals(token.kind()) && floating;
  }

  /** The value of a decimal integer literal (a suffix allowed), or empty for anything else. */
  static Optional<BigInteger> value(final SyntaxNode node) {
    final SyntaxNode token = token(node);
    if (token == null || !INTEGER.equals(token.kind())) {
      return Optional.empty();
    }
    final String digits = INT_SUFFIX.matcher(RustTrees.text(token)).replaceFirst("").replace(
        "_",
        ""
    );
    return DECIMAL.matcher(digits).matches() ? Optional.of(
        new BigInteger(digits)
    ) : Optional.empty();
  }

  private static SyntaxNode literalOf(final SyntaxNode node) {
    return RustKinds.EXPRESSION.equals(node.kind()) ? node.children().get(0) : node;
  }

  private static SyntaxNode token(final SyntaxNode node) {
    final SyntaxNode literal = literalOf(node);
    return "literalExpression".equals(literal.kind()) ? literal.children().get(0) : null;
  }
}
