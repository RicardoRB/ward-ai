class Violating {
  /**
   * Adds two numbers.
   *
   * @param left the first number
   * @params right the second number
   * @returns the sum
   */
  int add(int left, int right) {
    return left + right;
  }
}

class Closed {
  /**
   * Uses {@code x} and <!-- a note --> words.
   *
   * @returns the sum
   */
  int sum() {
    return 0;
  }
}

class Raw {
  /**
   * <pre>
   * @Marker
   * </pre>
   *
   * An unclosed <!-- comment
   * @draft
   */
  void raw() {}
}
