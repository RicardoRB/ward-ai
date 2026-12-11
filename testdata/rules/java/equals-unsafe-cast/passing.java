class Point {
  int x;

  @Override
  public boolean equals(Object other) {
    if (!(other instanceof Point)) {
      return false;
    }
    Point point = (Point) other;
    return x == point.x;
  }
}

class Size {
  int w;

  @Override
  public boolean equals(Object other) {
    if (other == null || getClass() != other.getClass()) {
      return false;
    }
    return w == ((Size) other).w;
  }

  boolean same(Object other) {
    // (Size) other without a check is fine outside equals
    String text = "(Size) other";
    return ((Size) other).w == w;
  }
}
