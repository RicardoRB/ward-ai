package demo;

import java.util.Random;

final class Maths {
  int a(Random random) {
    return Math.abs(random.nextInt());
  }

  int b(String left, String right) {
    return Math.abs(left.compareTo(right));
  }
}
