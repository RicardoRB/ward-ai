package demo;

import java.util.Random;

final class Maths {
  // Math.abs(random.nextInt()) can stay negative
  static final String TEXT = "Math.abs(random.nextInt())";

  int a(Random random) {
    return Math.abs(random.nextInt(10));
  }

  int b(int value) {
    return Math.abs(value);
  }

  int c(Random random) {
    return random.nextInt(Integer.MAX_VALUE);
  }
}
