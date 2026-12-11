final class Hashes {
  boolean after(String left, String right) {
    return left.compareTo(right) > 0;
  }
}

final class QuotedJavaRvCheckComparetoForSpecificReturnValue {
  // return left.compareTo(right) == 1;
  private String quoted = "return left.compareTo(right) == 1;";
}
