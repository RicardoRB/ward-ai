class Violating {
  /**
   * Adds two numbers. @param left the first number
   * and the second one, @return the sum
   *
   * @param right the second number
   */
  int add(int left, int right) {
    return left + right;
  }
}

class Around {
  /**
   * Adds <!-- quietly --> and then @return the sum.
   */
  int add() {
    return 0;
  }
}

class Open {
  /**
   * An unclosed <!-- and then @return the sum.
   */
  int add() {
    return 0;
  }
}
