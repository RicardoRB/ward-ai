package dev.ward.analysis.domain.rule.check;

import java.math.BigInteger;
import java.util.Locale;
import java.util.Optional;

/** Reads the value of a Java integer literal by the rules of the language. */
final class JavaIntegerLiterals {
  private static final int HEX = 16;
  private static final int DECIMAL = 10;
  private static final int OCTAL = 8;
  private static final int BINARY = 2;
  private static final int INT_BITS = 32;
  private static final int LONG_BITS = 64;

  private JavaIntegerLiterals() {}

  /**
   * The value of an integer literal, with its sign, by the rules of the language: a literal with a
   * radix prefix or a leading zero that has no {@code L} is an {@code int}, so one with the high bit
   * set is negative.
   */
  static Optional<BigInteger> value(final String text) {
    final boolean negative = text.startsWith("-");
    final String body = negative ? text.substring(1) : text;
    final boolean suffixed = body.endsWith("L") || body.endsWith("l");
    final String digits = suffixed ? body.substring(0, body.length() - 1) : body;
    final int radix = radixOf(digits);
    final String number = digits.substring(prefixLength(radix));
    if (number.isEmpty() || !number.chars().allMatch(c -> Character.digit(c, radix) >= 0)) {
      return Optional.empty();
    }
    final BigInteger magnitude = new BigInteger(number, radix);
    final BigInteger value = negative ? magnitude.negate() : magnitude;
    return Optional.of(radix == DECIMAL ? value : wrapped(value, suffixed ? LONG_BITS : INT_BITS));
  }

  private static int prefixLength(final int radix) {
    if (radix == DECIMAL) {
      return 0;
    }
    return radix == OCTAL ? 1 : 2;
  }

  private static int radixOf(final String digits) {
    final String lower = digits.toLowerCase(Locale.ROOT);
    if (lower.startsWith("0x")) {
      return HEX;
    }
    if (lower.startsWith("0b")) {
      return BINARY;
    }
    return digits.length() > 1 && digits.startsWith("0") ? OCTAL : DECIMAL;
  }

  /** The two's complement value of {@code value} in {@code bits} bits. */
  private static BigInteger wrapped(final BigInteger value, final int bits) {
    final BigInteger modulus = BigInteger.ONE.shiftLeft(bits);
    final BigInteger low = value.mod(modulus);
    return low.testBit(bits - 1) ? low.subtract(modulus) : low;
  }
}
