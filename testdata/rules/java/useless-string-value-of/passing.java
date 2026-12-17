class Values {
  String a(int i) {
    String s = "a" + i;
    return s;
  }
}

final class QuotedJavaUselessStringValueOf {
  // String s = "a" + String.valueOf(i);
  private String quoted = "String s = \"a\" + String.valueOf(i);";
}
