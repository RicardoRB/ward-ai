package dev.ward.analysis.domain.rust;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Locale;
import java.util.regex.Pattern;

/** The value tests of a number literal: a decimal that reads better in hex, a float that rounds. */
final class RustLiteralValues {
  private static final Pattern POWER_ONE = Pattern.compile("[1248]0*");
  private static final Pattern POWER_ONE_LESS = Pattern.compile("[137F]F*");
  private static final Pattern ZEROS_AND_FS = Pattern.compile("[0F]*");
  private static final int SHORT_HEX = 4;
  private static final int SINGLE_DIGIT = 1;
  private static final String F32 = "f32";

  private RustLiteralValues() {}

  /** Whether an integer at or above {@code threshold} is a round number that hex shows better. */
  static boolean decimal(final RustLiteralParts parts, final int threshold) {
    if (parts.radix() != RustLiteralParts.DECIMAL_RADIX || parts.integer().isEmpty()) {
      return false;
    }
    final BigInteger value = new BigInteger(parts.integer().replace("_", ""));
    return value.compareTo(BigInteger.valueOf(threshold)) >= 0
        && betterAsHex(value.toString(RustLiteralParts.HEX).toUpperCase(Locale.ROOT));
  }

  private static boolean betterAsHex(final String digits) {
    final String first = digits.substring(0, 1);
    final String suffix = digits.substring(1);
    if (digits.length() == SINGLE_DIGIT) {
      return "124837F".contains(digits);
    }
    if (digits.length() < SHORT_HEX) {
      return POWER_ONE.matcher(digits).matches() || POWER_ONE_LESS.matcher(digits).matches();
    }
    final String middle = digits.substring(1, digits.length() - 1);
    return "1248".contains(first) && middle.chars().allMatch(c -> c == '0')
        || "137F".contains(first) && middle.chars().allMatch(c -> c == 'F')
        || "7F".contains(first) && ZEROS_AND_FS.matcher(suffix).matches();
  }

  /** A whole-number float literal that its type cannot hold exactly. */
  static boolean lossy(final RustLiteralParts parts) {
    final boolean unsuffixed = parts.suffix().isEmpty();
    if (parts.radix() != RustLiteralParts.DECIMAL_RADIX || parts.integer().isEmpty()) {
      return false;
    }
    final String fraction = parts.fraction() == null ? "" : parts.fraction().replace("_", "");
    if (!fraction.chars().allMatch(c -> c == '0')) {
      return false;
    }
    final String digits = parts.integer().replace("_", "").replaceFirst("^0+(?=.)", "");
    final BigDecimal exact = new BigDecimal(digits);
    if (!unsuffixed && F32.equals(parts.suffix())) {
      final float value = Float.parseFloat(digits);
      return !Float.isInfinite(value) && !plain(Float.toString(value)).equals(digits);
    }
    final double value = Double.parseDouble(exact.toPlainString());
    return !Double.isInfinite(value) && !plain(Double.toString(value)).equals(digits);
  }

  private static String plain(final String shortest) {
    final String text = new BigDecimal(shortest).toPlainString();
    final int dot = text.indexOf('.');
    return dot < 0 ? text : text.substring(0, dot);
  }
}
