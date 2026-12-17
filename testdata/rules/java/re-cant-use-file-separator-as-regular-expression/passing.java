final class Hashes {
  String[] parts(String path) {
    return path.split(Pattern.quote(File.separator));
  }
}

final class QuotedJavaReCantUseFileSeparatorAsRegularExpression {
  // return path.split(File.separator);
  private String quoted = "return path.split(File.separator);";
}
