package demo;

import java.util.Objects;

final class Same {
  // Objects.equals(a, b) boxes primitives
  static final String TEXT = "Objects.equals(a, b)";

  boolean sameInt(int a, int b) {
    return a == b;
  }

  boolean sameText(String a, String b) {
    return Objects.equals(a, b);
  }

  boolean sameBoxed(Integer a, Integer b) {
    return Objects.equals(a, b);
  }
}
