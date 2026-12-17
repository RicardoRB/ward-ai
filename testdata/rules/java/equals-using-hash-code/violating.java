package demo;

final class Point {
  int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point && hashCode() == other.hashCode();
  }

  @Override
  public int hashCode() {
    return x;
  }
}
