final class Trim {
  String run(String text) {
    return text.trim();
  }

  String pick(int mode, String text) {
    return switch (mode) {
      case 1 -> text.trim();
      default -> text;
    };
  }

  void copy(String value, int count) {
    char[] buffer = new char[count];
    value.getChars(0, count, buffer, 0);
  }
}

final class Touch {
  void touch(String text) {
    text.hashCode();
  }
}
