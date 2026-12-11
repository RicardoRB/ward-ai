package demo;

import java.util.Objects;

final class Hashes {
  // Objects.hashCode(count) boxes its argument
  static final String TEXT = "Objects.hashCode(count)";

  int a(String name) {
    return Objects.hashCode(name);
  }

  int b(int count) {
    return Objects.hash(count);
  }

  int c(int count) {
    return Integer.hashCode(count);
  }
}
