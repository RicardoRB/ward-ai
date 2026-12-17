class Passing {
  @SuppressWarnings("unchecked")
  void run() {
  }
  @Foo(value = "a", other = 1)
  void go() {
  }
}

final class QuotedJavaUnnecessaryAnnotationValueElement {
  // @SuppressWarnings(value = "unchecked")
  private String quoted = "@SuppressWarnings(value = \"unchecked\")";
}
