final class Check {
  boolean more(java.io.BufferedReader reader) throws java.io.IOException {
    final String line = reader.readLine();
    return line != null;
  }
}

final class QuotedJavaRvDontJustNullCheckReadline {
  // return reader.readLine() != null;
  private String quoted = "return reader.readLine() != null;";
}
