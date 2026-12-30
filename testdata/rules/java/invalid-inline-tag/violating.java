final class Doubler {
  /**
   * Doubles {@param n}, see {@link #other} and {@code n}.
   *
   * <p>Also {@todo later} is unknown.
   */
  int twoTimes(int n) {
    return 2 * n;
  }

  int other() {
    return 0;
  }
}

final class AfterCode {
  /** After {@code {a}} comes {@bogus x}. */
  int zero() {
    return 0;
  }
}

class Unclosed {
  /**
   * {@code a { b}
   * {@bogus x} // BAD
   */
  void f() {}
}
