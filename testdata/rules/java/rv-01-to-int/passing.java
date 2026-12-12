final class Hashes {
  int pick() {
    return (int) (Math.random() * 10);
  }
}

final class QuotedJavaRv01ToInt {
  // return (int) Math.random() * 10;
  private String quoted = "return (int) Math.random() * 10;";
}
