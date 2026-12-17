import org.jspecify.annotations.Nullable;

class Box<T extends @Nullable Object> {
  @Nullable T value;
  // class Other<@Nullable T> in a comment
  String text = "<@Nullable T>";
}
