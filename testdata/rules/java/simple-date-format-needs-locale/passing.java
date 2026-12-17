class Dates {
  Object format() {
    return new java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.ROOT);
  }
}

final class QuotedJavaSimpleDateFormatNeedsLocale {
  // return new java.text.SimpleDateFormat("yyyy-MM-dd");
  private String quoted = "return new java.text.SimpleDateFormat(\"yyyy-MM-dd\");";
}
