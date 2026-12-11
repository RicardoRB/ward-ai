class LinesOk {
  String good(java.io.BufferedReader reader) throws java.io.IOException {
    return reader.readLine();
  }
}

final class QuotedJavaNpDereferenceOfReadlineValue {
  // return reader.readLine().length();
  private String quoted = "return reader.readLine().length();";
}
