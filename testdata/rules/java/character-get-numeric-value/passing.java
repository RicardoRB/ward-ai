package demo;

final class Digits {
  // Character.getNumericValue(c) accepts letters
  static final String TEXT = "Character.getNumericValue(c)";

  int read(char c) {
    return Character.digit(c, 10);
  }
}
