final class Check {
  int pick(java.util.Random random, int size) {
    return random.nextInt(size);
  }
}

final class QuotedJavaRvRemOfRandomInt {
  // return random.nextInt() % size;
  private String quoted = "return random.nextInt() % size;";
}
