package dev.ward.infrastructure.rule.catalog;

/**
 * The five text sets of the dump: set 0 is the fixture text, set 1 appends a newline, and sets 2, 3
 * and 4 insert a non-ASCII letter, a non-ASCII digit and a carriage return in the middle.
 */
final class RegexTextSets {
  /** How many sets the dump holds. */
  static final int COUNT = 5;

  private static final int PLAIN = 0;
  private static final int NEWLINE = 1;
  private static final int FIRST_INSERT = 2;
  private static final int HALF = 2;
  private static final String[] INSERTS = {"é", "٣", "\r"};

  private RegexTextSets() {}

  /** Returns {@code text} as it appears in {@code set}. */
  static String variant(final String text, final int set) {
    return switch (set) {
      case PLAIN -> text;
      case NEWLINE -> text + "\n";
      default -> inserted(text, INSERTS[set - FIRST_INSERT]);
    };
  }

  private static String inserted(final String text, final String insert) {
    final int at = text.offsetByCodePoints(0, text.codePointCount(0, text.length()) / HALF);
    return text.substring(0, at) + insert + text.substring(at);
  }
}
