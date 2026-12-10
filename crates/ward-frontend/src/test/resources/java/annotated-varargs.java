import org.jspecify.annotations.Nullable;

class Varargs {
  void first(String @Nullable ... values) {}

  void second(int count, Object @Nullable ... rest) {}

  void third(final String @A(1) @B("x")
      ... many, int plain) {}

  void fourth(String... plain) {}

  record R(int @Nullable ... items) {}
}
