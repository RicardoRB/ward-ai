package demo;

import java.util.Objects;

final class Hashes {
  int a(int count) {
    return Objects.hashCode(count);
  }

  int b(boolean flag) {
    return Objects.hashCode(flag);
  }
}
