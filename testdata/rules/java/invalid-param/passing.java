final class Greeter {
  /** @param name the name */
  void greet(String name) {}

  /**
   * Adds.
   *
   * @param left the left
   * @param right the right
   * @param <T> unused here
   * @return the sum
   */
  <T> int add(int left, int right) {
    return left + right;
  }

  /** Needs no tag. */
  Greeter() {}
}
