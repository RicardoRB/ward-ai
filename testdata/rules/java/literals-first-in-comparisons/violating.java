final class Mode {
  boolean isFast(String mode) {
    return mode.equals("fast");
  }
}

final class NotConstant {
  static final String CONSTANT = "const";
  static final String COMPUTED = compute();
  private final String name = "name";
  static String mutable = "x";

  boolean check(String other) {
    return other.equals("a")
        || COMPUTED.equals("b")
        || name.equals("c")
        || mutable.equals("d")
        || getName().equals("e");
  }

  static String compute() {
    return null;
  }
}
