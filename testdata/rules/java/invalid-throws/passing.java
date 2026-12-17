class Checks {
  /**
   * Validates the value.
   *
   * @throws Exception if n is negative
   */
  void validate(int n) throws Exception {}

  /**
   * Reads.
   *
   * @throws IllegalArgumentException if n is negative
   */
  void read(int n) {}

  void plain() {
    // @throws Exception in a comment
    String text = "@throws Exception";
  }
}
