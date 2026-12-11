final class Console {
  void show(String text) {
    String line = text.trim();
  }
}

final class QuotedJavaSystemPrintln {
  // System.out.println(text);
  private String quoted = "System.out.println(text);";
}
