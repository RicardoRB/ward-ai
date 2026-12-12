import org.jspecify.annotations.NullMarked;

@NullMarked
final class Point {
  private final int x = 1;

  @Override
  public boolean equals(Object other) {
    return other == this;
  }

  @Override
  public int hashCode() {
    return x;
  }
}
