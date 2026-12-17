class Copy implements Cloneable {
  Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
}

class Named {
  void test_clone() {
  }
}

final class QuotedJavaProperCloneImplementation {
  // Copy clone() {
  private String quoted = "Copy clone() {";
}
