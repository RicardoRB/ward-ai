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
