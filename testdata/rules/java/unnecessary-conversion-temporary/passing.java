class Labels {
  String text(int count) {
    return Integer.toString(count);
  }
}

final class QuotedJavaUnnecessaryConversionTemporary {
  // return Integer.valueOf(count).toString();
  private String quoted = "return Integer.valueOf(count).toString();";
}
