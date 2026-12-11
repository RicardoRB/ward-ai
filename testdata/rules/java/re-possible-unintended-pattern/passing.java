final class Hashes {
  String[] parts(String text) {
    return text.split("\\.");
  }
}

final class QuotedJavaRePossibleUnintendedPattern {
  // return text.split(".");
  private String quoted = "return text.split(\".\");";
}
