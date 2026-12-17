class Point {
  int x;

  @Override
  public boolean equals(Object other) {
    Point point = (Point) other;
    return x == point.x;
  }
}
