final class Check {
  boolean test(int i) {
    return i == 4294967296L;
  }

  boolean big(int i) {
    return i > 0x1_0000_0000L;
  }

  boolean low(int i) {
    return i >= -2147483649L;
  }

  boolean suffixed(int i) {
    return i == 0xFFFFFFFFL;
  }
}
