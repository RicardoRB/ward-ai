class Point {
  int x;

  @Override
  public boolean equals(Object other) {
    if (this == other) {
      return true;
    }
    if (other == null || getClass() != other.getClass()) {
      return false;
    }
    return x == ((Point) other).x;
  }
}

class Line {
  int y;

  @Override
  public boolean equals(Object other) {
    return other != null && this.getClass() == other.getClass();
  }
}
