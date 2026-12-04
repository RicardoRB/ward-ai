package dev.ward.analysis.domain.rust;

/** Scans one bracketed character class of a regex pattern, nested classes included. */
final class RustRegexClass {
  private static final char BACKSLASH = '\\';
  private static final char OPEN = '[';
  private static final char CLOSE = ']';
  private static final char CARET = '^';
  private static final char DASH = '-';
  private static final String NOT_A_RANGE_END = "]\\[-";
  private static final int RANGE_END_OFFSET = 2;

  private RustRegexClass() {}

  /**
   * The index after the class that starts at {@code start}, or -1 when it is unclosed, holds an
   * escape that is not valid, or holds a range whose bounds are reversed.
   */
  static int scan(final String text, final int start, final boolean strict) {
    int at = firstItem(text, start + 1);
    int depth = 1;
    while (at < text.length() && depth > 0) {
      final char c = text.charAt(at);
      if (c == BACKSLASH) {
        at = RustRegexTokens.end(text, at, strict);
        if (at < 0) {
          return -1;
        }
      } else {
        depth += depthChange(c);
        if (reversedRange(text, at)) {
          return -1;
        }
        at++;
      }
    }
    return depth == 0 ? at : -1;
  }

  /** The index of the first item after the bracket: a leading caret and a leading ] are skipped. */
  private static int firstItem(final String text, final int from) {
    int at = from;
    if (at < text.length() && text.charAt(at) == CARET) {
      at++;
    }
    if (at < text.length() && text.charAt(at) == CLOSE) {
      at++;
    }
    return at;
  }

  private static int depthChange(final char c) {
    if (c == OPEN) {
      return 1;
    }
    return c == CLOSE ? -1 : 0;
  }

  private static boolean reversedRange(final String text, final int at) {
    if (at + RANGE_END_OFFSET >= text.length() || text.charAt(at + 1) != DASH) {
      return false;
    }
    final char high = text.charAt(at + RANGE_END_OFFSET);
    return NOT_A_RANGE_END.indexOf(high) < 0 && text.charAt(at) > high;
  }
}
