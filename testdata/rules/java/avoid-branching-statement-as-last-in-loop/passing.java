class Scan {
  void first(int[] values) {
    for (int value : values) {
      if (value > 0) {
        log(value);
        break;
      }
    }
  }

  void log(int value) {}

  void each(int[] values) {
    for (int value : values) {
      returnsOf(value);
    }
  }

  void returnsOf(int value) {}
}

class Search {
  static boolean contains(byte[] bytes, byte[] expected) {
    outer:
    for (int i = 0; i <= bytes.length - expected.length; i++) {
      for (int j = 0; j < expected.length; j++) {
        if (bytes[i + j] != expected[j]) {
          continue outer;
        }
      }
      return true;
    }
    return false;
  }

  static int skipOdd(int[] values) {
    for (int value : values) {
      if (value % 2 != 0) {
        continue;
      }
      return value;
    }
    return -1;
  }
}
