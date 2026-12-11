final class Guard {
  void check(Object value) {
    if (value == null) {
      throw new IllegalArgumentException("value is required");
    }
  }
  String wardText29 = "throw new NullPointerException();";
  // throw new NullPointerException();
}
