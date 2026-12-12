import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
final class Point {
  private final int x = 1;

  @Override
  public boolean equals(@Nullable Object other) {
    return other == this;
  }

  public boolean equals(Point other) {
    return other.x == x;
  }

  // public boolean equals(Object other) is only a comment
  String text = "public boolean equals(Object other)";
}
