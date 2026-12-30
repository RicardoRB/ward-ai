final class Check {
  boolean odd(int value) {
    return value % 2 == 1;
  }
}

final class MaybeNegative {
  boolean reassigned(int value) {
    if (value >= 0) {
      value = value - 10;
      return value % 2 == 1;
    }
    return false;
  }

  boolean otherName(int value, int other) {
    return other >= 0 && value % 2 == 1;
  }

  boolean eitherWay(int value) {
    return value >= 0 || value % 2 == 1;
  }

  void downward() {
    for (int i = 0; i > -10; i--) {
      if (i % 2 == 1) {
        return;
      }
    }
  }

  boolean hash(Object key) {
    int code = key.hashCode();
    return code % 2 == 1;
  }
}
