class Passing<T> {
  /**
   * Adds two numbers.
   *
   * @param <T> the number type
   * @param left the first number
   * @param right the second number
   * @return the sum
   */
  <T> int add(int left, int right) {
    return left + right;
  }

  /**
   * Documents only one parameter.
   *
   * @param right the second number
   */
  int skip(int left, int right) {
    return right;
  }

  // @param right the second number
  // @param left the first number
  String note = "@param right the second number @param left the first number";
}
