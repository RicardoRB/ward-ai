final class T {
  void run() {
    new EqualsTester().addEqualityGroup(a, b).testEquals();
  }
}

final class QuotedJavaMissingTestCall {
  // new EqualsTester().addEqualityGroup(a, b);
  private String quoted = "new EqualsTester().addEqualityGroup(a, b);";
}
