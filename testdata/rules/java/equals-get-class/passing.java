class Point {
  int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point point && x == point.x;
  }

  boolean sameType(Object other) {
    return getClass() == other.getClass();
  }

  boolean viaText(Object other) {
    // getClass() != other.getClass() in a comment
    String text = "getClass() != other.getClass()";
    return text.isEmpty();
  }
}
