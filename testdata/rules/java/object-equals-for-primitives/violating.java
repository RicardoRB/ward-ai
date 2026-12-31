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

class Chars {
  boolean same(char a, char b) {
    return java.util.Objects.equals(a, b);
  }
}
