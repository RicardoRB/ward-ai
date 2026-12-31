class Passing {
  /**
   * Adds two numbers; write {@code @param left} for the first one.
   * The tag {@literal @return}
   * is explained in the guide, and the mail user@example.org is not a tag.
   * Annotate the method with @Override when it overrides.
   *
   * <pre>
   * use @param here
   * </pre>
   *
   * @param left the first number
   * @param right the second number
   * @return the sum
   */
  int add(int left, int right) {
    return left + right;
  }

  // sum @param left and @param right
  String note = "sum @param left and @param right";
}

class Hidden {
  /**
   * Adds <!-- as the @return tag says --> numbers, <!-- on
   * two lines @param too --> at once.
   */
  void add() {}
}
