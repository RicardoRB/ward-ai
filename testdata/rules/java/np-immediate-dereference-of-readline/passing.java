final class Check {
  String next(java.io.BufferedReader reader) throws java.io.IOException {
    return reader.readLine();
  }
}

final class QuotedJavaNpImmediateDereferenceOfReadline {
  // return reader.readLine().trim();
  private String quoted = "return reader.readLine().trim();";
}
