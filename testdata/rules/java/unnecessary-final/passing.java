class Sample {
  private final int limit = 3;
  static final String NAME = "n";

  int run(int input) {
    int doubled = input * 2;
    for (String name : java.util.List.of("a")) {
      doubled += name.length();
    }
    // final int hidden = 1;
    String text = "final int hidden = 1;";
    return doubled + limit + text.length();
  }

  abstract static class Shape {
    abstract int area(final int scale);
  }

  interface Calc {
    int apply(final int value);
  }
}
