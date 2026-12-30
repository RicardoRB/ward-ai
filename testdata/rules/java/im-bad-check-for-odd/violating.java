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

final class Lengths {
  private int count;
  private Offset offset;

  interface Offset {
    int length();
  }

  boolean own() {
    return offset.length() % 2 == 1;
  }

  boolean reused(String text, java.io.InputStream in) throws java.io.IOException {
    {
      int n = text.length();
    }
    int m = 0;
    {
      int n = in.read();
      return n % 2 == 1;
    }
  }

  boolean field() {
    if (count >= 0) {
      reset();
      return count % 2 == 1;
    }
    return false;
  }

  void reset() {
    count = -3;
  }
}
