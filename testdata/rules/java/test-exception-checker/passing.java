final class T {
  @Test
  void run() {}

  @Test(timeout = 5)
  void other() {}
}

final class QuotedJavaTestExceptionChecker {
  // @Test(expected = IllegalStateException.class)
  private String quoted = "@Test(expected = IllegalStateException.class)";
}
