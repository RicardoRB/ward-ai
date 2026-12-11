package demo;

import java.util.Objects;

final class Same {
  boolean sameInt(int a, int b) {
    return Objects.equals(a, b);
  }

  boolean sameLong(long a, long b) {
    return Objects.equals(a, b);
  }
}
