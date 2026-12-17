final class Passing {
  public boolean equals(Object other) {
    return other != null && other.hashCode() == 1;
  }
}

final class QuotedJavaNpEqualsShouldHandleNullArgument {
  // public boolean equals(Object other) {
  private String quoted = "public boolean equals(Object other) {";
}
