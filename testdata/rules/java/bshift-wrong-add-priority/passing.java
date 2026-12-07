final class Shift {
  int wide(int flags) {
    return (flags << 2) + 1;
  }

  int grow(int flags) {
    flags <<= 2 + 1;
    return flags;
  }
}

final class Hex {
  private static final char[] DIGITS = {'0', '1'};

  String code(char ch) {
    return "\\u" + DIGITS[ch >> 12 & 15] + DIGITS[ch >> 8 & 15];
  }
}

final class Banner {
  private static final String MARK = "<<marker>>";
  private static final String ARROWS = ">>>>";

  String frame(String title) {
    return "<<" + title + ">>";
  }

  String rule(String text) {
    return ">>>> " + text + " <<<<";
  }

  String chars(char c) {
    return '<' + "<" + c + ">>" + (c - 1);
  }

  int minus(int flags) {
    return flags << -1;
  }

  int left(int flags, int width) {
    return flags + width << 2;
  }

  int wrapped(int flags, int width) {
    return flags << (width - 1);
  }
}
