class Passing {
  /**
   * Adds two numbers.
   *
   * @apiNote kept for old callers
   * @implSpec the sum never overflows
   * @param left the first number
   * @param right the second number
   * @return the sum
   * @since 2.1
   * @serialData nothing
   */
  int add(int left, int right) {
    return left + right;
  }

  // @returns the sum
  String note = "@returns the sum";
}

class Listing {
  /**
   * The shape of a user type:
   *
   * <pre>{@code
   * class Point {
   *   @Override public String toString() { return ""; }
   * }
   * }</pre>
   */
  void listing() {}

  /**
   * A hidden line <!--
   * @draft
   * --> is not a tag.
   */
  void hidden() {}
}
