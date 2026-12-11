package demo;

final class Point {
  // equals compares hashCode() values
  static final String TEXT = "hashCode() == other.hashCode()";

  int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point point && point.x == x;
  }

  @Override
  public int hashCode() {
    return Integer.hashCode(x);
  }
}
