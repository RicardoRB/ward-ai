import org.jspecify.annotations.Nullable;

class Varargs {
  void first(@Nullable String... values) {}

  void second(String... values) {}

  void third(String @Nullable ... values) {}

  void fourth(int count, Object @Nullable ... rest) {}
}
