final class Hashes {
  int pick(java.util.Random random) {
    return random.nextInt(10);
  }
}

final class QuotedJavaRvAbsoluteValueOfRandomInt {
  // return Math.abs(random.nextInt());
  private String quoted = "return Math.abs(random.nextInt());";
}
