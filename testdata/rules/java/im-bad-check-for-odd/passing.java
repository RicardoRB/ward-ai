final class Check {
  boolean odd(int value) {
    return value % 2 != 0;
  }
  String wardText188 = "x % 2 == 1";
  // boolean wardComment188 = x % 2 == 1;
}

final class NeverNegative {
  boolean lengths(String text, int[] values, java.util.List<String> names) {
    return text.length() % 2 == 1 || values.length % 2 == 1 || names.size() % 2 > 0;
  }

  boolean absolute(int value) {
    return Math.abs(value) % 2 == 1;
  }

  boolean guarded(int value) {
    return value >= 0 && value % 2 == 1;
  }

  boolean refused(int value) {
    if (value < 0) {
      return false;
    }
    return value % 2 == 1;
  }

  boolean branch(int value) {
    if (value > 0) {
      return value % 2 == 1;
    }
    return value < 0 || value % 2 == 1;
  }

  int counting(int count) {
    int odd = 0;
    for (int i = 0; i < count; i++) {
      if (i % 2 == 1) {
        odd++;
      }
    }
    return odd;
  }

  boolean local(String text) {
    int size = text.length();
    return size % 2 == 1;
  }
}
