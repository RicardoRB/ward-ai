final class Builders {
  StringBuilder create() {
    return new StringBuilder("x");
  }
}

final class QuotedJavaStringBuilderInitWithChar {
  // return new StringBuilder('x');
  private String quoted = "return new StringBuilder('x');";
}
