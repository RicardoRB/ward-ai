import javax.annotation.Nullable;

class Varargs {
  void first(@Nullable String... values) {}

  void second(int count, @Nullable Object... rest) {}
}
