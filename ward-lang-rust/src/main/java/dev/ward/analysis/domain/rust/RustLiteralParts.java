package dev.ward.analysis.domain.rust;

import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * A number literal split into its radix, integer digits, fraction digits and suffix.
 *
 * @param radix 2, 8, 10 or 16
 * @param integer the digits before the point, with their underscores
 * @param fraction the digits after the point, or null when the literal has none
 * @param suffix the type suffix, or empty
 */
record RustLiteralParts(int radix, String integer, String fraction, String suffix) {
  static final int HEX = 16;
  static final int OCTAL = 8;
  static final int BINARY = 2;
  static final int DECIMAL_RADIX = 10;
  private static final Pattern SUFFIX =
      Pattern.compile("(?:[iu](?:8|16|32|64|128|size)|f32|f64)$");
  private static final Pattern INTEGER_SUFFIX = Pattern.compile("[iu](?:8|16|32|64|128|size)$");
  private static final int PREFIX_LENGTH = 2;
  private static final String UNDERSCORE = "_";

  /** Splits the text of a literal. */
  static RustLiteralParts parse(final String text) {
    final int radix = radix(text);
    final String body = radix == DECIMAL_RADIX ? text : text.substring(PREFIX_LENGTH);
    final Matcher match = (radix == HEX ? INTEGER_SUFFIX : SUFFIX).matcher(body);
    final String suffix = match.find() ? match.group() : "";
    String digits = body.substring(0, body.length() - suffix.length());
    if (digits.endsWith(UNDERSCORE) && !suffix.isEmpty()) {
      digits = digits.substring(0, digits.length() - 1);
    }
    String fraction = null;
    if (radix == DECIMAL_RADIX) {
      digits = withoutExponent(digits);
      final int dot = digits.indexOf('.');
      if (dot >= 0) {
        fraction = digits.substring(dot + 1);
        digits = digits.substring(0, dot);
      }
    }
    return new RustLiteralParts(radix, digits, fraction, suffix);
  }

  private static String withoutExponent(final String digits) {
    final int lower = digits.indexOf('e');
    final int upper = digits.indexOf('E');
    final int at = lower < 0 ? upper : upper < 0 ? lower : Math.min(lower, upper);
    return at < 0 ? digits : digits.substring(0, at);
  }

  private static int radix(final String text) {
    final String prefix =
        text.length() > 1 ? text.substring(0, PREFIX_LENGTH).toLowerCase(Locale.ROOT) : "";
    return switch (prefix) {
      case "0x" -> HEX;
      case "0b" -> BINARY;
      case "0o" -> OCTAL;
      default -> DECIMAL_RADIX;
    };
  }
}
