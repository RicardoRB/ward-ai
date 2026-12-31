final class Wraps {

  /**
   * Formats the value.
   *
   * @param value the value to format, which may be
   *     long enough to wrap onto a second line
   * @return the formatted value
   */
  static String format(String value) {
    return value;
  }
}

class Samples {
  /**
   * Summary.
   *
   * @return the value, as in
   *     <pre>
   * first();
   *   second();
   * </pre>
   */
  int sample() {
    return 0;
  }

  /**
   * Summary.
   *
   * @param name the name, written as {@code
   * @Name("x")}
   */
  void literal(String name) {}
}
