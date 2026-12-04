package dev.ward.analysis.domain.rust;

/** Reads the escapes and numbers of a regex pattern that the group and class scanners share. */
final class RustRegexTokens {
  private static final String VALID_ESCAPES = "abdfnrstvwzABDSWpPxuU";
  private static final String WITH_BRACES = "xuUpPbB";
  private static final char OPEN_BRACE = '{';
  private static final char CLOSE_BRACE = '}';
  private static final int MAX_DIGITS = 9;
  private static final int ESCAPE_WIDTH = 2;
  private static final int ASCII_LIMIT = 0x80;

  private RustRegexTokens() {}

  /**
   * The index after the escape that starts at {@code at}, or -1 when the escape is incomplete or,
   * for {@code strict}, not one the {@code regex} crate defines.
   */
  static int end(final String text, final int at, final boolean strict) {
    if (at + 1 >= text.length()) {
      return -1;
    }
    final char letter = text.charAt(at + 1);
    if (strict && isUndefined(letter)) {
      return -1;
    }
    final int next = at + ESCAPE_WIDTH;
    if (WITH_BRACES.indexOf(letter) >= 0 && next < text.length()
        && text.charAt(next) == OPEN_BRACE) {
      final int close = text.indexOf(CLOSE_BRACE, next);
      return close < 0 ? text.length() : close + 1;
    }
    return next;
  }

  private static boolean isUndefined(final char letter) {
    final boolean ascii = letter < ASCII_LIMIT && Character.isLetter(letter);
    return Character.isDigit(letter) || ascii && VALID_ESCAPES.indexOf(letter) < 0;
  }

  /** Whether {@code {low,high}} has bounds in the wrong order; a bound too long to read is not. */
  static boolean reversed(final String low, final String high) {
    if (high == null || high.isEmpty() || low.length() > MAX_DIGITS || high.length() > MAX_DIGITS) {
      return false;
    }
    return Integer.parseInt(low) > Integer.parseInt(high);
  }
}
