final class Outer {
  static class Local extends ThreadLocal<String> {
  }
}

final class QuotedJavaSicThreadlocalDeadlyEmbrace {
  // class Local extends ThreadLocal<String> {
  private String quoted = "class Local extends ThreadLocal<String> {";
}
