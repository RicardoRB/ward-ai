import java.util.Objects;

class Point {
  private final int x;
  private final int y;
  private final int z;

  @Override
  public boolean equals(Object other) {
    if (!(other instanceof Point)) {
      return false;
    }
    Point that = (Point) other;
    return x == that.x && y == that.y;
  }

  @Override
  public int hashCode() {
    return Objects.hash(x, y, z);
  }
}
