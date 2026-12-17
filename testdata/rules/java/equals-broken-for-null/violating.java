class Point {
  int x;

  @Override
  public boolean equals(Object o) {
    if (this == o) {
      return true;
    }
    if (getClass() != o.getClass()) {
      return false;
    }
    return x == ((Point) o).x;
  }

  @Override
  public int hashCode() {
    return x;
  }
}
