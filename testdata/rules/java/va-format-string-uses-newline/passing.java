final class Sample {
  String line() {
    String text = String.format("a%n");
    return text;
  }
}

final class QuotedJavaVaFormatStringUsesNewline {
  // String text = String.format("a\n");
  private String quoted = "String text = String.format(\"a\\n\");";
}

final class Escaped {
  String lines(int n) {
    String one = String.format("a\\n %d", n);
    String two = String.format("\\\\n %d", n);
    return one + two;
  }
}
